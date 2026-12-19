use super::*;
use crate::buzzer::buzzer_on;
use crate::mqtt_codec::{
    decode_remaining_length, encode_connect_with_lwt, encode_publish, encode_subscribe,
    parse_publish,
};
use crate::record::{
    encode_base64, find_write_cursor, BackupRecord, RecordError, FLAG_MODE_HILS, FLAG_RTC_VALID,
};
use crate::rtc::{
    datetime_to_epoch_utc, decode_ds3231_regs, encode_ds3231_regs, epoch_utc_to_datetime,
    RtcDateTime,
};
use proptest::prelude::*;

fn arb_cmd() -> impl Strategy<Value = Option<CmdMsg>> {
    prop_oneof![
        8 => Just(None),
        1 => Just(Some(CmdMsg::Auto)),
        1 => Just(Some(CmdMsg::ForceMax)),
        1 => Just(Some(CmdMsg::ForceOff)),
        1 => Just(Some(CmdMsg::Reset)),
    ]
}

fn arb_voltage() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => 0.10_f32..=4.20_f32,
        1 => -5.0_f32..=0.09_f32,
        1 => 4.21_f32..=10.0_f32,
        1 => prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY)],
    ]
}

fn arb_dt() -> impl Strategy<Value = f32> {
    prop_oneof![
        7 => 0.05_f32..=10.0_f32,
        1 => -5.0_f32..=0.0_f32,
        1 => prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY)],
    ]
}

fn arb_any_f32() -> impl Strategy<Value = f32> {
    any::<u32>().prop_map(f32::from_bits)
}

fn arb_alarm_state() -> impl Strategy<Value = AlarmState> {
    prop_oneof![
        Just(AlarmState::Normal),
        Just(AlarmState::Waspada),
        Just(AlarmState::Bahaya),
        Just(AlarmState::Failsafe),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn prop_firmware_core_step_invariants(
        steps in proptest::collection::vec((arb_voltage(), arb_voltage(), arb_dt(), arb_cmd()), 1..80),
        retune_at in 0usize..80,
        q_raw in arb_any_f32(),
        r_raw in arb_any_f32(),
        lead_raw in arb_any_f32(),
        w_raw in arb_any_f32(),
    ) {
        let mut fw = FirmwareCore::new();
        let mut prev_tel = fw.reset();

        for (idx, (vd, vm, dt, cmd)) in steps.into_iter().enumerate() {
            if idx == retune_at {
                fw.set_params(TuningParams {
                    kf_q: q_raw,
                    kf_r: r_raw,
                    lead_s: lead_raw,
                    w_gas: w_raw,
                    buzzer_hz: BUZZER_HZ_DEFAULT,
                });
            }

            let mut mode_before = fw.mode();
            let mut duty_before = prev_tel.duty;
            let mut applied_cmd = false;
            if let Some(c) = cmd {
                prev_tel = fw.apply_command(c);
                mode_before = prev_tel.mode;
                duty_before = prev_tel.duty;
                applied_cmd = true;
            }

            let tel = fw.step(vd, vm, (idx + 1) as u32, dt);

            prop_assert!(tel.duty.is_finite(), "duty not finite: {}", tel.duty);
            prop_assert!((0.0..=100.0).contains(&tel.duty), "duty out of range: {}", tel.duty);
            prop_assert!(tel.pm_raw.is_finite() && tel.pm_raw >= 0.0);
            prop_assert!(tel.pm.is_finite() && tel.pm >= 0.0);
            prop_assert!(tel.dcdt.is_finite());
            prop_assert!(tel.fi.is_finite());
            prop_assert!(tel.gas_ppm.is_finite() && tel.gas_ppm >= 0.0);
            prop_assert!(tel.g.is_finite() && (0.0..=1.0).contains(&tel.g));
            prop_assert!(
                tel.v0.is_finite()
                    && (cfg::DUST_V0 - cfg::V0_ADAPT_MAXDEV - 1e-5
                        ..=cfg::DUST_V0 + cfg::V0_ADAPT_MAXDEV + 1e-5)
                        .contains(&tel.v0)
            );
            prop_assert_eq!(tel.alarm, tel.state as u8);

            match tel.mode {
                OpMode::ForceMax => prop_assert!((tel.duty - 100.0).abs() < 1e-5),
                OpMode::ForceOff => prop_assert!(tel.duty.abs() < 1e-5),
                OpMode::Auto => match tel.state {
                    AlarmState::Bahaya => prop_assert!((tel.duty - 100.0).abs() < 1e-5),
                    AlarmState::Failsafe => {
                        prop_assert!((tel.duty - cfg::DUTY_FAILSAFE).abs() < 1e-5)
                    }
                    AlarmState::Normal | AlarmState::Waspada => {
                        if !applied_cmd && mode_before == OpMode::Auto {
                            prop_assert!(
                                (tel.duty - duty_before).abs() <= cfg::DUTY_SLEW + 1e-4,
                                "slew violated: {} -> {}",
                                duty_before,
                                tel.duty
                            );
                        }
                    }
                },
            }
            prev_tel = tel;
        }
    }

    #[test]
    fn prop_hysteresis_fsm_invariants(fis in proptest::collection::vec(arb_any_f32(), 1..128)) {
        let mut fsm = HysteresisFSM::new();
        for fi in fis {
            let prev = fsm.state;
            let next = fsm.update(fi);
            prop_assert_ne!(next, AlarmState::Failsafe);
            if prev == AlarmState::Bahaya {
                prop_assert_ne!(next, AlarmState::Normal, "skipped Waspada on downgrade");
            }
            if prev == AlarmState::Normal && fi >= cfg::T_B_IN {
                prop_assert_eq!(next, AlarmState::Bahaya);
            }
        }
    }

    #[test]
    fn prop_tuning_params_clamped_and_decode(
        kf_q in arb_any_f32(),
        kf_r in arb_any_f32(),
        lead_s in arb_any_f32(),
        w_gas in arb_any_f32(),
        buzzer_hz in any::<u32>(),
        raw_fuzz in prop::array::uniform32(any::<u8>()),
    ) {
        let p = TuningParams { kf_q, kf_r, lead_s, w_gas, buzzer_hz }.clamped();
        prop_assert!(p.kf_q.is_finite() && (0.01..=2.00).contains(&p.kf_q));
        prop_assert!(p.kf_r.is_finite() && (4.0..=200.0).contains(&p.kf_r));
        prop_assert!(p.lead_s.is_finite() && (0.0..=20.0).contains(&p.lead_s));
        prop_assert!(p.w_gas.is_finite() && (0.0..=1.50).contains(&p.w_gas));
        prop_assert!((BUZZER_HZ_MIN..=BUZZER_HZ_MAX).contains(&p.buzzer_hz));

        let mut buf = [0u8; PARAMS_RECORD_SIZE];
        p.encode(&mut buf);
        prop_assert_eq!(TuningParams::decode(&buf), Some(p));

        if let Some(decoded) = TuningParams::decode(&raw_fuzz) {
            prop_assert!(decoded.kf_q.is_finite() && (0.01..=2.00).contains(&decoded.kf_q));
            prop_assert!(decoded.kf_r.is_finite() && (4.0..=200.0).contains(&decoded.kf_r));
            prop_assert!(decoded.lead_s.is_finite() && (0.0..=20.0).contains(&decoded.lead_s));
            prop_assert!(decoded.w_gas.is_finite() && (0.0..=1.50).contains(&decoded.w_gas));
            prop_assert!((BUZZER_HZ_MIN..=BUZZER_HZ_MAX).contains(&decoded.buzzer_hz));
        }
    }

    #[test]
    fn prop_backup_record_roundtrip_and_fuzz(
        state in arb_alarm_state(),
        mode in prop_oneof![Just(OpMode::Auto), Just(OpMode::ForceMax), Just(OpMode::ForceOff)],
        flags in any::<u8>(),
        epoch_s in any::<u32>(),
        uptime_ms in any::<u32>(),
        seq in any::<u32>(),
        vals in prop::array::uniform10(-1e6_f32..=1e6_f32),
        raw_fuzz in proptest::collection::vec(any::<u8>(), 64),
    ) {
        let rec = BackupRecord {
            state,
            mode,
            flags: flags & (FLAG_RTC_VALID | FLAG_MODE_HILS),
            epoch_s,
            uptime_ms,
            seq,
            v_dust: vals[0],
            v_mq: vals[1],
            pm_raw: vals[2],
            pm: vals[3],
            dcdt: vals[4],
            gas_ppm: vals[5],
            g: vals[6],
            fi: vals[7],
            v0: vals[8],
            duty: vals[9],
        };
        let mut raw = [0u8; 64];
        rec.encode(&mut raw);
        prop_assert_eq!(BackupRecord::decode(&raw), Ok(rec));

        // Flip a byte outside magic -> must detect CRC or version error (never Ok unless identical)
        let mut corrupted = raw;
        corrupted[10] ^= 0x5A;
        prop_assert_eq!(BackupRecord::decode(&corrupted), Err(RecordError::CrcMismatch));

        let fuzz_arr: [u8; 64] = raw_fuzz.try_into().unwrap();
        let _ = BackupRecord::decode(&fuzz_arr);
    }

    #[test]
    fn prop_base64_valid_and_exact_len(input in proptest::collection::vec(any::<u8>(), 0..=512)) {
        let expected_len = input.len().div_ceil(3) * 4;
        let mut out = vec![0u8; expected_len + 8];
        let written = encode_base64(&input, &mut out).expect("sufficient output buffer");
        prop_assert_eq!(written, expected_len);
        for &b in &out[..written] {
            prop_assert!(
                b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=',
                "invalid base64 byte: {}",
                b
            );
        }
        if expected_len > 0 {
            let mut short = vec![0u8; expected_len - 1];
            prop_assert_eq!(encode_base64(&input, &mut short), Err(()));
        }
    }

    #[test]
    fn prop_find_write_cursor_matches_prefix(
        capacity in 0u32..=256,
        used_raw in 0u32..=256,
        has_torn in any::<bool>(),
    ) {
        let used = used_raw.min(capacity);
        let torn = if has_torn && used < capacity { Some(used) } else { None };
        let expected = if torn.is_some() { used + 1 } else { used };
        let mut reads = 0u32;
        let got = find_write_cursor::<(), _>(capacity, |idx| {
            reads += 1;
            let mut slot = [0xFFu8; 64];
            if idx < used {
                slot[0] = 0x4B;
            } else if Some(idx) == torn {
                slot[15] = 0x00;
            }
            Ok(slot)
        });
        prop_assert_eq!(got, Ok(expected));
        prop_assert!(reads <= 10);
    }

    #[test]
    fn prop_mqtt_codec_roundtrip_and_fuzz(
        topic in "[a-zA-Z0-9/_-]{1,40}",
        payload in proptest::collection::vec(any::<u8>(), 0..=300),
        retain in any::<bool>(),
        packet_id in any::<u16>(),
        keepalive in any::<u16>(),
        fuzz in proptest::collection::vec(any::<u8>(), 0..=64),
        hdr in any::<u8>(),
    ) {
        let mut buf = [0u8; 512];
        let n = encode_publish(&mut buf, &topic, &payload, retain).unwrap();
        let (rem, used) = decode_remaining_length(&buf[1..n]).unwrap();
        prop_assert_eq!(rem, 2 + topic.len() + payload.len());
        prop_assert_eq!(1 + used + rem, n);
        let (dec_topic, dec_payload) = parse_publish(buf[0], &buf[1 + used..n]).unwrap();
        prop_assert_eq!(dec_topic, topic.as_str());
        prop_assert_eq!(dec_payload, payload.as_slice());

        prop_assert!(encode_subscribe(&mut buf, packet_id, &topic).is_ok());
        prop_assert!(encode_connect_with_lwt(&mut buf, "kh", keepalive, &topic, &payload).is_ok());

        if let Some((v, len)) = decode_remaining_length(&fuzz) {
            prop_assert!((1..=4).contains(&len));
            prop_assert!(v <= 268_435_455);
            if len > 1 {
                prop_assert_ne!(fuzz[len - 1], 0);
            }
        }
        let _ = parse_publish(hdr, &fuzz);
    }

    #[test]
    fn prop_rtc_epoch_and_bcd_roundtrip(
        epoch in any::<u32>(),
        y_off in 0u16..100,
        month in 1u8..=12,
        day in 1u8..=31,
        hour in 0u8..24,
        min in 0u8..60,
        sec in 0u8..60,
        fuzz in prop::array::uniform7(any::<u8>()),
    ) {
        let dt_e = epoch_utc_to_datetime(epoch);
        prop_assert_eq!(datetime_to_epoch_utc(dt_e), Some(epoch));

        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                let y = 2000 + y_off;
                if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }
            }
            _ => 30,
        };
        let valid_dt = RtcDateTime {
            year: 2000 + y_off,
            month,
            day: day.min(max_day),
            hour,
            min,
            sec,
        };
        let regs = encode_ds3231_regs(valid_dt);
        prop_assert_eq!(decode_ds3231_regs(&regs), Some(valid_dt));

        let mut halt_regs = regs;
        halt_regs[0] |= 0x80;
        prop_assert_eq!(decode_ds3231_regs(&halt_regs), None);

        let _ = decode_ds3231_regs(&fuzz);
    }

    #[test]
    fn prop_buzzer_never_panics_and_periodic(
        state in arb_alarm_state(),
        storage_full in any::<bool>(),
        now_ms in 0u64..100_000_000_000u64,
    ) {
        let v = buzzer_on(state, storage_full, now_ms);
        if state == AlarmState::Normal && !storage_full {
            prop_assert!(!v);
        }
        let period = if !storage_full {
            match state {
                AlarmState::Normal => 1,
                AlarmState::Waspada | AlarmState::Failsafe => 2000,
                AlarmState::Bahaya => 400,
            }
        } else {
            match state {
                AlarmState::Normal | AlarmState::Waspada | AlarmState::Failsafe => 3000,
                AlarmState::Bahaya => 3200,
            }
        };
        prop_assert_eq!(v, buzzer_on(state, storage_full, now_ms + period));
    }
}
