//! Custom MQTT 3.1.1 QoS0 client with LWT over `embassy-net` TCP.
use core::fmt::{self, Write as _};
use core::sync::atomic::Ordering;

use embassy_futures::select::{select, select4, Either, Either4};
use embassy_net::{tcp::TcpSocket, IpEndpoint, Ipv4Address, Stack};
use embassy_time::{with_timeout, Duration, Instant, Timer};
use karhutla_core::{
    cfg,
    mqtt_codec::{
        decode_remaining_length, encode_connect_with_lwt, encode_publish, encode_subscribe,
        parse_publish,
    },
    record::{LOG_CAPACITY, RECORD_SIZE},
    CmdMsg, TuningParams,
};

use crate::{
    CfgReq, LogReq, LogResp, CFG_PUB_SIG, CFG_REQ_CH, CMD_CH, CURRENT_CFG, LOG_REQ_CH, LOG_RESP_CH,
    MQTT_CONNECTED, SHARED_STATUS, TEL_SIG, TIME_SYNC_SIG,
};

pub const T_TIME_SYNC: &str = "karhutla/time/sync";
pub const T_CFG_SET: &str = "karhutla/cfg/set";
pub const T_CFG_STATE: &str = "karhutla/cfg/state";
pub const T_LOG_REQ: &str = "karhutla/log/req";
pub const T_LOG_META: &str = "karhutla/log/meta";
pub const T_LOG_CHUNK: &str = "karhutla/log/chunk";
pub const T_LOG_ACK: &str = "karhutla/log/ack";
#[cfg(feature = "riil")]
pub const T_LOG_PCT: &str = "karhutla/t/log_pct";
#[cfg(feature = "riil")]
pub const T_LOG_FULL: &str = "karhutla/t/log_full";

pub const RX_BUF_LEN: usize = 4096;
pub const TX_BUF_LEN: usize = 4096;
const FRAME_BUF: usize = 1024;
const PKT_BUF: usize = 1800;
const JS_BUF: usize = 1600;
const KEEPALIVE_S: u16 = 30;
const HB_EVERY: Duration = Duration::from_secs(1);
const PING_EVERY: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const SOCK_TIMEOUT: Duration = Duration::from_secs(25);
const TCP_KEEPALIVE: Duration = Duration::from_secs(10);
const RX_DEAD_TIMEOUT: Duration = Duration::from_secs(25);
#[cfg(feature = "riil")]
const SCALAR_EVERY: Duration = Duration::from_secs(3);

struct BufW<'a> {
    b: &'a mut [u8],
    n: usize,
}

impl fmt::Write for BufW<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.n + s.len();
        if end > self.b.len() {
            return Err(fmt::Error);
        }
        self.b[self.n..end].copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

fn fmt_into<'a>(buf: &'a mut [u8], args: fmt::Arguments<'_>) -> Result<&'a [u8], ()> {
    let n = {
        let mut w = BufW { b: &mut buf[..], n: 0 };
        w.write_fmt(args).map_err(|_| ())?;
        w.n
    };
    Ok(&buf[..n])
}

struct Out<'a, 's> {
    sock: &'a mut TcpSocket<'s>,
    pkt: [u8; PKT_BUF],
}

impl Out<'_, '_> {
    async fn send_pkt(&mut self, n: usize) -> Result<(), ()> {
        let mut off = 0;
        while off < n {
            let w = with_timeout(WRITE_TIMEOUT, self.sock.write(&self.pkt[off..n]))
                .await
                .map_err(|_| ())?
                .map_err(|_| ())?;
            if w == 0 {
                return Err(());
            }
            off += w;
        }
        Ok(())
    }

    fn push_publish(
        &mut self,
        off: &mut usize,
        topic: &str,
        payload: &[u8],
        retain: bool,
    ) -> Result<(), ()> {
        let n = encode_publish(&mut self.pkt[*off..], topic, payload, retain)?;
        *off += n;
        Ok(())
    }

    fn push_ping(&mut self, off: &mut usize) -> Result<(), ()> {
        if *off + 2 > self.pkt.len() {
            return Err(());
        }
        self.pkt[*off..*off + 2].copy_from_slice(&[0xC0, 0x00]);
        *off += 2;
        Ok(())
    }

    async fn publish(&mut self, topic: &str, payload: &[u8], retain: bool) -> Result<(), ()> {
        let n = encode_publish(&mut self.pkt, topic, payload, retain)?;
        self.send_pkt(n).await
    }

    async fn subscribe(&mut self, id: u16, topic: &str) -> Result<(), ()> {
        let n = encode_subscribe(&mut self.pkt, id, topic)?;
        self.send_pkt(n).await
    }
}

fn parse_req(p: &str) -> Option<LogReq> {
    let p = p.trim();
    if p.eq_ignore_ascii_case("META") {
        return Some(LogReq::Meta);
    }
    let mut it = p.split(':');
    match it.next()? {
        "GET" => {
            let start = it.next()?.parse().ok()?;
            let count = it.next()?.parse().ok()?;
            Some(LogReq::Get { start, count })
        }
        "CLEAR" => {
            let count = it.next()?.parse().ok()?;
            let crc = it.next()?.parse().ok()?;
            Some(LogReq::Clear { expected_count: count, expected_crc: crc })
        }
        _ => None,
    }
}

fn parse_cfg_req(p: &str) -> Option<CfgReq> {
    let p = p.trim();
    if p.eq_ignore_ascii_case("UNLOCK") {
        return Some(CfgReq::Unlock);
    }
    if p.eq_ignore_ascii_case("REVERT") {
        return Some(CfgReq::Revert);
    }
    if p.eq_ignore_ascii_case("RESET") {
        return Some(CfgReq::Reset);
    }
    if p.eq_ignore_ascii_case("TEST_BUZZER") {
        return Some(CfgReq::TestBuzzer);
    }
    if p.eq_ignore_ascii_case("TEST_BUZZER_OFF") {
        return Some(CfgReq::TestBuzzerOff);
    }
    let (cmd, rest) = p.split_once(':')?;
    let mut it = rest.split(',');
    let mut v = [0f32; 4];
    for x in v.iter_mut() {
        let f: f32 = it.next()?.trim().parse().ok()?;
        if !f.is_finite() {
            return None;
        }
        *x = f;
    }
    let buzzer_hz = match it.next() {
        Some(raw_hz) => {
            let hz: u32 = raw_hz.trim().parse().ok()?;
            karhutla_core::clamp_buzzer_hz(hz)
        }
        None => crate::CURRENT_CFG.lock(|c| c.borrow().params.buzzer_hz),
    };
    if it.next().is_some() {
        return None;
    }
    let tp = TuningParams { kf_q: v[0], kf_r: v[1], lead_s: v[2], w_gas: v[3], buzzer_hz };
    if cmd.trim().eq_ignore_ascii_case("TUNE") {
        Some(CfgReq::Tune(tp))
    } else if cmd.trim().eq_ignore_ascii_case("COMMIT") {
        Some(CfgReq::Commit(tp))
    } else {
        None
    }
}

async fn publish_cfg_state(out: &mut Out<'_, '_>, js: &mut [u8]) -> Result<(), ()> {
    let c = CURRENT_CFG.lock(|c| *c.borrow());
    let b = match c.err {
        Some(e) => fmt_into(
            js,
            format_args!(
                "{{\"mode\":\"{}\",\"saved\":{},\"kf_q\":{:.3},\"kf_r\":{:.2},\"lead_s\":{:.2},\"w_gas\":{:.3},\"buzzer_hz\":{},\"err\":\"{}\"}}",
                c.mode.as_str(), c.saved, c.params.kf_q, c.params.kf_r, c.params.lead_s, c.params.w_gas, c.params.buzzer_hz, e
            ),
        )?,
        None => fmt_into(
            js,
            format_args!(
                "{{\"mode\":\"{}\",\"saved\":{},\"kf_q\":{:.3},\"kf_r\":{:.2},\"lead_s\":{:.2},\"w_gas\":{:.3},\"buzzer_hz\":{}}}",
                c.mode.as_str(), c.saved, c.params.kf_q, c.params.kf_r, c.params.lead_s, c.params.w_gas, c.params.buzzer_hz
            ),
        )?,
    };
    out.publish(T_CFG_STATE, b, true).await
}

fn handle_publish(topic: &str, payload: &[u8]) {
    let Ok(s) = core::str::from_utf8(payload) else { return };
    let s = s.trim();
    if topic == cfg::T_CMD {
        let c = match s {
            "AUTO" => CmdMsg::Auto,
            "FORCE_MAX" => CmdMsg::ForceMax,
            "FORCE_OFF" => CmdMsg::ForceOff,
            "RESET" => CmdMsg::Reset,
            _ => return,
        };
        let _ = CMD_CH.try_send(c);
    } else if topic == T_TIME_SYNC {
        if let Ok(e) = s.parse::<u32>() {
            TIME_SYNC_SIG.signal(e);
        }
    } else if topic == T_CFG_SET {
        if let Some(req) = parse_cfg_req(s) {
            let _ = CFG_REQ_CH.try_send(req);
        }
    } else if topic == T_LOG_REQ {
        if let Some(r) = parse_req(s) {
            let _ = LOG_REQ_CH.try_send(r);
        }
    } else {
        #[cfg(feature = "hils")]
        if topic == cfg::T_HILS_IN {
            let mut it = s.split(',');
            let seq = it.next().and_then(|x| x.trim().parse::<u32>().ok());
            let vd = it.next().and_then(|x| x.trim().parse::<f32>().ok());
            let vm = it.next().and_then(|x| x.trim().parse::<f32>().ok());
            if let (Some(seq), Some(vd), Some(vm)) = (seq, vd, vm) {
                if crate::HILS_CH.try_send((seq, vd, vm)).is_err() {
                    let _ = crate::HILS_CH.try_receive();
                    let _ = crate::HILS_CH.try_send((seq, vd, vm));
                }
            }
        }
    }
}

#[cfg(feature = "hils")]
const MODE_STR: &str = "HILS";
#[cfg(feature = "riil")]
const MODE_STR: &str = "RIIL";

async fn session(
    stack: Stack<'static>,
    rx_buf: &mut [u8],
    tx_buf: &mut [u8],
) -> Result<(), &'static str> {
    let mut sock = TcpSocket::new(stack, rx_buf, tx_buf);
    sock.set_timeout(Some(SOCK_TIMEOUT));
    sock.set_keep_alive(Some(TCP_KEEPALIVE));
    let host: Ipv4Address = {
        let mut o = [0u8; 4];
        for (i, part) in cfg::MQTT_HOST.split('.').enumerate().take(4) {
            o[i] = part.parse().map_err(|_| "bad_host")?;
        }
        Ipv4Address::new(o[0], o[1], o[2], o[3])
    };
    let ep = IpEndpoint::new(host.into(), cfg::MQTT_PORT);
    esp_println::println!("[mqtt] connecting to {}:{}...", cfg::MQTT_HOST, cfg::MQTT_PORT);
    with_timeout(Duration::from_secs(10), sock.connect(ep))
        .await
        .map_err(|_| "tcp_connect_timeout")?
        .map_err(|_| "tcp_connect_err")?;

    let mut out = Out { sock: &mut sock, pkt: [0; PKT_BUF] };
    let n = encode_connect_with_lwt(&mut out.pkt, "karhutla-esp32", KEEPALIVE_S, cfg::T_STATUS, b"offline").map_err(|_| "connect_write_err")?;
    out.send_pkt(n).await.map_err(|_| "connect_write_err")?;

    let mut rx = [0u8; FRAME_BUF];
    let mut have = 0usize;
    // CONNACK
    let connack = async {
        while have < 4 {
            let r = out.sock.read(&mut rx[have..]).await.map_err(|_| "connack_bad")?;
            if r == 0 {
                return Err("connack_bad");
            }
            have += r;
        }
        Ok(())
    };
    with_timeout(Duration::from_secs(5), connack).await.map_err(|_| "connack_timeout")??;
    if rx[0] != 0x20 || rx[3] != 0 {
        return Err("connack_bad");
    }
    rx.copy_within(4..have, 0);
    have -= 4;

    out.publish(cfg::T_STATUS, b"online", true).await.map_err(|_| "init_tx_err")?;
    out.subscribe(1, cfg::T_CMD).await.map_err(|_| "init_tx_err")?;
    out.subscribe(2, T_TIME_SYNC).await.map_err(|_| "init_tx_err")?;
    out.subscribe(3, T_LOG_REQ).await.map_err(|_| "init_tx_err")?;
    out.subscribe(5, T_CFG_SET).await.map_err(|_| "init_tx_err")?;
    #[cfg(feature = "hils")]
    out.subscribe(4, cfg::T_HILS_IN).await.map_err(|_| "init_tx_err")?;
    let mut js = [0u8; JS_BUF];
    publish_cfg_state(&mut out, &mut js).await.map_err(|_| "cfg_tx_err")?;
    MQTT_CONNECTED.store(true, Ordering::Relaxed);
    esp_println::println!("[mqtt] connected (online)");

    // Non-catch-up heartbeat deadline: avoids Ticker burst storms after Wi-Fi stalls
    // while still preventing starvation during rapid RX/TX activity.
    let mut next_hb = Instant::now() + HB_EVERY;
    let mut last_ping = Instant::now();
    let mut last_rx = Instant::now();
    #[cfg(feature = "riil")]
    let mut last_log_scalar = Instant::from_millis(0);
    #[cfg(feature = "riil")]
    let mut prev_log: Option<(u32, bool)> = None;
    #[cfg(feature = "riil")]
    let mut last_scalar = Instant::from_millis(0);
    #[cfg(feature = "riil")]
    let mut prev: Option<(karhutla_core::AlarmState, karhutla_core::OpMode)> = None;

    loop {
        if have >= FRAME_BUF {
            return Err("rx_buf_full");
        }
        let ev = select4(
            out.sock.read(&mut rx[have..]),
            TEL_SIG.wait(),
            select(LOG_RESP_CH.receive(), CFG_PUB_SIG.wait()),
            Timer::at(next_hb),
        )
        .await;
        match ev {
            Either4::First(r) => {
                let r = r.map_err(|_| "rx_err")?;
                if r == 0 {
                    return Err("rx_eof");
                }
                have += r;
                loop {
                    if have < 2 {
                        break;
                    }
                    let Some((rem, lenb)) = decode_remaining_length(&rx[1..have]) else {
                        if have >= 5 {
                            return Err("rx_frame_err");
                        }
                        break;
                    };
                    let total = 1 + lenb + rem;
                    if total > FRAME_BUF {
                        return Err("rx_frame_err");
                    }
                    if have < total {
                        break;
                    }
                    last_rx = Instant::now();
                    let hdr = rx[0];
                    if let Some((topic, payload)) = parse_publish(hdr, &rx[1 + lenb..total]) {
                        handle_publish(topic, payload);
                    }
                    rx.copy_within(total..have, 0);
                    have -= total;
                }
            }
            Either4::Second(t) => {
                let mut off = 0usize;
                let b = fmt_into(
                    &mut js,
                    format_args!(
                        "{{\"seq\":{},\"v_dust\":{:.3},\"v_mq\":{:.3},\"pm_raw\":{:.2},\"pm\":{:.2},\"dcdt\":{:.3},\
\"gas_ppm\":{:.1},\"g\":{:.3},\"fi\":{:.2},\"v0\":{:.3},\"state\":\"{}\",\"mode\":\"{}\",\"duty\":{:.1},\"alarm\":{}}}",
                        t.seq, t.v_dust, t.v_mq, t.pm_raw, t.pm, t.dcdt, t.gas_ppm, t.g, t.fi, t.v0,
                        t.state.as_str(), t.mode.as_str(), t.duty, t.alarm
                    ),
                ).map_err(|_| "tx_err")?;
                out.push_publish(&mut off, cfg::T_TELEM, b, false).map_err(|_| "tx_err")?;

                #[cfg(feature = "riil")]
                {
                    let now = Instant::now();
                    let changed = prev != Some((t.state, t.mode));
                    if changed || now.duration_since(last_scalar) >= SCALAR_EVERY {
                        last_scalar = now;
                        prev = Some((t.state, t.mode));
                        let mut v = [0u8; 32];
                        let b = fmt_into(&mut v, format_args!("{:.2}", t.pm)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/pm", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.2}", t.pm_raw)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/pm_raw", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.2}", t.fi)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/fi", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.3}", t.dcdt)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/dcdt", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.1}", t.gas_ppm)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/gas_ppm", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.2}", t.g)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/g", b, false).map_err(|_| "tx_err")?;
                        let b = fmt_into(&mut v, format_args!("{:.0}", t.duty)).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/duty", b, false).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/state", t.state.as_str().as_bytes(), false).map_err(|_| "tx_err")?;
                        out.push_publish(&mut off, "karhutla/t/mode", t.mode.as_str().as_bytes(), false).map_err(|_| "tx_err")?;
                    }
                }
                out.send_pkt(off).await.map_err(|_| "tx_err")?;
            }
            Either4::Third(Either::Second(())) => {
                publish_cfg_state(&mut out, &mut js).await.map_err(|_| "cfg_tx_err")?;
            }
            Either4::Third(Either::First(resp)) => match resp {
                LogResp::Meta { meta, rtc_ok, epoch_s } => {
                    let b = fmt_into(
                        &mut js,
                        format_args!(
                            "{{\"count\":{},\"cap\":{},\"full\":{},\"used_bytes\":{},\"cap_bytes\":{},\"crc32\":{},\"rtc_ok\":{},\"epoch_s\":{}}}",
                            meta.count, meta.cap, meta.full, meta.used_bytes, meta.cap_bytes, meta.crc32, rtc_ok, epoch_s
                        ),
                    ).map_err(|_| "log_tx_err")?;
                    out.publish(T_LOG_META, b, false).await.map_err(|_| "log_tx_err")?;
                }
                LogResp::Chunk { start, count, total, len, data } => {
                    let data = core::str::from_utf8(&data[..len]).map_err(|_| "log_tx_err")?;
                    let b = fmt_into(
                        &mut js,
                        format_args!(
                            "{{\"start\":{},\"count\":{},\"total\":{},\"data\":\"{}\"}}",
                            start, count, total, data
                        ),
                    ).map_err(|_| "log_tx_err")?;
                    out.publish(T_LOG_CHUNK, b, false).await.map_err(|_| "log_tx_err")?;
                }
                LogResp::ClearStarted { sectors } => {
                    let b = fmt_into(
                        &mut js,
                        format_args!("{{\"action\":\"CLEAR\",\"status\":\"started\",\"sectors\":{}}}", sectors),
                    ).map_err(|_| "log_tx_err")?;
                    out.publish(T_LOG_ACK, b, false).await.map_err(|_| "log_tx_err")?;
                }
                LogResp::ClearDone { ok, reason, erased, count } => {
                    let b = if ok {
                        fmt_into(
                            &mut js,
                            format_args!(
                                "{{\"action\":\"CLEAR\",\"status\":\"done\",\"ok\":true,\"erased_sectors\":{},\"count\":{}}}",
                                erased, count
                            ),
                        ).map_err(|_| "log_tx_err")?
                    } else {
                        fmt_into(
                            &mut js,
                            format_args!("{{\"action\":\"CLEAR\",\"status\":\"done\",\"ok\":false,\"reason\":\"{}\"}}", reason),
                        ).map_err(|_| "log_tx_err")?
                    };
                    out.publish(T_LOG_ACK, b, false).await.map_err(|_| "log_tx_err")?;
                }
            },
            Either4::Fourth(()) => {
                let now = Instant::now();
                if now.duration_since(last_rx) >= RX_DEAD_TIMEOUT {
                    return Err("rx_dead_timeout");
                }
                let mut off = 0usize;
                let count = SHARED_STATUS.log_count.load(Ordering::Relaxed);
                let full = SHARED_STATUS.log_full.load(Ordering::Relaxed);
                let b = fmt_into(
                    &mut js,
                    format_args!(
                        "{{\"mode\":\"{}\",\"uptime_ms\":{},\"rtc_ok\":{},\"epoch_s\":{},\"log_count\":{},\"log_cap\":{},\"log_full\":{},\"log_bytes\":{},\"log_cap_bytes\":{}}}",
                        MODE_STR,
                        Instant::now().as_millis() as u32,
                        SHARED_STATUS.rtc_ok.load(Ordering::Relaxed),
                        SHARED_STATUS.epoch_s.load(Ordering::Relaxed),
                        count,
                        LOG_CAPACITY,
                        full,
                        count * RECORD_SIZE as u32,
                        LOG_CAPACITY * RECORD_SIZE as u32
                    ),
                ).map_err(|_| "hb_tx_err")?;
                out.push_publish(&mut off, cfg::T_HEARTBEAT, b, false).map_err(|_| "hb_tx_err")?;
                #[cfg(feature = "riil")]
                {
                    if prev_log != Some((count, full))
                        || now.duration_since(last_log_scalar) >= SCALAR_EVERY
                    {
                        last_log_scalar = now;
                        prev_log = Some((count, full));
                        let mut v = [0u8; 16];
                        let pct = count as f32 * 100.0 / LOG_CAPACITY as f32;
                        let b = fmt_into(&mut v, format_args!("{:.1}", pct)).map_err(|_| "hb_tx_err")?;
                        out.push_publish(&mut off, T_LOG_PCT, b, false).map_err(|_| "hb_tx_err")?;
                        out.push_publish(&mut off, T_LOG_FULL, if full { b"1" } else { b"0" }, false).map_err(|_| "hb_tx_err")?;
                    }
                }
                if now.duration_since(last_ping) >= PING_EVERY {
                    out.push_ping(&mut off).map_err(|_| "hb_tx_err")?;
                    last_ping = now;
                }
                out.send_pkt(off).await.map_err(|_| "hb_tx_err")?;
                next_hb = Instant::now() + HB_EVERY;
            }
        }
    }
}

#[embassy_executor::task]
pub async fn mqtt_task(stack: Stack<'static>) {
    static RX_BUF: static_cell::StaticCell<[u8; RX_BUF_LEN]> = static_cell::StaticCell::new();
    static TX_BUF: static_cell::StaticCell<[u8; TX_BUF_LEN]> = static_cell::StaticCell::new();
    let rx = RX_BUF.init([0; RX_BUF_LEN]);
    let tx = TX_BUF.init([0; TX_BUF_LEN]);
    loop {
        stack.wait_config_up().await;
        if let Some(c) = stack.config_v4() {
            esp_println::println!("[net] dhcp ip={}", c.address);
        }
        if let Err(reason) = session(stack, &mut rx[..], &mut tx[..]).await {
            esp_println::println!("[mqtt] disconnected: {}, retrying in 2s", reason);
        }
        MQTT_CONNECTED.store(false, Ordering::Relaxed);
        Timer::after_secs(2).await;
    }
}
