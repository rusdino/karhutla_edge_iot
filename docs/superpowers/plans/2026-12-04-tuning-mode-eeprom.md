# Tuning Mode (RAM) & Fixed (Flash) Implementation Plan

**Goal:** Two-mode tuning of Kalman Q/R, lead time and gas weight: volatile TUNING (RAM) and persistent FIXED (Flash CRC-32 @ `0x3F0000`).

**Architecture:** core params → ESP32 Flash + MQTT cfg → server `/api/tuning` → UI drawer.

**Tech Stack:** Rust `no_std` (`karhutla-core`), esp-hal/embassy/esp-storage, Rust server/protocol, `karhutla-ui`.

**Spec:** [2026-12-04-tuning-mode-eeprom-design.md](../specs/2026-12-04-tuning-mode-eeprom-design.md)

## Global Constraints
- `karhutla-core` stays `#![no_std]`, no `std`/`serde`.
- `set_params()` never resets `kf.x0/x1`, `v0`, `r0`; the 12 original core tests unchanged and passing.
- Don't touch `.github/workflows/build-apps.yml`; no flashing, no commits by executors.

## Review Focus
Flash erase/write correctness at `0x3F0000`, CFG/LOG select fairness in storage & MQTT loops, retained `cfg/state` accuracy, offline reject policy.

## Task 1: `karhutla-core` TuningParams + live `set_params`
- `src/tuning.rs` (consts, `TuningMode`, `TuningParams`, clamp/encode/decode + tests); `lib.rs` exports and `FirmwareCore::{params,set_params}`.
- Verify: `cargo test --target x86_64-unknown-linux-gnu` (15 tests).

## Task 2: ESP32 firmware Flash + MQTT cfg
- `partitions.csv` `params,data,undefined,0x3F0000,0x1000`; `storage.rs` load/save/erase; `main.rs` `CfgReq/CfgState`, signals, control/storage tasks; `mqtt.rs` `karhutla/cfg/{set,state}`.
- Verify: `cargo check --release --no-default-features --features riil` and `hils`.

## Task 3: `karhutla-protocol` / `karhutla-server` `/api/tuning`
- Unified `TuningState`, Notify-based 5 s Flash confirmation, offline reject, SITL RAM tuning.

## Task 4: `karhutla-ui` drawer
- Collapsible tuning drawer, presets (Factory / Optimal Riil), direct MQTT path.
