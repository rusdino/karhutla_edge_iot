//! Live-tunable Kalman / fusion parameters, passive piezo frequency, and their 32-byte Flash record.
use crate::record::crc32_ieee;

pub const PARAMS_PART_OFFSET: u32 = 0x3F_0000;
pub const PARAMS_PART_SIZE: u32 = 0x1000;
pub const PARAMS_RECORD_SIZE: usize = 32;

pub const BUZZER_HZ_DEFAULT: u32 = 3000;
pub const BUZZER_HZ_MIN: u32 = 500;
pub const BUZZER_HZ_MAX: u32 = 6000;

/// Normalize a piezo frequency into `500..=6000 Hz` (`0` maps to [`BUZZER_HZ_DEFAULT`]).
#[inline]
pub fn clamp_buzzer_hz(hz: u32) -> u32 {
    if hz == 0 {
        BUZZER_HZ_DEFAULT
    } else if hz < BUZZER_HZ_MIN {
        BUZZER_HZ_MIN
    } else if hz > BUZZER_HZ_MAX {
        BUZZER_HZ_MAX
    } else {
        hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuningMode {
    Fixed = 0,
    Tuning = 1,
}

impl TuningMode {
    pub fn as_str(self) -> &'static str {
        match self {
            TuningMode::Fixed => "FIXED",
            TuningMode::Tuning => "TUNING",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningParams {
    pub kf_q: f32,
    pub kf_r: f32,
    pub lead_s: f32,
    pub w_gas: f32,
    pub buzzer_hz: u32,
}

#[inline]
fn clampf(x: f32, lo: f32, hi: f32) -> f32 {
    if !(x >= lo) {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn finite_or(x: f32, d: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        d
    }
}

impl TuningParams {
    pub const fn factory_default() -> Self {
        Self {
            kf_q: 0.25,
            kf_r: 36.0,
            lead_s: 15.0,
            w_gas: 0.30,
            buzzer_hz: BUZZER_HZ_DEFAULT,
        }
    }

    pub const fn recommended_riil() -> Self {
        Self {
            kf_q: 0.15,
            kf_r: 49.0,
            lead_s: 7.0,
            w_gas: 0.75,
            buzzer_hz: BUZZER_HZ_DEFAULT,
        }
    }

    pub fn clamped(self) -> Self {
        let d = Self::factory_default();
        Self {
            kf_q: clampf(finite_or(self.kf_q, d.kf_q), 0.01, 2.00),
            kf_r: clampf(finite_or(self.kf_r, d.kf_r), 4.0, 200.0),
            lead_s: clampf(finite_or(self.lead_s, d.lead_s), 0.0, 20.0),
            w_gas: clampf(finite_or(self.w_gas, d.w_gas), 0.0, 1.50),
            buzzer_hz: clamp_buzzer_hz(self.buzzer_hz),
        }
    }

    pub fn encode(&self, out: &mut [u8; PARAMS_RECORD_SIZE]) {
        let p = self.clamped();
        out[0..4].copy_from_slice(b"KCFG");
        out[4] = 2;
        out[5..8].copy_from_slice(&[0; 3]);
        out[8..12].copy_from_slice(&p.kf_q.to_le_bytes());
        out[12..16].copy_from_slice(&p.kf_r.to_le_bytes());
        out[16..20].copy_from_slice(&p.lead_s.to_le_bytes());
        out[20..24].copy_from_slice(&p.w_gas.to_le_bytes());
        out[24..28].copy_from_slice(&p.buzzer_hz.to_le_bytes());
        let crc = crc32_ieee(&out[0..28]);
        out[28..32].copy_from_slice(&crc.to_le_bytes());
    }

    pub fn decode(raw: &[u8; PARAMS_RECORD_SIZE]) -> Option<Self> {
        if &raw[0..4] != b"KCFG" || (raw[4] != 1 && raw[4] != 2) {
            return None;
        }
        let stored = u32::from_le_bytes([raw[28], raw[29], raw[30], raw[31]]);
        if crc32_ieee(&raw[0..28]) != stored {
            return None;
        }
        let f = |i: usize| f32::from_le_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
        let buzzer_hz = if raw[4] >= 2 {
            u32::from_le_bytes([raw[24], raw[25], raw[26], raw[27]])
        } else {
            BUZZER_HZ_DEFAULT
        };
        let p = Self { kf_q: f(8), kf_r: f(12), lead_s: f(16), w_gas: f(20), buzzer_hz };
        if !(p.kf_q.is_finite() && p.kf_r.is_finite() && p.lead_s.is_finite() && p.w_gas.is_finite()) {
            return None;
        }
        Some(p.clamped())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tuning_clamp_and_non_finite() {
        let p = TuningParams { kf_q: 99.0, kf_r: 0.0, lead_s: -3.0, w_gas: 9.0, buzzer_hz: 99999 }
            .clamped();
        assert_eq!(
            p,
            TuningParams { kf_q: 2.0, kf_r: 4.0, lead_s: 0.0, w_gas: 1.5, buzzer_hz: BUZZER_HZ_MAX }
        );
        let n = TuningParams {
            kf_q: f32::NAN,
            kf_r: f32::INFINITY,
            lead_s: f32::NEG_INFINITY,
            w_gas: f32::NAN,
            buzzer_hz: 0,
        }
        .clamped();
        assert_eq!(n, TuningParams::factory_default());
        assert_eq!(clamp_buzzer_hz(100), BUZZER_HZ_MIN);
    }

    #[test]
    fn test_tuning_encode_decode_crc_and_erased() {
        let mut raw = [0u8; PARAMS_RECORD_SIZE];
        let mut p = TuningParams::recommended_riil();
        p.buzzer_hz = 2450;
        p.encode(&mut raw);
        assert_eq!(&raw[0..4], b"KCFG");
        assert_eq!(raw[4], 2);
        assert_eq!(TuningParams::decode(&raw), Some(p));
        for bit in 0..(PARAMS_RECORD_SIZE * 8) {
            let mut bad = raw;
            bad[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(TuningParams::decode(&bad), None, "bit {bit}");
        }
        assert_eq!(TuningParams::decode(&[0xFF; PARAMS_RECORD_SIZE]), None);

        // Legacy v1 record (bytes 24..28 zeroed) must still decode with default buzzer_hz.
        let mut v1 = [0u8; PARAMS_RECORD_SIZE];
        v1[0..4].copy_from_slice(b"KCFG");
        v1[4] = 1;
        v1[8..12].copy_from_slice(&0.15f32.to_le_bytes());
        v1[12..16].copy_from_slice(&49.0f32.to_le_bytes());
        v1[16..20].copy_from_slice(&7.0f32.to_le_bytes());
        v1[20..24].copy_from_slice(&0.75f32.to_le_bytes());
        let crc = crc32_ieee(&v1[0..28]);
        v1[28..32].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(TuningParams::decode(&v1), Some(TuningParams::recommended_riil()));
    }
}
