use crate::direct_mqtt::rows_to_csv_bytes;
use crate::home_launcher::AppView;
use crate::state::AppState;
use crate::transport::{timestamp_suffix, trigger_browser_download};
use dioxus::prelude::*;
use karhutla_protocol::TelemetryRow;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogSource {
    Sitl,
    Esp32,
    Csv,
    Mqtt,
}

#[derive(Deserialize)]
struct CsvUploadMsg {
    name: String,
    text: String,
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// Parse CSV exported by Karhutla or standard sensor tables into `TelemetryRow` records.
pub fn parse_csv_rows(csv: &str) -> Vec<TelemetryRow> {
    let mut lines = csv
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let headers: Vec<String> = split_csv_line(header_line)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let col_idx = |names: &[&str]| -> Option<usize> {
        headers
            .iter()
            .position(|h| names.iter().any(|n| h == n))
    };

    let i_t = col_idx(&["t_s", "t", "time", "time_s", "elapsed"]);
    let i_seq = col_idx(&["seq", "sample"]);
    let i_fi = col_idx(&["fi", "fusion_index"]);
    let i_pm = col_idx(&["pm", "pm_kalman", "pm25"]);
    let i_pm_raw = col_idx(&["pm_raw", "raw_pm"]);
    let i_gas = col_idx(&["gas_ppm", "gas", "ppm"]);
    let i_duty = col_idx(&["duty", "fan", "pwm"]);
    let i_state = col_idx(&["state", "fsm", "fsm_state"]);
    let i_mode = col_idx(&["mode", "ctrl_mode"]);
    let i_scen = col_idx(&["scenario"]);
    let i_fault = col_idx(&["sensor_fault", "fault"]);

    let mut rows = Vec::new();
    for (idx, line) in lines.enumerate() {
        let cells = split_csv_line(line);
        if cells.is_empty() {
            continue;
        }
        let get_f64 = |opt_i: Option<usize>| -> Option<f64> {
            opt_i
                .and_then(|i| cells.get(i))
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };
        let get_str = |opt_i: Option<usize>| -> Option<String> {
            opt_i
                .and_then(|i| cells.get(i))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };

        let t_val = get_f64(i_t).unwrap_or((idx as f64) * 1.0);
        let fi_val = get_f64(i_fi).unwrap_or(0.0);
        let pm_val = get_f64(i_pm).unwrap_or(fi_val * 0.82);
        let pm_raw_val = get_f64(i_pm_raw).unwrap_or(pm_val);
        let gas_val = get_f64(i_gas).unwrap_or(410.0);
        let duty_val = get_f64(i_duty).unwrap_or(0.0);
        let fault = get_str(i_fault)
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
            .unwrap_or(false);

        let state_str = get_str(i_state)
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_else(|| {
                if fault {
                    "FAILSAFE".to_string()
                } else if fi_val >= 150.0 {
                    "BAHAYA".to_string()
                } else if fi_val >= 55.0 {
                    "WASPADA".to_string()
                } else {
                    "NORMAL".to_string()
                }
            });

        let mut row = TelemetryRow::idle();
        row.t = t_val;
        row.t_s = t_val;
        row.seq = i_seq
            .and_then(|i| cells.get(i))
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or((idx + 1) as u32);
        row.source = Some("csv".to_string());
        row.scenario = get_str(i_scen).unwrap_or_else(|| "csv_import".to_string());
        row.pm_raw = pm_raw_val;
        row.pm = pm_val;
        row.gas_ppm = gas_val;
        row.fi = fi_val;
        row.state = state_str;
        row.mode = get_str(i_mode).unwrap_or_else(|| "AUTO".to_string());
        row.duty = duty_val;
        row.sensor_fault = fault;
        row.forecast = Some((fi_val * 1.08).min(300.0));
        rows.push(row);
    }
    rows
}

/// Deterministic 48-sample wildfire episode covering NORMAL -> WASPADA -> BAHAYA -> FAILSAFE -> NORMAL.
pub fn sample_demo_rows() -> Vec<TelemetryRow> {
    let mut rows = Vec::with_capacity(48);
    for i in 0..48u32 {
        let t = (i as f64) * 3.0;
        let (fi, pm, pm_raw, gas, state, duty, fault) = if i < 10 {
            let f = 14.0 + (i as f64) * 3.1;
            (f, f * 0.82, f * 0.86, 415.0 + (i as f64) * 6.0, "NORMAL", 0.0, false)
        } else if i < 21 {
            let f = 56.0 + ((i - 10) as f64) * 8.4;
            (f, f * 0.79, f * 0.85, 510.0 + ((i - 10) as f64) * 18.0, "WASPADA", 55.0, false)
        } else if i < 33 {
            let peak = if i < 28 {
                156.0 + ((i - 21) as f64) * 14.5
            } else {
                243.0 - ((i - 28) as f64) * 16.0
            };
            (peak, peak * 0.78, peak * 0.84, 760.0 + ((i - 21) as f64) * 14.0, "BAHAYA", 100.0, false)
        } else if i < 39 {
            (0.0, 0.0, 0.0, 620.0, "FAILSAFE", 70.0, true)
        } else {
            let rec = (42.0 - ((i - 39) as f64) * 3.2).max(12.0);
            (rec, rec * 0.8, rec * 0.83, 440.0, "NORMAL", 15.0, false)
        };
        let mut r = TelemetryRow::idle();
        r.t = t;
        r.t_s = t;
        r.seq = i + 1;
        r.source = Some("csv_demo".to_string());
        r.scenario = "demo_karhutla_episode".to_string();
        r.fi = fi;
        r.pm = pm;
        r.pm_raw = pm_raw;
        r.gas_ppm = gas;
        r.state = state.to_string();
        r.mode = if fault { "FAILSAFE".to_string() } else { "AUTO".to_string() };
        r.duty = duty;
        r.sensor_fault = fault;
        r.forecast = if fault { None } else { Some((fi * 1.12).min(280.0)) };
        rows.push(r);
    }
    rows
}

fn state_badge_tone(state: &str) -> &'static str {
    match state {
        "WASPADA" => "warn",
        "BAHAYA" => "danger",
        "FAILSAFE" => "fault",
        "NORMAL" => "ok",
        _ => "idle",
    }
}

fn build_svg_polyline(rows: &[&TelemetryRow], max_val: f64, pick: impl Fn(&TelemetryRow) -> f64) -> String {
    if rows.is_empty() || max_val <= 0.0 {
        return String::new();
    }
    let n = rows.len();
    let w = 960.0_f64;
    let pad_x = 18.0_f64;
    let span_x = w - pad_x * 2.0;
    let top = 16.0_f64;
    let bot = 172.0_f64;
    let span_y = bot - top;

    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let x = if n <= 1 {
                pad_x + span_x * 0.5
            } else {
                pad_x + (i as f64 / (n - 1) as f64) * span_x
            };
            let v = pick(r).clamp(0.0, max_val);
            let y = bot - (v / max_val) * span_y;
            format!("{x:.1},{y:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[component]
pub fn LogAnalyzerWorkspace(mut view: Signal<AppView>) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut active_source = use_signal(|| LogSource::Sitl);
    let mut state_filter = use_signal(|| "ALL".to_string());
    let mut mqtt_query = use_signal(String::new);
    let mut imported_rows = use_signal(Vec::<TelemetryRow>::new);
    let mut imported_label = use_signal(|| "Belum ada CSV diimpor".to_string());

    // Bind browser FileReader bridge once when LogAnalyzer mounts
    use_hook(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(
                r#"
                (function() {
                    const inp = document.getElementById('log-csv-file');
                    if (!inp || inp.__karhutlaCsvBound) return;
                    inp.__karhutlaCsvBound = true;
                    inp.addEventListener('change', (ev) => {
                        const file = ev.target.files && ev.target.files[0];
                        if (!file) return;
                        const reader = new FileReader();
                        reader.onload = () => {
                            dioxus.send({
                                name: file.name || 'log.csv',
                                text: String(reader.result || '')
                            });
                        };
                        reader.readAsText(file);
                        ev.target.value = '';
                    });
                })()
                "#,
            );
            while let Ok(msg) = eval.recv::<CsvUploadMsg>().await {
                let parsed = parse_csv_rows(&msg.text);
                if parsed.is_empty() {
                    state.write().push_toast(
                        format!("File `{}` tidak memiliki baris CSV valid.", msg.name),
                        "warn",
                        None,
                        None,
                    );
                } else {
                    let count = parsed.len();
                    imported_rows.set(parsed);
                    imported_label.set(format!("{} ({count} baris)", msg.name));
                    active_source.set(LogSource::Csv);
                    state.write().push_toast(
                        format!("Berhasil mengimpor {count} baris dari `{}`.", msg.name),
                        "ok",
                        None,
                        None,
                    );
                }
            }
        });
    });

    let (sitl_rows, esp_rows, mqtt_logs, sitl_len, esp_len, mqtt_len) = {
        let s = state.read();
        (
            s.sitl_history.clone(),
            s.esp_history.clone(),
            s.mqtt_logs.clone(),
            s.sitl_history.len(),
            s.esp_history.len(),
            s.mqtt_logs.len(),
        )
    };
    let csv_rows = imported_rows.read().clone();
    let csv_len = csv_rows.len();

    // Auto-select a populated source on first visit when SITL is empty
    let cur_source = active_source();
    let selected_rows: Vec<TelemetryRow> = match cur_source {
        LogSource::Sitl => sitl_rows,
        LogSource::Esp32 => esp_rows,
        LogSource::Csv => csv_rows,
        LogSource::Mqtt => Vec::new(),
    };

    let flt = state_filter();
    let filtered_rows: Vec<&TelemetryRow> = selected_rows
        .iter()
        .filter(|r| flt == "ALL" || r.state.eq_ignore_ascii_case(&flt))
        .collect();

    let total_samples = selected_rows.len();
    let dur_span = match (selected_rows.first(), selected_rows.last()) {
        (Some(a), Some(b)) if b.t_s >= a.t_s => b.t_s - a.t_s,
        _ => 0.0,
    };
    let max_fi = selected_rows
        .iter()
        .map(|r| r.fi)
        .fold(0.0_f64, f64::max);
    let mean_fi = if total_samples > 0 {
        selected_rows.iter().map(|r| r.fi).sum::<f64>() / (total_samples as f64)
    } else {
        0.0
    };
    let max_pm = selected_rows
        .iter()
        .map(|r| r.pm)
        .fold(0.0_f64, f64::max);
    let max_gas = selected_rows
        .iter()
        .map(|r| r.gas_ppm)
        .fold(0.0_f64, f64::max);

    let mut c_norm = 0usize;
    let mut c_wasp = 0usize;
    let mut c_baha = 0usize;
    let mut c_fail = 0usize;
    for r in &selected_rows {
        match r.state.as_str() {
            "WASPADA" => c_wasp += 1,
            "BAHAYA" => c_baha += 1,
            "FAILSAFE" => c_fail += 1,
            _ => c_norm += 1,
        }
    }

    let chart_max = max_fi.max(max_pm).max(170.0) * 1.12;
    let y_for = |val: f64| -> f64 {
        let top = 16.0_f64;
        let bot = 172.0_f64;
        bot - ((val.clamp(0.0, chart_max)) / chart_max) * (bot - top)
    };
    let fi_pts = build_svg_polyline(&filtered_rows, chart_max, |r| r.fi);
    let pm_pts = build_svg_polyline(&filtered_rows, chart_max, |r| r.pm);

    let mq_q = mqtt_query().trim().to_ascii_lowercase();
    let filtered_mqtt: Vec<&String> = mqtt_logs
        .iter()
        .rev()
        .filter(|line| mq_q.is_empty() || line.to_ascii_lowercase().contains(&mq_q))
        .take(160)
        .collect();

    let rows_for_export: Vec<TelemetryRow> = filtered_rows.iter().copied().cloned().collect();

    rsx! {
        div { class: "station-shell", id: "log-analyzer-station",
            header { class: "home-header station-header",
                div {
                    h1 { class: "home-header-title crt-aberration", "CH-04 // ANALISIS LOG TELEMETRI & CSV" }
                    p { class: "home-header-sub",
                        "INSPEKSI EPISODE KARHUTLA • GRAFIK FI/PM • IMPOR & EKSPOR CSV LOKAL ({imported_label()})"
                    }
                }
                div { class: "status-cluster",
                    input {
                        id: "log-csv-file",
                        class: "sr-only",
                        r#type: "file",
                        accept: ".csv,.txt",
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-log-load-demo",
                        onclick: move |_| {
                            let demo = sample_demo_rows();
                            let n = demo.len();
                            imported_rows.set(demo);
                            imported_label.set(format!("Sampel Episode Karhutla ({n} baris)"));
                            active_source.set(LogSource::Csv);
                        },
                        "Muat Sampel Demo"
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-log-import-csv",
                        onclick: move |_| {
                            let _ = dioxus::document::eval("document.getElementById('log-csv-file')?.click()");
                        },
                        "Impor CSV Lokal"
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-log-export-csv",
                        disabled: rows_for_export.is_empty(),
                        onclick: move |_| {
                            let bytes = rows_to_csv_bytes(&rows_for_export);
                            let name = format!("karhutla_analisis_{}.csv", timestamp_suffix());
                            trigger_browser_download(&name, "text/csv;charset=utf-8", &bytes);
                        },
                        "Ekspor CSV"
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-log-back-hub",
                        onclick: move |_| view.set(AppView::Home),
                        "← Hub 4-Layar"
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
                        id: "btn-log-open-live",
                        onclick: move |_| view.set(AppView::Dashboard),
                        "Buka Telemetri Live →"
                    }
                }
            }

            div { class: "log-source-bar", role: "tablist", aria_label: "Sumber Data Log",
                button {
                    r#type: "button",
                    role: "tab",
                    aria_selected: if cur_source == LogSource::Sitl { "true" } else { "false" },
                    class: "chip-btn preset-btn",
                    aria_pressed: if cur_source == LogSource::Sitl { "true" } else { "false" },
                    onclick: move |_| active_source.set(LogSource::Sitl),
                    "SITL ({sitl_len})"
                }
                button {
                    r#type: "button",
                    role: "tab",
                    aria_selected: if cur_source == LogSource::Esp32 { "true" } else { "false" },
                    class: "chip-btn preset-btn",
                    aria_pressed: if cur_source == LogSource::Esp32 { "true" } else { "false" },
                    onclick: move |_| active_source.set(LogSource::Esp32),
                    "ESP32 ({esp_len})"
                }
                button {
                    r#type: "button",
                    role: "tab",
                    id: "tab-log-csv",
                    aria_selected: if cur_source == LogSource::Csv { "true" } else { "false" },
                    class: "chip-btn preset-btn",
                    aria_pressed: if cur_source == LogSource::Csv { "true" } else { "false" },
                    onclick: move |_| active_source.set(LogSource::Csv),
                    "CSV / Demo ({csv_len})"
                }
                button {
                    r#type: "button",
                    role: "tab",
                    aria_selected: if cur_source == LogSource::Mqtt { "true" } else { "false" },
                    class: "chip-btn preset-btn",
                    aria_pressed: if cur_source == LogSource::Mqtt { "true" } else { "false" },
                    onclick: move |_| active_source.set(LogSource::Mqtt),
                    "Aliran MQTT ({mqtt_len})"
                }
            }

            if cur_source == LogSource::Mqtt {
                section { class: "panel-card",
                    div { class: "panel-head-row",
                        h2 { class: "panel-title", "Aliran Pesan Broker MQTT :6669" }
                        input {
                            class: "conn-input log-search-input",
                            r#type: "text",
                            placeholder: "Filter topic / payload MQTT...",
                            value: "{mqtt_query()}",
                            oninput: move |e| mqtt_query.set(e.value()),
                        }
                    }
                    div { class: "mqtt-stream log-mqtt-tall",
                        if filtered_mqtt.is_empty() {
                            div { class: "log-line log-empty-note",
                                "Belum ada pesan MQTT tersimpan. Jalankan simulasi atau sambungkan ESP32 ke broker :6669."
                            }
                        } else {
                            for (i, line) in filtered_mqtt.into_iter().enumerate() {
                                div { key: "mq-{i}", class: "log-line", "{line}" }
                            }
                        }
                    }
                }
            } else {
                // 4 CRT Analytics Summary Cards
                section { class: "log-kpi-grid", aria_label: "Ringkasan Statistik Log",
                    article { class: "kpi-card",
                        div { class: "kpi-label", "TOTAL SAMPEL & DURASI" }
                        div { class: "kpi-value", "{total_samples}" }
                        div { class: "kpi-meta", "Rentang: {dur_span:.1} dtk • Tampil: {filtered_rows.len()}" }
                    }
                    article { class: "kpi-card",
                        div { class: "kpi-label", "PUNCAK FUSION INDEX (FI)" }
                        div { class: "kpi-value", "{max_fi:.1} µg/m³" }
                        div { class: "kpi-meta", "Rata-rata: {mean_fi:.1} • Ambang BAHAYA ≥ 150" }
                    }
                    article { class: "kpi-card",
                        div { class: "kpi-label", "PUNCAK PM-KALMAN & GAS" }
                        div { class: "kpi-value", "{max_pm:.1} µg/m³" }
                        div { class: "kpi-meta", "Gas Puncak MQ-135: {max_gas:.0} ppm" }
                    }
                    article { class: "kpi-card",
                        div { class: "kpi-label", "DISTRIBUSI STATE FSM" }
                        div { class: "log-state-chips",
                            span { class: "pill-badge", "data-tone": "ok", "N:{c_norm}" }
                            span { class: "pill-badge", "data-tone": "warn", "W:{c_wasp}" }
                            span { class: "pill-badge", "data-tone": "danger", "B:{c_baha}" }
                            span { class: "pill-badge", "data-tone": "fault", "F:{c_fail}" }
                        }
                        div { class: "kpi-meta", "NORMAL / WASPADA / BAHAYA / FAILSAFE" }
                    }
                }

                // Inline SVG Trend Overview + State Filter
                section { class: "panel-card",
                    div { class: "panel-head-row",
                        h2 { class: "panel-title", "Grafik Tren Episode (Fusion Index & PM-proxy)" }
                        div { class: "chart-actions-wrap", role: "group", aria_label: "Filter State FSM",
                            for opt in ["ALL", "NORMAL", "WASPADA", "BAHAYA", "FAILSAFE"] {
                                button {
                                    r#type: "button",
                                    key: "{opt}",
                                    class: "chip-btn preset-btn",
                                    aria_pressed: if flt == opt { "true" } else { "false" },
                                    onclick: move |_| state_filter.set(opt.to_string()),
                                    if opt == "ALL" { "Semua" } else { "{opt}" }
                                }
                            }
                        }
                    }

                    if filtered_rows.is_empty() {
                        div { class: "log-empty-box",
                            p { "Belum ada baris telemetri pada sumber ini. Klik " strong { "Muat Sampel Demo" } " atau " strong { "Impor CSV Lokal" } " untuk menganalisis episode karhutla." }
                        }
                    } else {
                        svg {
                            class: "log-chart-svg",
                            view_box: "0 0 960 190",
                            preserve_aspect_ratio: "none",
                            // Threshold guide lines (55 WASPADA, 150 BAHAYA)
                            line {
                                x1: "18",
                                x2: "942",
                                y1: format!("{:.1}", y_for(55.0)),
                                y2: format!("{:.1}", y_for(55.0)),
                                stroke: "var(--warn)",
                                "stroke-width": "1.2",
                                "stroke-dasharray": "5 5",
                                opacity: "0.75",
                            }
                            line {
                                x1: "18",
                                x2: "942",
                                y1: format!("{:.1}", y_for(150.0)),
                                y2: format!("{:.1}", y_for(150.0)),
                                stroke: "var(--danger)",
                                "stroke-width": "1.2",
                                "stroke-dasharray": "6 4",
                                opacity: "0.85",
                            }
                            polyline {
                                fill: "none",
                                stroke: "var(--accent)",
                                "stroke-width": "1.8",
                                points: "{pm_pts}",
                            }
                            polyline {
                                fill: "none",
                                stroke: "var(--brand-ember)",
                                "stroke-width": "2.4",
                                points: "{fi_pts}",
                            }
                        }
                    }

                    div { class: "log-table-wrap",
                        table { class: "log-table",
                            thead {
                                tr {
                                    th { "#" }
                                    th { "Waktu" }
                                    th { "State FSM" }
                                    th { "FI" }
                                    th { "PM Kalman" }
                                    th { "PM Mentah" }
                                    th { "Gas MQ-135" }
                                    th { "Duty %" }
                                    th { "Mode" }
                                }
                            }
                            tbody {
                                for r in filtered_rows.iter().rev().take(120) {
                                    tr { key: "row-{r.seq}-{r.t_s:.2}",
                                        td { "{r.seq}" }
                                        td { "{r.t_s:.1}s" }
                                        td {
                                            span { class: "pill-badge", "data-tone": state_badge_tone(&r.state), "{r.state}" }
                                        }
                                        td { "{r.fi:.1}" }
                                        td { "{r.pm:.1}" }
                                        td { "{r.pm_raw:.1}" }
                                        td { "{r.gas_ppm:.0} ppm" }
                                        td { "{r.duty:.0}%" }
                                        td { "{r.mode}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sample_demo_and_csv_roundtrip() {
        let demo = sample_demo_rows();
        assert_eq!(demo.len(), 48);
        assert!(demo.iter().any(|r| r.state == "WASPADA"));
        assert!(demo.iter().any(|r| r.state == "BAHAYA"));
        assert!(demo.iter().any(|r| r.state == "FAILSAFE"));

        let csv_bytes = rows_to_csv_bytes(&demo);
        let csv_text = String::from_utf8(csv_bytes).unwrap();
        let parsed = parse_csv_rows(&csv_text);
        assert_eq!(parsed.len(), 48);
        assert_eq!(parsed[0].seq, demo[0].seq);
        assert_eq!(parsed[25].state, demo[25].state);
        assert!((parsed[25].fi - demo[25].fi).abs() < 0.01);
    }
}
