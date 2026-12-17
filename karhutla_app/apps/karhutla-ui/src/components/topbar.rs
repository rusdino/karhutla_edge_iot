use crate::actions::set_theme;
use crate::components::icons::{IcoFlame, IcoHelp, IcoMonitor, IcoMoon, IcoServer, IcoSun};
use crate::home_launcher::AppView;
use crate::state::{AppState, ThemePref};
use dioxus::prelude::*;

#[component]
pub fn Topbar() -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut view = use_context::<Signal<AppView>>();
    let s = state.read();

    let port = s.sim.broker_port;
    let is_direct = s.is_direct_mqtt();
    let (broker_tone, broker_text) = if is_direct {
        if !s.live_connected && s.had_disconnect {
            ("danger", format!("Direct :{port} Terputus"))
        } else if s.sim.broker_connected {
            ("ok", format!("Direct :{port} Terhubung"))
        } else {
            ("warn", format!("Menghubungkan :{port}"))
        }
    } else if !s.live_connected && s.had_disconnect {
        ("danger", "Koneksi Server Terputus".to_string())
    } else if !s.sim.enable_mqtt {
        ("warn", "MQTT tidak aktif".to_string())
    } else if s.sim.broker_connected {
        ("ok", format!("Broker :{port} Terhubung"))
    } else {
        ("danger", format!("Broker :{port} Terputus"))
    };

    let src = s.active_source();
    let needs_esp =
        src == "esp32" || s.sim_target == "hils" || s.sim.target == "hils";
    let mode_suffix = s
        .esp
        .hw_mode
        .as_deref()
        .map(|m| format!(" ({m})"))
        .unwrap_or_default();
    let (node_tone, node_text) = if s.esp.online {
        (Some("ok"), format!("ESP32: ONLINE{mode_suffix}"))
    } else if let Some(age) = s.esp_stale_age_s() {
        (Some("danger"), format!("ESP32: TERPUTUS ({age} dtk)"))
    } else if needs_esp {
        (Some("warn"), "ESP32: menunggu".to_string())
    } else {
        (None, "ESP32: belum terdeteksi".to_string())
    };

    let broadcast_tag = if src == "esp32" {
        if s.sim.running && s.sim.target == "hils" {
            "HILS // ESP32"
        } else {
            "RIIL // FIELD"
        }
    } else if s.sim.running {
        "SITL // RUN"
    } else {
        "SITL // RUST"
    };

    let scrubber_pct = if let Some(r) = s.active_latest() {
        if s.sim.duration > 0.0 && (s.sim.running || src == "sitl" || s.sim.target == "hils") {
            ((r.t / s.sim.duration) * 100.0).clamp(0.0, 100.0)
        } else if s.esp.online {
            ((r.seq % 100) as f64).clamp(4.0, 100.0)
        } else {
            12.0
        }
    } else {
        8.0
    };

    let is_live_stream = s.sim.running || s.esp.online;
    let theme = s.theme;
    let (host_label, mob_conn_lbl) = if is_direct {
        ("Direct MQTT", "MQTT")
    } else if s.using_remote_url.is_some() || !s.is_embedded_host {
        ("Server LAN", "LAN")
    } else {
        ("Host Lokal", "Lokal")
    };
    drop(s);

    rsx! {
        header { class: "topbar",
            div { class: "brand-group",
                div { class: "brand-badge", aria_hidden: "true", IcoFlame {} }
                div {
                    h1 { class: "brand-title crt-aberration",
                        "KARHUTLA EDGE-IOT"
                        span { class: "brand-title-ext", " — TELEMETRI & KENDALI" }
                    }
                    p { class: "brand-sub",
                        "MONITOR SITL, HILS & NODE LAPANGAN • BROKER :{port}"
                    }
                }
            }

            div { class: "smpte-rail", aria_hidden: "true",
                div { class: "smpte-bars",
                    span { class: "sb-silver" }
                    span { class: "sb-yellow" }
                    span { class: "sb-cyan" }
                    span { class: "sb-green" }
                    span { class: "sb-magenta" }
                    span { class: "sb-red" }
                    span { class: "sb-blue" }
                }
                div { class: "smpte-meta-row",
                    span { class: "smpte-tag", "{broadcast_tag}" }
                    div {
                        class: "vu-bars topbar-vu",
                        "data-live": if is_live_stream { "true" } else { "false" },
                        aria_hidden: "true",
                        span { class: "vu-b1" }
                        span { class: "vu-b2" }
                        span { class: "vu-b3" }
                        span { class: "vu-b4" }
                    }
                    div { class: "smpte-scrub-track",
                        div {
                            class: "smpte-scrub-fill",
                            style: "inline-size: {scrubber_pct:.1}%;",
                        }
                    }
                }
            }

            div { class: "status-cluster",
                span { id: "badge-broker", class: "pill-badge", "data-tone": "{broker_tone}",
                    span { class: "status-dot", aria_hidden: "true" }
                    span { id: "txt-broker", "{broker_text}" }
                }
                span {
                    id: "badge-node",
                    class: "pill-badge",
                    "data-tone": node_tone.unwrap_or(""),
                    span { class: "status-dot", aria_hidden: "true" }
                    span { id: "txt-node", "{node_text}" }
                }
            }

            div { class: "topbar-actions",
                div { class: "theme-switch", role: "group", aria_label: "Pilih Tema Tampilan",
                    button {
                        r#type: "button",
                        class: "chip-btn theme-btn",
                        aria_pressed: if theme == ThemePref::Light { "true" } else { "false" },
                        aria_label: "Tema Proyektor Bersih (Terang)",
                        title: "Mode Proyektor Bersih untuk ruangan terang",
                        onclick: move |_| set_theme(state, ThemePref::Light),
                        IcoSun {}
                        span { class: "topbar-btn-lbl", "Proyektor" }
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn theme-btn",
                        aria_pressed: if theme == ThemePref::Dark { "true" } else { "false" },
                        aria_label: "Tema CRT Broadcast (Gelap)",
                        title: "Mode CRT Broadcast Artistik",
                        onclick: move |_| set_theme(state, ThemePref::Dark),
                        IcoMoon {}
                        span { class: "topbar-btn-lbl", "CRT" }
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn theme-btn",
                        aria_pressed: if theme == ThemePref::System { "true" } else { "false" },
                        aria_label: "Tema Ikuti Sistem Perangkat",
                        title: "Ikuti tema perangkat",
                        onclick: move |_| set_theme(state, ThemePref::System),
                        IcoMonitor {}
                        span { class: "topbar-btn-lbl", "Sistem" }
                    }
                }

                button {
                    r#type: "button",
                    class: "chip-btn",
                    id: "btn-theme-cycle",
                    aria_label: format!("Ganti tema tampilan (Saat ini: {})", theme.full_label()),
                    title: format!("Ganti tema tampilan (Saat ini: {})", theme.full_label()),
                    onclick: move |_| {
                        let next = state.read().theme.next_cycle();
                        set_theme(state, next);
                    },
                    match theme {
                        ThemePref::Light => rsx! { IcoSun {} },
                        ThemePref::Dark => rsx! { IcoMoon {} },
                        ThemePref::System => rsx! { IcoMonitor {} },
                    }
                    span { id: "lbl-theme-cycle", "{theme.short_label()}" }
                }

                button {
                    r#type: "button",
                    class: "chip-btn",
                    id: "btn-open-conn",
                    aria_label: "Pengaturan Mode Koneksi Server, LAN, & Direct MQTT",
                    title: "Pengaturan Mode Koneksi Server, LAN, & Direct MQTT",
                    onclick: move |_| state.write().open_conn_modal(),
                    IcoServer {}
                    span { class: "topbar-btn-lbl", "{host_label}" }
                    span { class: "mob-only-lbl", "{mob_conn_lbl}" }
                }

                button {
                    r#type: "button",
                    class: "chip-btn",
                    id: "btn-open-hub",
                    aria_label: "Kembali ke Hub 4-Layar Utama",
                    title: "Kembali ke Hub 4-Layar Utama (Video, Flash, Live, Analisis Log)",
                    onclick: move |_| view.set(AppView::Home),
                    span { class: "topbar-btn-lbl", "Hub 4-Layar" }
                    span { class: "mob-only-lbl", "Hub" }
                }

                button {
                    r#type: "button",
                    class: "chip-btn",
                    id: "btn-open-docs",
                    aria_label: "Buka Arsip Video Dokumentasi Karhutla",
                    title: "Buka Arsip Video Dokumentasi Karhutla",
                    onclick: move |_| state.write().docs_modal_open = true,
                    span { class: "topbar-btn-lbl", "Dokumenter" }
                    span { class: "mob-only-lbl", "Video" }
                }

                button {
                    r#type: "button",
                    class: "chip-btn",
                    id: "btn-open-help",
                    aria_label: "Buka Glosarium Metrik dan Pintasan Keyboard",
                    title: "Buka Glosarium Metrik dan Pintasan Keyboard",
                    onclick: move |_| state.write().help_open = true,
                    IcoHelp {}
                    span { class: "topbar-btn-lbl", "Glosarium" }
                    span { class: "mob-only-lbl", "Bantuan" }
                    kbd { class: "key-hint", "?" }
                }
            }
        }
    }
}
