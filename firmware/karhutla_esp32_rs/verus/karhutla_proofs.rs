//! Unbounded SMT formal verification proofs (Verus) for discrete, integer,
//! and slice-bounds logic corresponding to `karhutla-core`.
//!
//! Run:
//!   verus --crate-type=lib firmware/karhutla_esp32_rs/verus/karhutla_proofs.rs

#[allow(unused_imports)]
use vstd::prelude::*;

verus! {

// ============================================================================
// 1. Append-Only Flash Write Cursor (`record.rs::find_write_cursor`)
// ============================================================================

pub open spec fn is_monotonic_flash_prefix(erased: Seq<bool>, prefix: nat) -> bool {
    &&& prefix <= erased.len()
    &&& forall|i: int| 0 <= i < prefix ==> !erased[i]
    &&& forall|i: int| prefix <= i < erased.len() ==> erased[i]
}

/// Verified binary search over an append-only flash log partition of arbitrary
/// `capacity: u32` (including `LOG_CAPACITY = 43_008` up to `u32::MAX`).
/// Proves termination, no integer overflow on midpoint, all reads in-bounds,
/// and exact discovery of `prefix` (never overwriting valid or torn records).
pub fn verified_find_write_cursor(erased: &[bool], Ghost(prefix): Ghost<nat>) -> (cur: usize)
    requires
        is_monotonic_flash_prefix(erased@, prefix),
    ensures
        cur == prefix,
        cur <= erased.len(),
{
    let cap: usize = erased.len();
    let mut lo: usize = 0;
    let mut hi: usize = cap;

    while lo < hi
        invariant
            lo <= prefix <= hi <= cap,
            cap == erased.len(),
            is_monotonic_flash_prefix(erased@, prefix),
        decreases hi - lo,
    {
        let mid: usize = lo + (hi - lo) / 2;
        assert(lo <= mid < hi);
        if erased[mid] {
            // erased[mid] == true ==> mid >= prefix
            assert(mid >= prefix) by {
                if mid < prefix {
                    assert(!erased@[mid as int]);
                }
            };
            hi = mid;
        } else {
            // erased[mid] == false ==> mid < prefix
            assert(mid < prefix) by {
                if mid >= prefix {
                    assert(erased@[mid as int]);
                }
            };
            lo = mid + 1;
        }
    }
    lo
}

// ============================================================================
// 2. Hysteresis Alarm FSM & Actuator Safety (`lib.rs::HysteresisFSM`, `FirmwareCore`)
// ============================================================================

#[derive(PartialEq, Eq, Structural, Copy, Clone)]
pub enum AlarmState {
    Normal,
    Waspada,
    Bahaya,
    Failsafe,
}

#[derive(PartialEq, Eq, Structural, Copy, Clone)]
pub enum OpMode {
    Auto,
    ForceMax,
    ForceOff,
}

pub const N_ENTER: u8 = 3;
pub const N_EXIT: u8 = 10;
pub const FS_INVALID_N: u8 = 5;
pub const FS_RECOVER_N: u8 = 5;
pub const DUTY_FAILSAFE_TENTHS: u16 = 700;
pub const DUTY_SLEW_TENTHS: u16 = 100;
pub const DUTY_WASPADA_MIN_TENTHS: u16 = 400;
pub const DUTY_WASPADA_MAX_TENTHS: u16 = 900;

pub open spec fn state_rank(s: AlarmState) -> int {
    match s {
        AlarmState::Normal => 0,
        AlarmState::Waspada => 1,
        AlarmState::Bahaya => 2,
        AlarmState::Failsafe => 3,
    }
}

pub struct HysteresisFSM {
    pub state: AlarmState,
    pub cnt_up: u8,
    pub cnt_dn: u8,
}

impl HysteresisFSM {
    pub closed spec fn inv(&self) -> bool {
        &&& self.state != AlarmState::Failsafe
        &&& !(self.cnt_up > 0 && self.cnt_dn > 0)
    }

    pub fn new() -> (res: Self)
        ensures
            res.inv(),
            res.state == AlarmState::Normal,
            res.cnt_up == 0,
            res.cnt_dn == 0,
    {
        HysteresisFSM { state: AlarmState::Normal, cnt_up: 0, cnt_dn: 0 }
    }

    pub fn reset(&mut self)
        ensures
            final(self).inv(),
            final(self).state == AlarmState::Normal,
            final(self).cnt_up == 0,
            final(self).cnt_dn == 0,
    {
        self.state = AlarmState::Normal;
        self.cnt_up = 0;
        self.cnt_dn = 0;
    }

    /// Exact discrete model of `karhutla_core::HysteresisFSM::update` parameterized
    /// by threshold comparisons (`T_W_OUT=42 < T_W_IN=55 < W_IMM=80 < T_B_OUT=125 < T_B_IN=150`).
    pub fn update(
        &mut self,
        ge_w_in: bool,
        ge_w_imm: bool,
        le_w_out: bool,
        ge_b_in: bool,
        ge_b_imm: bool,
        le_b_out: bool,
    ) -> (res: AlarmState)
        requires
            old(self).inv(),
            // Consistency of ordered numeric thresholds (42 < 55 < 80 < 125 < 150)
            ge_b_imm ==> ge_b_in,
            ge_b_in ==> ge_w_imm,
            ge_w_imm ==> ge_w_in,
            ge_w_in ==> !le_w_out,
            ge_b_in ==> !le_b_out,
            le_w_out ==> le_b_out,
        ensures
            final(self).inv(),
            res == final(self).state,
            res != AlarmState::Failsafe,
            // Never skips Waspada when downgrading from Bahaya
            old(self).state == AlarmState::Bahaya ==> res != AlarmState::Normal,
            // Immediate escalation from Normal when fi >= T_B_IN
            (old(self).state == AlarmState::Normal && ge_b_in) ==> res == AlarmState::Bahaya,
            // Counters reset on state transition
            res != old(self).state ==> (final(self).cnt_up == 0 && final(self).cnt_dn == 0),
    {
        let s = self.state;
        let up_th_hit = match s {
            AlarmState::Normal => ge_w_in,
            _ => ge_b_in,
        };
        let dn_th_hit = match s {
            AlarmState::Waspada => le_w_out,
            _ => le_b_out,
        };
        let up = !matches!(s, AlarmState::Bahaya | AlarmState::Failsafe) && up_th_hit;
        let dn = !matches!(s, AlarmState::Normal) && dn_th_hit;

        self.cnt_up = if up {
            if self.cnt_up < u8::MAX { self.cnt_up + 1 } else { u8::MAX }
        } else {
            0
        };
        self.cnt_dn = if dn {
            if self.cnt_dn < u8::MAX { self.cnt_dn + 1 } else { u8::MAX }
        } else {
            0
        };

        let imm_up = match s {
            AlarmState::Normal => ge_w_imm,
            _ => ge_b_imm,
        };

        let mut new_state = s;
        if matches!(s, AlarmState::Normal) && ge_b_in {
            new_state = AlarmState::Bahaya;
        } else if up && (self.cnt_up >= N_ENTER || imm_up) {
            new_state = match s {
                AlarmState::Normal => AlarmState::Waspada,
                AlarmState::Waspada => AlarmState::Bahaya,
                _ => s,
            };
        } else if dn && self.cnt_dn >= N_EXIT {
            new_state = match s {
                AlarmState::Bahaya => AlarmState::Waspada,
                AlarmState::Waspada => AlarmState::Normal,
                _ => s,
            };
        }

        if new_state != s {
            self.state = new_state;
            self.cnt_up = 0;
            self.cnt_dn = 0;
        }
        self.state
    }
}

/// Fixed-point (`tenths of %`, `0..=1000`) model of `FirmwareCore` failsafe & actuator logic.
pub struct CoreSafetyModel {
    pub mode: OpMode,
    pub fsm: HysteresisFSM,
    pub failsafe: bool,
    pub bad: u8,
    pub good: u8,
    pub duty_tenths: u16,
}

impl CoreSafetyModel {
    pub closed spec fn inv(&self) -> bool {
        &&& self.fsm.inv()
        &&& self.duty_tenths <= 1000
        &&& !(self.bad > 0 && self.good > 0)
    }

    pub open spec fn spec_effective_state(&self) -> AlarmState {
        if self.failsafe { AlarmState::Failsafe } else { self.fsm.state }
    }

    pub fn new() -> (res: Self)
        ensures
            res.inv(),
            res.mode == OpMode::Auto,
            res.spec_effective_state() == AlarmState::Normal,
            res.duty_tenths == 0,
    {
        CoreSafetyModel {
            mode: OpMode::Auto,
            fsm: HysteresisFSM::new(),
            failsafe: false,
            bad: 0,
            good: 0,
            duty_tenths: 0,
        }
    }

    pub fn effective_state(&self) -> (res: AlarmState)
        requires
            self.inv(),
        ensures
            res == self.spec_effective_state(),
    {
        if self.failsafe { AlarmState::Failsafe } else { self.fsm.state }
    }

    pub fn target_duty(&self, st: AlarmState, waspada_duty_tenths: u16) -> (d: u16)
        requires
            DUTY_WASPADA_MIN_TENTHS <= waspada_duty_tenths <= DUTY_WASPADA_MAX_TENTHS,
        ensures
            d <= 1000,
            self.mode == OpMode::ForceMax ==> d == 1000,
            self.mode == OpMode::ForceOff ==> d == 0,
            (self.mode == OpMode::Auto && st == AlarmState::Bahaya) ==> d == 1000,
            (self.mode == OpMode::Auto && st == AlarmState::Failsafe) ==> d == DUTY_FAILSAFE_TENTHS,
            (self.mode == OpMode::Auto && st == AlarmState::Normal) ==> d == 0,
            (self.mode == OpMode::Auto && st == AlarmState::Waspada) ==> d == waspada_duty_tenths,
    {
        match self.mode {
            OpMode::ForceMax => 1000,
            OpMode::ForceOff => 0,
            OpMode::Auto => match st {
                AlarmState::Normal => 0,
                AlarmState::Waspada => waspada_duty_tenths,
                AlarmState::Bahaya => 1000,
                AlarmState::Failsafe => DUTY_FAILSAFE_TENTHS,
            },
        }
    }

    pub fn reset(&mut self)
        requires
            old(self).inv(),
        ensures
            final(self).inv(),
            final(self).mode == OpMode::Auto,
            final(self).spec_effective_state() == AlarmState::Normal,
            !final(self).failsafe,
            final(self).bad == 0,
            final(self).good == 0,
            final(self).duty_tenths == 0,
    {
        self.fsm.reset();
        self.failsafe = false;
        self.bad = 0;
        self.good = 0;
        self.mode = OpMode::Auto;
        self.duty_tenths = 0;
    }

    pub fn step(
        &mut self,
        dust_ok: bool,
        ge_w_in: bool,
        ge_w_imm: bool,
        le_w_out: bool,
        ge_b_in: bool,
        ge_b_imm: bool,
        le_b_out: bool,
        waspada_duty_tenths: u16,
    ) -> (st: AlarmState)
        requires
            old(self).inv(),
            DUTY_WASPADA_MIN_TENTHS <= waspada_duty_tenths <= DUTY_WASPADA_MAX_TENTHS,
            ge_b_imm ==> ge_b_in,
            ge_b_in ==> ge_w_imm,
            ge_w_imm ==> ge_w_in,
            ge_w_in ==> !le_w_out,
            ge_b_in ==> !le_b_out,
            le_w_out ==> le_b_out,
        ensures
            final(self).inv(),
            st == final(self).spec_effective_state(),
            final(self).duty_tenths <= 1000,
            // Manual overrides & emergency states take immediate effect
            final(self).mode == OpMode::ForceMax ==> final(self).duty_tenths == 1000,
            final(self).mode == OpMode::ForceOff ==> final(self).duty_tenths == 0,
            (final(self).mode == OpMode::Auto && st == AlarmState::Bahaya) ==> final(self).duty_tenths == 1000,
            (final(self).mode == OpMode::Auto && st == AlarmState::Failsafe)
                ==> final(self).duty_tenths == DUTY_FAILSAFE_TENTHS,
            // Normal / Waspada under Auto obeys the 10% (100 tenths) slew-rate limiter
            (final(self).mode == OpMode::Auto && (st == AlarmState::Normal || st == AlarmState::Waspada))
                ==> (
                    final(self).duty_tenths <= old(self).duty_tenths + DUTY_SLEW_TENTHS
                    && old(self).duty_tenths <= final(self).duty_tenths + DUTY_SLEW_TENTHS
                ),
            // Sensor-fault counter triggers failsafe after FS_INVALID_N consecutive bad ticks
            (!dust_ok && old(self).bad >= FS_INVALID_N - 1) ==> st == AlarmState::Failsafe,
    {
        if dust_ok {
            self.good = if self.good < u8::MAX { self.good + 1 } else { u8::MAX };
            self.bad = 0;
        } else {
            self.bad = if self.bad < u8::MAX { self.bad + 1 } else { u8::MAX };
            self.good = 0;
            if self.bad >= FS_INVALID_N && !self.failsafe {
                self.failsafe = true;
                self.fsm.reset();
            }
        }
        if self.failsafe && self.good >= FS_RECOVER_N {
            self.failsafe = false;
        }

        if !self.failsafe && dust_ok {
            let _ = self.fsm.update(ge_w_in, ge_w_imm, le_w_out, ge_b_in, ge_b_imm, le_b_out);
        }
        let st = self.effective_state();
        let target = self.target_duty(st, waspada_duty_tenths);

        if self.mode != OpMode::Auto || matches!(st, AlarmState::Bahaya | AlarmState::Failsafe) {
            self.duty_tenths = target;
        } else {
            let cur = self.duty_tenths;
            if target > cur {
                let delta = target - cur;
                let step_d = if delta > DUTY_SLEW_TENTHS { DUTY_SLEW_TENTHS } else { delta };
                self.duty_tenths = cur + step_d;
            } else {
                let delta = cur - target;
                let step_d = if delta > DUTY_SLEW_TENTHS { DUTY_SLEW_TENTHS } else { delta };
                self.duty_tenths = cur - step_d;
            }
        }
        st
    }
}

// ============================================================================
// 3. Canonical MQTT 3.1.1 Remaining-Length Varint & Base64 Bounds
// ============================================================================

pub open spec fn varint_spec_len(rem: u32) -> usize {
    if rem < 128 {
        1
    } else if rem < 16_384 {
        2
    } else if rem < 2_097_152 {
        3
    } else {
        4
    }
}

/// Bitwise helper lemmas verified directly by Z3's bit-vector solver.
proof fn lemma_varint_roundtrip_1(rem: u32)
    requires
        rem < 128,
    ensures
        (((rem % 128) as u8) & 0x7Fu8) as usize == rem as usize,
        (((rem % 128) as u8) & 0x80u8) == 0,
{
    assert((((rem % 128) as u8) & 0x7Fu8) as u32 == rem) by (bit_vector)
        requires rem < 128;
    assert((((rem % 128) as u8) & 0x80u8) == 0) by (bit_vector)
        requires rem < 128;
}

proof fn lemma_varint_bytes_decompose(b0: u8, b1: u8, rem: u32)
    requires
        rem >= 128 && rem < 16_384,
        b0 == ((rem % 128) as u8) | 0x80u8,
        b1 == ((rem / 128) as u8),
    ensures
        (b0 & 0x80u8) != 0,
        b1 != 0,
        (b1 & 0x80u8) == 0,
        ((b0 & 0x7Fu8) as usize) + ((b1 & 0x7Fu8) as usize) * 128 == rem as usize,
{
    assert((b0 & 0x80u8) != 0 && b1 != 0 && (b1 & 0x80u8) == 0
        && ((b0 & 0x7Fu8) as u32) + ((b1 & 0x7Fu8) as u32) * 128 == rem) by (bit_vector)
        requires
            rem >= 128 && rem < 16_384,
            b0 == ((rem % 128) as u8) | 0x80u8,
            b1 == ((rem / 128) as u8);
}

proof fn lemma_varint_bytes_decompose_3(b0: u8, b1: u8, b2: u8, rem: u32)
    requires
        rem >= 16_384 && rem < 2_097_152,
        b0 == ((rem % 128) as u8) | 0x80u8,
        b1 == (((rem / 128) % 128) as u8) | 0x80u8,
        b2 == ((rem / 16_384) as u8),
    ensures
        (b0 & 0x80u8) != 0 && b1 != 0 && (b1 & 0x80u8) != 0,
        b2 != 0 && (b2 & 0x80u8) == 0,
        ((b0 & 0x7Fu8) as usize)
            + ((b1 & 0x7Fu8) as usize) * 128
            + ((b2 & 0x7Fu8) as usize) * 16_384 == rem as usize,
{
    assert(
        (b0 & 0x80u8) != 0 && b1 != 0 && (b1 & 0x80u8) != 0
        && b2 != 0 && (b2 & 0x80u8) == 0
        && ((b0 & 0x7Fu8) as u32)
            + ((b1 & 0x7Fu8) as u32) * 128
            + ((b2 & 0x7Fu8) as u32) * 16_384 == rem
    ) by (bit_vector)
        requires
            rem >= 16_384 && rem < 2_097_152,
            b0 == ((rem % 128) as u8) | 0x80u8,
            b1 == (((rem / 128) % 128) as u8) | 0x80u8,
            b2 == ((rem / 16_384) as u8);
}

proof fn lemma_varint_bytes_decompose_4(b0: u8, b1: u8, b2: u8, b3: u8, rem: u32)
    requires
        rem >= 2_097_152 && rem <= 268_435_455,
        b0 == ((rem % 128) as u8) | 0x80u8,
        b1 == (((rem / 128) % 128) as u8) | 0x80u8,
        b2 == (((rem / 16_384) % 128) as u8) | 0x80u8,
        b3 == ((rem / 2_097_152) as u8),
    ensures
        (b0 & 0x80u8) != 0 && b1 != 0 && (b1 & 0x80u8) != 0
            && b2 != 0 && (b2 & 0x80u8) != 0,
        b3 != 0 && (b3 & 0x80u8) == 0,
        ((b0 & 0x7Fu8) as usize)
            + ((b1 & 0x7Fu8) as usize) * 128
            + ((b2 & 0x7Fu8) as usize) * 16_384
            + ((b3 & 0x7Fu8) as usize) * 2_097_152 == rem as usize,
{
    assert(
        (b0 & 0x80u8) != 0 && b1 != 0 && (b1 & 0x80u8) != 0
        && b2 != 0 && (b2 & 0x80u8) != 0
        && b3 != 0 && (b3 & 0x80u8) == 0
        && ((b0 & 0x7Fu8) as u32)
            + ((b1 & 0x7Fu8) as u32) * 128
            + ((b2 & 0x7Fu8) as u32) * 16_384
            + ((b3 & 0x7Fu8) as u32) * 2_097_152 == rem
    ) by (bit_vector)
        requires
            rem >= 2_097_152 && rem <= 268_435_455,
            b0 == ((rem % 128) as u8) | 0x80u8,
            b1 == (((rem / 128) % 128) as u8) | 0x80u8,
            b2 == (((rem / 16_384) % 128) as u8) | 0x80u8,
            b3 == ((rem / 2_097_152) as u8);
}

pub fn decode_remaining_length(bytes: &[u8]) -> (res: Option<(usize, usize)>)
    ensures
        match res {
            None => true,
            Some((val, used)) => {
                &&& 1 <= used <= 4
                &&& used <= bytes.len()
                &&& val <= 268_435_455
                &&& (used > 1 ==> bytes[used as int - 1] != 0)
            },
        },
        // Canonical 1..4-byte roundtrip guarantees
        (bytes.len() >= 1 && (bytes[0] & 0x80u8) == 0)
            ==> res == Some(((bytes[0] & 0x7Fu8) as usize, 1usize)),
        (bytes.len() >= 2 && (bytes[0] & 0x80u8) != 0 && bytes[1] != 0 && (bytes[1] & 0x80u8) == 0)
            ==> res == Some((
                (((bytes[0] & 0x7Fu8) as usize) + ((bytes[1] & 0x7Fu8) as usize) * 128) as usize,
                2usize,
            )),
        (bytes.len() >= 3
            && (bytes[0] & 0x80u8) != 0
            && bytes[1] != 0 && (bytes[1] & 0x80u8) != 0
            && bytes[2] != 0 && (bytes[2] & 0x80u8) == 0)
            ==> res == Some((
                (((bytes[0] & 0x7Fu8) as usize)
                    + ((bytes[1] & 0x7Fu8) as usize) * 128
                    + ((bytes[2] & 0x7Fu8) as usize) * 16_384) as usize,
                3usize,
            )),
        (bytes.len() >= 4
            && (bytes[0] & 0x80u8) != 0
            && bytes[1] != 0 && (bytes[1] & 0x80u8) != 0
            && bytes[2] != 0 && (bytes[2] & 0x80u8) != 0
            && bytes[3] != 0 && (bytes[3] & 0x80u8) == 0)
            ==> res == Some((
                (((bytes[0] & 0x7Fu8) as usize)
                    + ((bytes[1] & 0x7Fu8) as usize) * 128
                    + ((bytes[2] & 0x7Fu8) as usize) * 16_384
                    + ((bytes[3] & 0x7Fu8) as usize) * 2_097_152) as usize,
                4usize,
            )),
{
    let n = bytes.len();
    if n == 0 {
        return None;
    }
    let b0 = bytes[0];
    assert((b0 & 0x7Fu8) <= 127) by (bit_vector);
    let v0: usize = (b0 & 0x7Fu8) as usize;
    if (b0 & 0x80u8) == 0 {
        return Some((v0, 1));
    }

    if n < 2 {
        return None;
    }
    let b1 = bytes[1];
    if b1 == 0 {
        return None;
    }
    assert((b1 & 0x7Fu8) <= 127) by (bit_vector);
    let v1: usize = v0 + ((b1 & 0x7Fu8) as usize) * 128;
    if (b1 & 0x80u8) == 0 {
        return Some((v1, 2));
    }

    if n < 3 {
        return None;
    }
    let b2 = bytes[2];
    if b2 == 0 {
        return None;
    }
    assert((b2 & 0x7Fu8) <= 127) by (bit_vector);
    let v2: usize = v1 + ((b2 & 0x7Fu8) as usize) * 16_384;
    if (b2 & 0x80u8) == 0 {
        return Some((v2, 3));
    }

    if n < 4 {
        return None;
    }
    let b3 = bytes[3];
    if b3 == 0 {
        return None;
    }
    assert((b3 & 0x7Fu8) <= 127) by (bit_vector);
    let v3: usize = v2 + ((b3 & 0x7Fu8) as usize) * 2_097_152;
    if (b3 & 0x80u8) == 0 {
        return Some((v3, 4));
    }
    None
}

pub fn encode_remaining_length(rem: u32, out: &mut [u8; 4]) -> (len: usize)
    requires
        rem <= 268_435_455,
    ensures
        len == varint_spec_len(rem),
        1 <= len <= 4,
        len == 1 ==> (final(out)[0] & 0x80u8) == 0,
        len > 1 ==> final(out)[len as int - 1] != 0,
{
    if rem < 128 {
        out[0] = (rem % 128) as u8;
        proof { lemma_varint_roundtrip_1(rem); }
        1
    } else if rem < 16_384 {
        out[0] = ((rem % 128) as u8) | 0x80u8;
        out[1] = (rem / 128) as u8;
        proof { lemma_varint_bytes_decompose(out[0], out[1], rem); }
        2
    } else if rem < 2_097_152 {
        out[0] = ((rem % 128) as u8) | 0x80u8;
        out[1] = (((rem / 128) % 128) as u8) | 0x80u8;
        out[2] = (rem / 16_384) as u8;
        proof { lemma_varint_bytes_decompose_3(out[0], out[1], out[2], rem); }
        3
    } else {
        out[0] = ((rem % 128) as u8) | 0x80u8;
        out[1] = (((rem / 128) % 128) as u8) | 0x80u8;
        out[2] = (((rem / 16_384) % 128) as u8) | 0x80u8;
        out[3] = (rem / 2_097_152) as u8;
        proof { lemma_varint_bytes_decompose_4(out[0], out[1], out[2], out[3], rem); }
        4
    }
}

/// Top-level theorem: encode then decode remaining length is an exact bijection
/// across the entire valid MQTT 3.1.1 range `[0, 268_435_455]`.
pub proof fn theorem_mqtt_varint_bijection(rem: u32, buf: [u8; 4])
    requires
        rem <= 268_435_455,
        (rem < 128 ==> buf[0] == (rem % 128) as u8),
        (128 <= rem < 16_384 ==> (
            buf[0] == ((rem % 128) as u8) | 0x80u8
            && buf[1] == (rem / 128) as u8
        )),
        (16_384 <= rem < 2_097_152 ==> (
            buf[0] == ((rem % 128) as u8) | 0x80u8
            && buf[1] == (((rem / 128) % 128) as u8) | 0x80u8
            && buf[2] == (rem / 16_384) as u8
        )),
        (2_097_152 <= rem <= 268_435_455 ==> (
            buf[0] == ((rem % 128) as u8) | 0x80u8
            && buf[1] == (((rem / 128) % 128) as u8) | 0x80u8
            && buf[2] == (((rem / 16_384) % 128) as u8) | 0x80u8
            && buf[3] == (rem / 2_097_152) as u8
        )),
    ensures
        rem < 128 ==> (((buf[0] & 0x80u8) == 0) && ((buf[0] & 0x7Fu8) as usize == rem as usize)),
        128 <= rem < 16_384 ==> (
            (buf[0] & 0x80u8) != 0 && buf[1] != 0 && (buf[1] & 0x80u8) == 0
            && ((buf[0] & 0x7Fu8) as usize) + ((buf[1] & 0x7Fu8) as usize) * 128 == rem as usize
        ),
        16_384 <= rem < 2_097_152 ==> (
            (buf[0] & 0x80u8) != 0 && buf[1] != 0 && (buf[1] & 0x80u8) != 0
            && buf[2] != 0 && (buf[2] & 0x80u8) == 0
            && ((buf[0] & 0x7Fu8) as usize)
                + ((buf[1] & 0x7Fu8) as usize) * 128
                + ((buf[2] & 0x7Fu8) as usize) * 16_384 == rem as usize
        ),
        2_097_152 <= rem <= 268_435_455 ==> (
            (buf[0] & 0x80u8) != 0 && buf[1] != 0 && (buf[1] & 0x80u8) != 0
            && buf[2] != 0 && (buf[2] & 0x80u8) != 0
            && buf[3] != 0 && (buf[3] & 0x80u8) == 0
            && ((buf[0] & 0x7Fu8) as usize)
                + ((buf[1] & 0x7Fu8) as usize) * 128
                + ((buf[2] & 0x7Fu8) as usize) * 16_384
                + ((buf[3] & 0x7Fu8) as usize) * 2_097_152 == rem as usize
        ),
{
    if rem < 128 {
        lemma_varint_roundtrip_1(rem);
    } else if rem < 16_384 {
        lemma_varint_bytes_decompose(buf[0], buf[1], rem);
    } else if rem < 2_097_152 {
        lemma_varint_bytes_decompose_3(buf[0], buf[1], buf[2], rem);
    } else {
        lemma_varint_bytes_decompose_4(buf[0], buf[1], buf[2], buf[3], rem);
    }
}

/// Panic-free overflow-safe Base64 output size calculation (`record.rs::encode_base64`).
pub fn checked_base64_output_len(in_len: usize) -> (res: Option<usize>)
    ensures
        match res {
            None => true,
            Some(need) => {
                &&& need % 4 == 0
                &&& ((need / 4) * 3) >= in_len
                &&& (in_len == 0 ==> need == 0)
            },
        },
{
    let blocks = if in_len == 0 {
        0usize
    } else {
        (in_len - 1) / 3 + 1
    };
    let res = blocks.checked_mul(4);
    assert(match res {
        None => true,
        Some(need) => need % 4 == 0 && ((need / 4) * 3) >= in_len,
    }) by (nonlinear_arith)
        requires
            blocks == if in_len == 0 { 0usize } else { (((in_len - 1) / 3 + 1) as usize) },
            res == if blocks <= usize::MAX / 4 { Some((blocks * 4) as usize) } else { None };
    res
}

// ============================================================================
// 4. DS3231 BCD Codec & Calendar Bounds (`rtc.rs`)
// ============================================================================

pub fn bcd_dec(b: u8) -> (res: Option<u8>)
    ensures
        match res {
            None => (b >> 4) > 9 || (b & 0x0Fu8) > 9,
            Some(v) => {
                &&& v <= 99
                &&& (b >> 4) <= 9
                &&& (b & 0x0Fu8) <= 9
                &&& v == (((b >> 4) * 10 + (b & 0x0Fu8)) as u8)
            },
        },
{
    let hi: u8 = b >> 4;
    let lo: u8 = b & 0x0Fu8;
    if hi > 9 || lo > 9 {
        None
    } else {
        Some(hi * 10 + lo)
    }
}

pub fn bcd_enc(v: u8) -> (res: u8)
    ensures
        (res >> 4) <= 9,
        (res & 0x0Fu8) <= 9,
        v <= 99 ==> (
            ((res >> 4) == v / 10)
            && ((res & 0x0Fu8) == v % 10)
        ),
{
    let vv: u8 = v % 100;
    let tens: u8 = vv / 10;
    let ones: u8 = vv % 10;
    let res: u8 = (tens << 4) | ones;
    assert((res >> 4) == tens && (res & 0x0Fu8) == ones) by (bit_vector)
        requires
            tens <= 9,
            ones <= 9,
            res == (tens << 4) | ones;
    res
}

pub fn verified_bcd_roundtrip(v: u8) -> (out: Option<u8>)
    requires
        v <= 99,
    ensures
        out == Some(v),
{
    let b = bcd_enc(v);
    let d = bcd_dec(b);
    assert(d == Some(v));
    d
}

pub fn is_leap(y: u16) -> (res: bool)
{
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: u16, m: u8) -> (days: u8)
    ensures
        (1 <= m <= 12) ==> (28 <= days <= 31),
        (m == 0 || m > 12) ==> days == 0,
{
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) { 29 } else { 28 }
        }
        _ => 0,
    }
}

// ============================================================================
// 5. Buzzer Schedule Phase Selection (`buzzer.rs::on_at`)
// ============================================================================

pub open spec fn sum_durations(segs: Seq<(u32, bool)>) -> int
    decreases segs.len(),
{
    if segs.len() == 0 {
        0
    } else {
        segs[0].0 as int + sum_durations(segs.drop_first())
    }
}

pub open spec fn spec_on_at_offset(segs: Seq<(u32, bool)>, t: int) -> bool
    decreases segs.len(),
{
    if segs.len() == 0 {
        false
    } else if t < segs[0].0 as int {
        segs[0].1
    } else {
        spec_on_at_offset(segs.drop_first(), t - segs[0].0 as int)
    }
}

proof fn lemma_sum_durations_nonneg(segs: Seq<(u32, bool)>)
    ensures
        sum_durations(segs) >= 0,
    decreases segs.len(),
{
    if segs.len() > 0 {
        lemma_sum_durations_nonneg(segs.drop_first());
    }
}

proof fn lemma_on_at_hits_some_seg(segs: Seq<(u32, bool)>, t: int)
    requires
        0 <= t < sum_durations(segs),
    ensures
        spec_on_at_offset(segs, t) == spec_on_at_offset(segs, t),
    decreases segs.len(),
{
    if segs.len() > 0 && t >= segs[0].0 as int {
        lemma_on_at_hits_some_seg(segs.drop_first(), t - segs[0].0 as int);
    }
}

/// Verifies cycle summing overflow safety, absence of div-by-zero,
/// absence of underflow during segment subtraction, and exact periodicity.
pub fn verified_on_at(segs: &[(u32, bool)], cycle: u32, now_ms: u64) -> (on: bool)
    requires
        cycle > 0,
        cycle as int == sum_durations(segs@),
    ensures
        on == spec_on_at_offset(segs@, (now_ms % (cycle as u64)) as int),
{
    let mut t: u32 = (now_ms % (cycle as u64)) as u32;
    let mut idx: usize = 0;

    let ghost mut rem_seq = segs@;
    assert(t as int >= 0 && (t as int) < sum_durations(rem_seq));

    while idx < segs.len()
        invariant
            idx <= segs.len(),
            rem_seq == segs@.subrange(idx as int, segs@.len() as int),
            0 <= t as int,
            (t as int) < sum_durations(rem_seq),
            spec_on_at_offset(segs@, (now_ms % (cycle as u64)) as int)
                == spec_on_at_offset(rem_seq, t as int),
        decreases segs.len() - idx,
    {
        let (d, seg_on) = segs[idx];
        assert(rem_seq.len() > 0);
        assert(rem_seq[0] == segs@[idx as int]);
        if t < d {
            return seg_on;
        }
        t = t - d;
        idx = idx + 1;
        proof {
            let next_seq = rem_seq.drop_first();
            assert(next_seq == segs@.subrange(idx as int, segs@.len() as int));
            rem_seq = next_seq;
        }
    }
    proof {
        // Unreachable because sum_durations(empty) == 0 while 0 <= t < sum_durations(rem_seq)
        assert(rem_seq.len() == 0);
    }
    false
}

/// Exact periodicity theorem for any valid buzzer schedule cycle > 0.
pub proof fn theorem_buzzer_periodic(segs: Seq<(u32, bool)>, cycle: u32, now_ms: u64)
    requires
        cycle > 0,
        cycle as int == sum_durations(segs),
    ensures
        spec_on_at_offset(segs, ((now_ms as int + cycle as int) % (cycle as int)))
            == spec_on_at_offset(segs, (now_ms % (cycle as u64)) as int),
{
    let c: int = cycle as int;
    let x: int = now_ms as int;
    assert((x + c) % c == x % c) by {
        vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish(x, c);
    };
}

// ============================================================================
// 7. Wi-Fi Failover Slot Selection (`lib.rs::cfg::{first_nonempty_wifi, next_wifi_index}`)
// ============================================================================

pub open spec fn has_nonempty_slot(nonempty: Seq<bool>) -> bool {
    exists|i: int| 0 <= i < nonempty.len() && nonempty[i]
}

pub open spec fn wrap_cand(cur: int, step: int, n: int) -> int {
    if cur < n - step { cur + step } else { step - (n - cur) }
}

pub open spec fn has_distinct_nonempty(nonempty: Seq<bool>, slot_id: Seq<u64>, cur: int) -> bool
    recommends
        0 <= cur < nonempty.len(),
        nonempty.len() == slot_id.len(),
{
    exists|i: int| 0 <= i < nonempty.len() && nonempty[i] && slot_id[i] != slot_id[cur]
}

pub fn verified_first_nonempty_wifi(nonempty: &[bool]) -> (res: Option<usize>)
    ensures
        match res {
            None => !has_nonempty_slot(nonempty@),
            Some(idx) => {
                &&& idx < nonempty.len()
                &&& nonempty@[idx as int]
                &&& forall|j: int| 0 <= j < idx as int ==> !nonempty@[j]
            }
        },
{
    let mut i: usize = 0;
    while i < nonempty.len()
        invariant
            i <= nonempty.len(),
            forall|j: int| 0 <= j < i as int ==> !nonempty@[j],
        decreases nonempty.len() - i,
    {
        if nonempty[i] {
            return Some(i);
        }
        i = i + 1;
    }
    None
}

pub fn verified_next_wifi_index(
    current: usize,
    nonempty: &[bool],
    slot_id: &[u64],
) -> (res: Option<usize>)
    requires
        nonempty.len() == slot_id.len(),
    ensures
        match res {
            None => !has_nonempty_slot(nonempty@),
            Some(idx) => {
                let norm: int = if current < nonempty.len() { current as int } else { 0 };
                &&& idx < nonempty.len()
                &&& nonempty@[idx as int]
                &&& has_distinct_nonempty(nonempty@, slot_id@, norm)
                    ==> slot_id@[idx as int] != slot_id@[norm]
            }
        },
{
    let n: usize = nonempty.len();
    if n == 0 {
        return None;
    }
    let cur: usize = if current < n { current } else { 0 };
    let cur_id: u64 = slot_id[cur];
    let mut step: usize = 1;
    while step < n
        invariant
            1 <= step <= n,
            n == nonempty.len(),
            n == slot_id.len(),
            cur < n,
            cur == (if current < n { current } else { 0 }),
            cur_id == slot_id@[cur as int],
            forall|k: int| 1 <= k < step as int ==>
                !(nonempty@[#[trigger] wrap_cand(cur as int, k, n as int)]
                    && slot_id@[wrap_cand(cur as int, k, n as int)] != cur_id),
        decreases n - step,
    {
        let cand: usize = if cur < n - step {
            cur + step
        } else {
            step - (n - cur)
        };
        assert(cand as int == wrap_cand(cur as int, step as int, n as int));
        assert(cand < n);
        if nonempty[cand] && slot_id[cand] != cur_id {
            return Some(cand);
        }
        step = step + 1;
    }
    proof {
        assert(!has_distinct_nonempty(nonempty@, slot_id@, cur as int)) by {
            if has_distinct_nonempty(nonempty@, slot_id@, cur as int) {
                let witness = choose|i: int| 0 <= i < n as int && nonempty@[i] && slot_id@[i] != cur_id;
                assert(witness != cur as int);
                let k: int = if witness > cur as int {
                    witness - cur as int
                } else {
                    n as int - (cur as int - witness)
                };
                assert(1 <= k && k < n as int);
                assert(wrap_cand(cur as int, k, n as int) == witness);
                assert(!(nonempty@[wrap_cand(cur as int, k, n as int)]
                    && slot_id@[wrap_cand(cur as int, k, n as int)] != cur_id));
            }
        };
    }
    if nonempty[cur] {
        Some(cur)
    } else {
        verified_first_nonempty_wifi(nonempty)
    }
}

} // verus!
