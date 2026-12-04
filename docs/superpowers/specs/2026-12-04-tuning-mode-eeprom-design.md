# Tuning Mode (RAM) & Fixed Mode (Flash "EEPROM") — Design

## Intent & Why
`mqtt_2026-12-04.log` showed `LEAD_S=15` overshoots (FI spikes ahead of real PM) and a weak gas contribution (`W_GAS=0.30`). Field tuning with paper smoke puffs needs fast iteration without reflashing, hence two modes:

- **TUNING** — parameters live in RAM (volatile); lost on reboot.
- **FIXED** — parameters persisted in Flash (`params` partition @ `0x3F0000`, 32-byte record, CRC-32/IEEE); loaded at boot.

## Parameters
| Param | Meaning | Bounds | Factory Default | Preset Optimal Riil |
|---|---|---|---|---|
| `kf_q` | Kalman process noise | 0.01–2.00 | 0.25 | 0.15 |
| `kf_r` | Kalman measurement noise | 4.0–200.0 | 36.0 | 49.0 |
| `lead_s` | Rate lead seconds | 0.0–20.0 | 15.0 | 7.0 |
| `w_gas` | Gas weight in FI | 0.0–1.50 | 0.30 | 0.75 |

Non-finite values fall back to the factory default per field, then clamp. `set_params()` never resets `kf.x0/x1`, `v0`, or MQ-135 `r0`.

## Flash record (32 B)
`"KCFG"`, ver=1, 3 pad, 4×f32 LE (q, r, lead, w_gas), 4 pad, CRC-32 over bytes 0..28. Erased/corrupt → factory default.

## Architecture (4 layers)
1. **`karhutla-core`** (`no_std`): `TuningParams`, `TuningMode`, encode/decode, `FirmwareCore::set_params`.
2. **ESP32 firmware**: Flash persistence at `0x3F0000` (data partition subtype `undefined`); MQTT `karhutla/cfg/set` (`TUNE:q,r,l,w`, `COMMIT:q,r,l,w`, `UNLOCK`, `REVERT`, `RESET`) and retained `karhutla/cfg/state`.
3. **`karhutla-protocol` / `karhutla-server`**: `/api/tuning` (GET/POST), unified `TuningState`.
4. **`karhutla-ui`**: collapsible tuning drawer + direct-MQTT path.

## Non-goals
- No per-parameter persistence, no OTA of params, no auth beyond existing MQTT.
- Thresholds (`T_W_IN` etc.) and sensor calibration are not tunable.

## Anti-goals
- Never reset filter/calibration state on param change.
- Never write Flash from TUNING; only explicit COMMIT.
- No `std`/`serde` in `karhutla-core`.

## Approaches
1. **(Rejected)** NVS key/value storage — larger dependency, partition shared with Wi-Fi.
2. **(Chosen)** Dedicated 4 KiB raw partition with CRC record via `esp-storage`.

## Builder-review decisions
1. **Real Flash confirmation**: COMMIT is confirmed only by the ESP32 publishing `cfg/state` with `mode=FIXED, saved=true` (server waits via Notify, 5 s timeout → error).
2. **Offline policy**: Flash commit/reset rejected when ESP32 offline; SITL RAM tuning still allowed.
3. **Unified `TuningState`**: targets ESP32 + Sim when ESP32 online, else SITL RAM only.
