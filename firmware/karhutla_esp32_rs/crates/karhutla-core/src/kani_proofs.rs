//! Bounded bit-precise formal verification harnesses (Kani / CBMC) for
//! unmodified `no_std` `karhutla-core` production code.
//!
//! Run:
//!   cd firmware/karhutla_esp32_rs && cargo kani -p karhutla-core --lib

use super::*;
use crate::buzzer::buzzer_on;
use crate::mqtt_codec::{decode_remaining_length, encode_publish, parse_publish};
use crate::record::{encode_base64, is_slot_erased};
use crate::rtc::{decode_ds3231_regs, encode_ds3231_regs, RtcDateTime};

fn any_alarm_state() -> AlarmState {
    match kani::any::<u8>() {
        0 => AlarmState::Normal,
        1 => AlarmState::Waspada,
        2 => AlarmState::Bahaya,
        _ => AlarmState::Failsafe,
    }
}

fn any_op_mode() -> OpMode {
    match kani::any::<u8>() {
        0 => OpMode::Auto,
        1 => OpMode::ForceMax,
        _ => OpMode::ForceOff,
    }
}

#[kani::proof]
fn verify_tuning_params_clamped_all_f32() {
    let p = TuningParams {
        kf_q: f32::from_bits(kani::any()),
        kf_r: f32::from_bits(kani::any()),
        lead_s: f32::from_bits(kani::any()),
        w_gas: f32::from_bits(kani::any()),
        buzzer_hz: kani::any(),
    }
    .clamped();
    assert!(p.kf_q.is_finite() && p.kf_q >= 0.01 && p.kf_q <= 2.00);
    assert!(p.kf_r.is_finite() && p.kf_r >= 4.0 && p.kf_r <= 200.0);
    assert!(p.lead_s.is_finite() && p.lead_s >= 0.0 && p.lead_s <= 20.0);
    assert!(p.w_gas.is_finite() && p.w_gas >= 0.0 && p.w_gas <= 1.50);
    assert!(p.buzzer_hz >= BUZZER_HZ_MIN && p.buzzer_hz <= BUZZER_HZ_MAX);
}

#[kani::proof]
fn verify_tuning_params_decode_no_panic() {
    let raw: [u8; PARAMS_RECORD_SIZE] = kani::any();
    if let Some(p) = TuningParams::decode(&raw) {
        assert!(p.kf_q.is_finite() && p.kf_q >= 0.01 && p.kf_q <= 2.00);
        assert!(p.kf_r.is_finite() && p.kf_r >= 4.0 && p.kf_r <= 200.0);
        assert!(p.lead_s.is_finite() && p.lead_s >= 0.0 && p.lead_s <= 20.0);
        assert!(p.w_gas.is_finite() && p.w_gas >= 0.0 && p.w_gas <= 1.50);
        assert!(p.buzzer_hz >= BUZZER_HZ_MIN && p.buzzer_hz <= BUZZER_HZ_MAX);
    }
}

#[kani::proof]
fn verify_median3_spike_rejection_and_no_panic() {
    let spike: f32 = kani::any();
    let base: f32 = kani::any();
    kani::assume(base.is_finite() && base >= cfg::V_VALID_MIN && base <= cfg::V_VALID_MAX);
    kani::assume(spike.is_finite() && spike >= 0.0 && spike <= 10.0);

    let mut m = Median3::new();
    let o1 = m.push(0.60);
    let o2 = m.push(spike);
    let o3 = m.push(base);
    assert!(o1.is_finite() && o2.is_finite() && o3.is_finite());

    // Single isolated high spike between two valid baseline readings must be rejected
    if spike > 0.60 && base <= 0.65 && spike > base {
        assert!(o3 <= 0.651 && o3 >= 0.599);
    }
}

#[kani::proof]
fn verify_hysteresis_fsm_transition_safety() {
    let init_state = match kani::any::<u8>() {
        0 => AlarmState::Normal,
        1 => AlarmState::Waspada,
        _ => AlarmState::Bahaya,
    };
    let mut fsm = HysteresisFSM {
        state: init_state,
        cnt_up: kani::any(),
        cnt_dn: kani::any(),
    };
    let fi = f32::from_bits(kani::any());
    let next = fsm.update(fi);

    assert!(next != AlarmState::Failsafe);
    if init_state == AlarmState::Bahaya {
        assert!(next != AlarmState::Normal);
    }
    if init_state == AlarmState::Normal && fi >= cfg::T_B_IN {
        assert!(next == AlarmState::Bahaya);
    }
    if next != init_state {
        assert!(fsm.cnt_up == 0 && fsm.cnt_dn == 0);
    }
}

#[kani::proof]
fn verify_target_duty_safety_table() {
    let mut fw = FirmwareCore::new();
    fw.mode = any_op_mode();
    fw.fi = f32::from_bits(kani::any());
    let st = any_alarm_state();
    let duty = fw.target_duty(st);

    assert!(duty.is_finite() && duty >= 0.0 && duty <= 100.0);
    match fw.mode {
        OpMode::ForceMax => {
            assert!(duty == 100.0);
        }
        OpMode::ForceOff => {
            assert!(duty == 0.0);
        }
        OpMode::Auto => match st {
            AlarmState::Normal => {
                assert!(duty == 0.0);
            }
            AlarmState::Waspada => {
                assert!(duty >= cfg::DUTY_WASPADA_MIN && duty <= cfg::DUTY_WASPADA_MAX);
            }
            AlarmState::Bahaya => {
                assert!(duty == 100.0);
            }
            AlarmState::Failsafe => {
                assert!(duty == cfg::DUTY_FAILSAFE);
            }
        },
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn verify_failsafe_trigger() {
    let mut fw = FirmwareCore::new();
    let bad_before: u8 = kani::any();
    kani::assume(bad_before < cfg::FS_INVALID_N);
    fw.bad = bad_before;

    let bad_vd: f32 = if kani::any() { 0.05 } else { 4.50 };
    let tel = fw.step(bad_vd, 0.0, 1, cfg::TS_S);
    if bad_before + 1 >= cfg::FS_INVALID_N {
        assert!(tel.state == AlarmState::Failsafe);
        assert!(tel.alarm == 3);
        assert!(tel.duty == cfg::DUTY_FAILSAFE);
    } else {
        assert!(tel.state != AlarmState::Failsafe);
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn verify_failsafe_recovery() {
    let mut fw = FirmwareCore::new();
    let _ = fw.force_failsafe();
    let good_before: u8 = kani::any();
    kani::assume(good_before < cfg::FS_RECOVER_N);
    fw.good = good_before;

    let tel = fw.step(0.60, 0.0, 6, cfg::TS_S);
    if good_before + 1 >= cfg::FS_RECOVER_N {
        assert!(tel.state != AlarmState::Failsafe);
    } else {
        assert!(tel.state == AlarmState::Failsafe);
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn verify_mqtt_decode_remaining_length_no_panic() {
    let buf: [u8; 5] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 5);
    if let Some((val, used)) = decode_remaining_length(&buf[..len]) {
        assert!(used >= 1 && used <= 4);
        assert!(used <= len);
        assert!(val <= 268_435_455);
        if used > 1 {
            assert!(buf[used - 1] != 0);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn verify_mqtt_parse_publish_no_panic() {
    let hdr: u8 = kani::any();
    let mut buf: [u8; 3] = kani::any();
    buf[2] &= 0x7F;
    let len: usize = kani::any();
    kani::assume(len <= 3);
    if let Some((topic, payload)) = parse_publish(hdr, &buf[..len]) {
        assert!(topic.len() + payload.len() <= len);
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn verify_mqtt_encode_publish_roundtrip() {
    let topic = "t1";
    let payload: [u8; 4] = kani::any();
    let retain: bool = kani::any();
    let mut buf = [0u8; 16];
    let n = encode_publish(&mut buf, topic, &payload, retain).unwrap();
    let (rem, used) = decode_remaining_length(&buf[1..n]).unwrap();
    assert!(rem == 2 + topic.len() + payload.len());
    let (dec_topic, dec_payload) = parse_publish(buf[0], &buf[1 + used..1 + used + rem]).unwrap();
    assert!(dec_topic == topic);
    assert!(dec_payload == &payload);
}

// `is_slot_erased` is verified bit-precisely across all 64-byte slots here;
// the binary-search `find_write_cursor` loop is proven unboundedly in
// `verus/karhutla_proofs.rs` and property-tested across capacities 0..=256.
#[kani::proof]
#[kani::unwind(65)]
fn verify_is_slot_erased_exact() {
    let raw: [u8; 64] = kani::any();
    let idx: usize = kani::any();
    kani::assume(idx < 64);
    if is_slot_erased(&raw) {
        assert!(raw[idx] == 0xFF);
    }
    if raw[idx] != 0xFF {
        assert!(!is_slot_erased(&raw));
    }
}

#[kani::proof]
fn verify_rtc_decode_no_panic_and_clock_halt() {
    let regs: [u8; 7] = kani::any();
    let res = decode_ds3231_regs(&regs);
    if regs[0] & 0x80 != 0 {
        assert!(res.is_none());
    }
    if let Some(dt) = res {
        assert!(dt.year >= 2000 && dt.year <= 2099);
        assert!(dt.month >= 1 && dt.month <= 12);
        assert!(dt.day >= 1 && dt.day <= 31);
        assert!(dt.hour < 24 && dt.min < 60 && dt.sec < 60);
    }
}

#[kani::proof]
fn verify_rtc_bcd_roundtrip() {
    let year: u16 = kani::any();
    let month: u8 = kani::any();
    let day: u8 = kani::any();
    let hour: u8 = kani::any();
    let min: u8 = kani::any();
    let sec: u8 = kani::any();

    kani::assume(year >= 2000 && year <= 2099);
    kani::assume(month >= 1 && month <= 12);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_d = match month {
        2 => {
            if leap { 29 } else { 28 }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    kani::assume(day >= 1 && day <= max_d);
    kani::assume(hour < 24 && min < 60 && sec < 60);

    let dt = RtcDateTime { year, month, day, hour, min, sec };
    let regs = encode_ds3231_regs(dt);
    assert!(decode_ds3231_regs(&regs) == Some(dt));
}

#[kani::proof]
#[kani::unwind(16)]
fn verify_buzzer_no_panic_and_normal_silent() {
    let st = any_alarm_state();
    let full: bool = kani::any();
    let now_ms: u64 = kani::any();
    let on = buzzer_on(st, full, now_ms);
    if matches!(st, AlarmState::Normal) && !full {
        assert!(!on);
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn verify_encode_base64_bounded() {
    let input: [u8; 9] = kani::any();
    let in_len: usize = kani::any();
    kani::assume(in_len <= 9);
    let mut out = [0u8; 16];
    let out_len: usize = kani::any();
    kani::assume(out_len <= 16);

    let need = in_len.div_ceil(3) * 4;
    let res = encode_base64(&input[..in_len], &mut out[..out_len]);
    if out_len < need {
        assert!(res.is_err());
    } else {
        assert!(res == Ok(need));
    }
}

#[kani::proof]
fn verify_wifi_cfg_bounds() {
    assert!(cfg::WIFI_SSID.len() <= 32);
    assert!(cfg::WIFI_FALLBACK_SSID.len() <= 32);
    if !cfg::WIFI_SSID.is_empty() {
        assert!(cfg::WIFI_PASS.len() >= 8 && cfg::WIFI_PASS.len() <= 63);
    }
    if !cfg::WIFI_FALLBACK_SSID.is_empty() {
        assert!(cfg::WIFI_FALLBACK_PASS.len() >= 8 && cfg::WIFI_FALLBACK_PASS.len() <= 63);
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn verify_wifi_failover_selection() {
    fn pick_ssid(tag: u8) -> &'static str {
        match tag {
            0 => "",
            1 => "A",
            _ => "B",
        }
    }
    let s0 = pick_ssid(kani::any());
    let s1 = pick_ssid(kani::any());
    let ssids = [s0, s1];
    let cur: usize = kani::any();

    let first = cfg::first_nonempty_wifi(&ssids);
    match first {
        None => {
            assert!(s0.is_empty() && s1.is_empty());
        }
        Some(i) => {
            assert!(i < ssids.len() && !ssids[i].is_empty());
            if !s0.is_empty() {
                assert!(i == 0);
            }
        }
    }

    let next = cfg::next_wifi_index(cur, &ssids);
    match next {
        None => {
            assert!(s0.is_empty() && s1.is_empty());
        }
        Some(i) => {
            assert!(i < ssids.len() && !ssids[i].is_empty());
            let norm = if cur < ssids.len() { cur } else { 0 };
            let other = 1 - norm;
            if !ssids[other].is_empty() && ssids[other] != ssids[norm] {
                assert!(i == other);
            }
        }
    }
}
