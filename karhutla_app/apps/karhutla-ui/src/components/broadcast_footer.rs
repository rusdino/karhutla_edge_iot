use crate::state::{format_wib_clock, AppState};
use dioxus::prelude::*;

fn format_smpte_timecode(t_secs: f64) -> String {
    if !t_secs.is_finite() || t_secs < 0.0 {
        return "00:00:00:00".to_string();
    }
    let total_s = t_secs.floor() as u64;
    let frames = ((t_secs.fract()) * 24.0).floor().clamp(0.0, 23.0) as u64;
    let hrs = (total_s / 3600) % 100;
    let mins = (total_s / 60) % 60;
    let secs = total_s % 60;
    format!("{hrs:02}:{mins:02}:{secs:02}:{frames:02}")
}

#[component]
pub fn BroadcastFooter() -> Element {
    let state = use_context::<Signal<AppState>>();
    let s = state.read();
    let row = s.active_latest();
    let src = s.active_source();
    let src_tag = if src == "esp32" { "ESP32" } else { "SITL" };
    let port = s.sim.broker_port;
    let last_mqtt = s
        .mqtt_logs
        .last()
        .map(|l| l.chars().take(84).collect::<String>())
        .unwrap_or_else(|| "SIAP MENERIMA TELEMETRI KANOPI & RUANG ASAP".to_string());

    let (seq_num, state_lbl, fi_str, pm_str, ppm_str, tc_str) = if let Some(r) = row {
        let fi = if r.state == "FAILSAFE" || r.sensor_fault {
            "TIDAK VALID".to_string()
        } else {
            format!("{:.1}", r.fi)
        };
        (
            r.seq,
            r.state.clone(),
            fi,
            format!("{:.1}", r.pm),
            format!("{:.0}", r.gas_ppm),
            format_smpte_timecode(r.t),
        )
    } else {
        (
            0,
            "STANDBY".to_string(),
            "--".to_string(),
            "--".to_string(),
            "--".to_string(),
            "00:00:00:00".to_string(),
        )
    };

    let rtc_str = s
        .esp_log
        .epoch_s
        .filter(|&e| e > 1_000_000)
        .map(|e| format_wib_clock(Some(e)))
        .unwrap_or_else(|| format!("MQTT :{port}"));

    let ticker_text = format!(
        "FSM {state_lbl} // FI {fi_str} µg/m³ // PM {pm_str} µg/m³ // GAS {ppm_str} ppm // {last_mqtt}"
    );
    drop(s);

    rsx! {
        footer { class: "broadcast-footer", aria_label: "Status Siaran & Timecode Telemetri",
            div { class: "bf-left",
                span { class: "bf-seq", id: "bf-seq-counter", "{seq_num:04}" }
                span { class: "bf-badge", "{src_tag} // TELEMETRI" }
            }
            div { class: "bf-ticker-viewport", title: "{ticker_text}",
                span { class: "bf-ticker-line", "{ticker_text}" }
            }
            div { class: "bf-right",
                span { class: "bf-rtc-note", "{rtc_str}" }
                span { class: "bf-timecode", id: "bf-timecode", "{tc_str}" }
            }
        }
    }
}
