# Wi-Fi Power-Save Guard — Design

## Intent & Why
Linux Wi-Fi power management on campus Wi-Fi causes 4–17 s stalls, so the ESP32 (MQTT client to the laptop broker) disconnects every 14–18 s. Detect it, tell the user, and offer a one-click fix.

## Goals
- Detect `power save: on` on Linux via `iw`.
- One-click disable via `pkexec`; manual `sudo iw dev <iface> set power_save off` fallback (copyable).
- Firmware `SOCK_TIMEOUT = 25s` to tolerate residual stalls.

## Non-goals
- Persistent system configuration (NetworkManager conf), non-Linux support.

## Anti-goals
- No silent privilege escalation, no blocking UI, no panics when `iw` is missing.

## Constraints
- All runtime code `#[cfg(target_os = "linux")]`; parsers are pure and cross-platform.
- Interface names validated (`is_valid_iface_name`) before being passed to `pkexec`.

## Approaches
- **A (chosen)**: `iw` detection + 1-click `pkexec` + `sudo` copy fallback + `SOCK_TIMEOUT = 25s`. Actionable, user-consented, testable parsers.
- **B**: passive `sudo` banner only (no action button), or `build.rs` tweaks. Rejected: B-banner is less helpful; `build.rs` runs at build time, not on the user's runtime network, and cannot need root.

## Implementation Decisions
- `karhutla-server::wifi_ps` shared helper; server CLI prints warning; desktop UI shows non-blocking `WifiPowerSaveBanner` (dashboard, launcher, headless console), detection via `spawn_blocking`.
- Firmware `mqtt.rs` `SOCK_TIMEOUT` 15s → 25s.

## Verification
- `cargo test -p karhutla-server -p karhutla-core`
- `cargo check -p karhutla-ui` with `desktop` and `web` features, no new warnings
- Firmware `cargo check --release` for `riil` and `hils`.
