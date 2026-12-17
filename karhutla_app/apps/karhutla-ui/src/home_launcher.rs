use crate::actions::set_theme;
use crate::components::icons::{IcoFlame, IcoHelp, IcoMoon, IcoSun};
use crate::components::intro_reel::SINGLETON_AUDIO_MGR_JS;
use crate::media::{
    AUDIO_DARK_SCORE, MEDIA_BAHAYA, MEDIA_NORMAL, MEDIA_STANDBY, MEDIA_WASPADA, VIDEO_FIRE,
    VIDEO_NASA_SMOKE, VIDEO_SAT_FIRE, VIDEO_SMOKE,
};
use crate::state::{AppState, ThemePref};
use crate::transport::sleep_ms;
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppView {
    Intro,
    Home,
    Dashboard,
    ServerOnly,
    Flasher,
    LogAnalyzer,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlashTarget {
    RustRiil,
    RustHils,
    CppPlatformIo,
    MicroPython,
}

impl FlashTarget {
    fn label(self) -> &'static str {
        match self {
            Self::RustRiil => "Rust Embassy (Mode RIIL)",
            Self::RustHils => "Rust Embassy (Mode HILS)",
            Self::CppPlatformIo => "C++ / PlatformIO (ESP-IDF)",
            Self::MicroPython => "Python / MicroPython (.bin via esptool)",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::RustRiil => "rust_riil",
            Self::RustHils => "rust_hils",
            Self::CppPlatformIo => "cpp_pio",
            Self::MicroPython => "python_esptool",
        }
    }

    fn from_key(k: &str) -> Self {
        match k {
            "rust_hils" => Self::RustHils,
            "cpp_pio" => Self::CppPlatformIo,
            "python_esptool" => Self::MicroPython,
            _ => Self::RustRiil,
        }
    }
}

fn build_cli_command(target: FlashTarget, port: &str, bin: &str) -> String {
    let port = port.trim();
    let bin = bin.trim();
    match target {
        FlashTarget::RustRiil | FlashTarget::RustHils => {
            if !bin.is_empty() {
                if port.is_empty() {
                    format!("espflash write-bin 0x0 {bin}")
                } else {
                    format!("espflash write-bin 0x0 {bin} --port {port}")
                }
            } else {
                let feat = if target == FlashTarget::RustRiil { "riil" } else { "hils" };
                let port_flag = if port.is_empty() {
                    String::new()
                } else {
                    format!(" --port {port}")
                };
                format!(
                    "cd firmware/karhutla_esp32_rs/firmware && cargo espflash flash --release --no-default-features --features {feat}{port_flag}"
                )
            }
        }
        FlashTarget::CppPlatformIo => {
            if port.is_empty() {
                "pio run -d firmware/karhutla_esp32 -t upload".to_string()
            } else {
                format!("pio run -d firmware/karhutla_esp32 -t upload --upload-port {port}")
            }
        }
        FlashTarget::MicroPython => {
            let b = if bin.is_empty() { "firmware.bin" } else { bin };
            if port.is_empty() {
                format!("esptool --chip esp32 --baud 460800 write_flash -z 0x1000 {b}")
            } else {
                format!("esptool --chip esp32 --port {port} --baud 460800 write_flash -z 0x1000 {b}")
            }
        }
    }
}

#[cfg(feature = "desktop")]
fn run_flash_command(target: FlashTarget, port: &str, bin_path: &str) -> Result<String, String> {
    use std::path::Path;
    use std::process::Command;

    let port = port.trim();
    let bin = bin_path.trim();
    let mut work_dir: Option<&str> = None;

    let (prog, args): (&str, Vec<String>) = match target {
        FlashTarget::RustRiil | FlashTarget::RustHils => {
            if !bin.is_empty() {
                let mut a = vec!["write-bin".to_string(), "0x0".to_string(), bin.to_string()];
                if !port.is_empty() {
                    a.push("--port".to_string());
                    a.push(port.to_string());
                }
                ("espflash", a)
            } else {
                let feat = if target == FlashTarget::RustRiil { "riil" } else { "hils" };
                let fw_dir = [
                    "firmware/karhutla_esp32_rs/firmware",
                    "../firmware/karhutla_esp32_rs/firmware",
                    "../../firmware/karhutla_esp32_rs/firmware",
                ]
                .into_iter()
                .find(|p| Path::new(p).join("Cargo.toml").exists())
                .ok_or_else(|| "Folder `firmware/karhutla_esp32_rs/firmware` tidak ditemukan.".to_string())?;
                work_dir = Some(fw_dir);

                let mut a = vec![
                    "espflash".to_string(),
                    "flash".to_string(),
                    "--release".to_string(),
                    "--no-default-features".to_string(),
                    "--features".to_string(),
                    feat.to_string(),
                ];
                if !port.is_empty() {
                    a.push("--port".to_string());
                    a.push(port.to_string());
                }
                ("cargo", a)
            }
        }
        FlashTarget::CppPlatformIo => {
            let mut a = vec![
                "run".to_string(),
                "-d".to_string(),
                "firmware/karhutla_esp32".to_string(),
                "-t".to_string(),
                "upload".to_string(),
            ];
            if !port.is_empty() {
                a.push("--upload-port".to_string());
                a.push(port.to_string());
            }
            ("pio", a)
        }
        FlashTarget::MicroPython => {
            if bin.is_empty() {
                return Err(
                    "Isi path file firmware .bin MicroPython terlebih dahulu (mis. firmware.bin)."
                        .to_string(),
                );
            }
            let mut a = vec!["--chip".to_string(), "esp32".to_string()];
            if !port.is_empty() {
                a.push("--port".to_string());
                a.push(port.to_string());
            }
            a.extend([
                "--baud".to_string(),
                "460800".to_string(),
                "write_flash".to_string(),
                "-z".to_string(),
                "0x1000".to_string(),
                bin.to_string(),
            ]);
            ("esptool", a)
        }
    };

    let mut cmd = Command::new(prog);
    cmd.args(&args);
    if let Some(dir) = work_dir {
        cmd.current_dir(dir);
    }

    let output = cmd.output().map_err(|e| {
        format!(
            "Gagal menjalankan `{prog}`: {e}. Pastikan `{prog}` tersedia di PATH atau gunakan binary .bin siap pakai."
        )
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let dir_prefix = work_dir.map(|d| format!("(cd {d}) ")).unwrap_or_default();
    let combined = format!(
        "{}$ {} {}\n{}\n{}",
        dir_prefix,
        prog,
        args.join(" "),
        stdout.trim(),
        stderr.trim()
    );
    if output.status.success() {
        Ok(combined)
    } else {
        Err(combined)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiGuardState {
    pub iface: Option<String>,
    pub power_save_on: bool,
    pub busy: bool,
    pub dismissed: bool,
    pub feedback: Option<String>,
}

pub fn refresh_wifi_guard(mut wifi_guard: Signal<WifiGuardState>) {
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    {
        wifi_guard.write().busy = true;
        spawn(async move {
            let res = tokio::task::spawn_blocking(karhutla_server::wifi_ps::detect_wifi_power_save)
                .await
                .ok()
                .flatten();
            let mut w = wifi_guard.write();
            if let Some(st) = res {
                w.iface = Some(st.iface);
                w.power_save_on = st.power_save_on;
            } else {
                w.iface = None;
                w.power_save_on = false;
            }
            w.busy = false;
            if !w.power_save_on {
                w.feedback = None;
            }
        });
    }
    #[cfg(not(all(feature = "desktop", target_os = "linux")))]
    {
        let _ = &mut wifi_guard;
    }
}

#[component]
pub fn WifiPowerSaveBanner(require_local_host: bool) -> Element {
    #[cfg(not(all(feature = "desktop", target_os = "linux")))]
    {
        let _ = require_local_host;
        rsx! {}
    }
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    {
        let mut wifi_guard = use_context::<Signal<WifiGuardState>>();
        let state = use_context::<Signal<AppState>>();
        if require_local_host {
            let s = state.read();
            let is_local_host =
                s.is_embedded_host && s.using_remote_url.is_none() && !s.is_direct_mqtt();
            if !is_local_host {
                return rsx! {};
            }
        }
        let wg = wifi_guard.read().clone();
        if wg.dismissed || !wg.power_save_on {
            return rsx! {};
        }
        let iface = wg.iface.clone().unwrap_or_default();
        let cmd = karhutla_server::wifi_ps::manual_disable_cmd(&iface);
        let cmd_copy = cmd.clone();
        let iface_run = iface.clone();
        let busy = wg.busy;
        rsx! {
            aside { class: "wifi-ps-banner", role: "alert",
                div { class: "wifi-ps-head",
                    strong { "Wi-Fi Power Management Aktif ({iface})" }
                    div { "Mode hemat daya Wi-Fi laptop dapat memutus koneksi ESP32 setiap 15–30 detik saat jadi broker LAN." }
                }
                div { class: "wifi-ps-actions",
                    code { class: "wifi-ps-cmd", "{cmd}" }
                    button {
                        class: "chip-btn",
                        onclick: move |_| {
                            let js = serde_json::to_string(&cmd_copy).unwrap_or_default();
                            let _ = dioxus::document::eval(&format!("navigator.clipboard.writeText({js})"));
                            wifi_guard.write().feedback = Some("Perintah disalin ke clipboard.".into());
                        },
                        "Salin"
                    }
                    button {
                        class: "cmd-btn btn-primary",
                        disabled: busy,
                        onclick: move |_| {
                            let iface = iface_run.clone();
                            wifi_guard.write().busy = true;
                            spawn(async move {
                                let res = tokio::task::spawn_blocking(move || {
                                    karhutla_server::wifi_ps::disable_wifi_power_save_pkexec(&iface)
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()));
                                let mut w = wifi_guard.write();
                                w.busy = false;
                                match res {
                                    Ok(st) => {
                                        w.power_save_on = st.power_save_on;
                                        w.feedback = Some(if st.power_save_on {
                                            "Power save masih ON.".into()
                                        } else {
                                            "Power save dimatikan.".into()
                                        });
                                    }
                                    Err(e) => w.feedback = Some(e),
                                }
                            });
                        },
                        "Matikan Power Save"
                    }
                    button {
                        class: "chip-btn",
                        disabled: busy,
                        onclick: move |_| refresh_wifi_guard(wifi_guard),
                        "Cek Ulang"
                    }
                    button {
                        class: "chip-btn",
                        onclick: move |_| wifi_guard.write().dismissed = true,
                        "Tutup"
                    }
                }
                if let Some(fb) = wg.feedback.clone() {
                    div { class: "wifi-ps-feedback", "{fb}" }
                }
            }
        }
    }
}

#[component]
pub fn HomeLauncher(mut view: Signal<AppView>) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut hub_ticks = use_signal(|| 0u32);
    let mut hub_audio_on = use_signal(|| false);

    use_drop(move || {
        let _ = dioxus::document::eval("window.__karhutlaAudioMgr?.stopAll()");
    });

    // Subtle 2Hz SMPTE timecode ticker + Ambient Hub Canvas & 1-4 Quick Keyboard Switch
    use_hook(move || {
        spawn(async move {
            loop {
                sleep_ms(500).await;
                let t = hub_ticks.peek().saturating_add(1);
                hub_ticks.set(t);
            }
        });

        spawn(async move {
            let script = format!(
                "{}\n{}",
                SINGLETON_AUDIO_MGR_JS,
                r#"
                (function() {
                    const mgr = window.__karhutlaEnsureAudioMgr();
                    const canvas = document.getElementById('hub-fx-canvas');
                    const shell = document.querySelector('.hub-shell');
                    if (!canvas || !shell || canvas.__karhutlaHubStarted) return;
                    canvas.__karhutlaHubStarted = true;

                    // Ensure Intro audio stops strictly and mute all Hub background videos before playing
                    mgr.stopAll();
                    mgr.muteBgVideos(shell, true);
                    setTimeout(() => mgr.muteBgVideos(shell, true), 250);
                    dioxus.send('HubAudio:0');

                    const hubAudioBtn = document.getElementById('btn-hub-audio');
                    if (hubAudioBtn && !hubAudioBtn.__karhutlaBound) {
                        hubAudioBtn.__karhutlaBound = true;
                        hubAudioBtn.addEventListener('click', (e) => {
                            e.stopPropagation();
                            const scoreUrl = shell.getAttribute('data-aud-score') || '';
                            mgr.toggleHub(scoreUrl).then((st) => {
                                dioxus.send(st.active ? 'HubAudio:1' : 'HubAudio:0');
                            });
                        });
                    }

                    const ctx = canvas.getContext('2d');
                    const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
                    let w = 1280, h = 768, dpr = Math.min(window.devicePixelRatio || 1, 2);

                    function resize() {
                        w = shell.clientWidth || window.innerWidth || 1280;
                        h = shell.clientHeight || window.innerHeight || 768;
                        dpr = Math.min(window.devicePixelRatio || 1, 2);
                        canvas.width = Math.round(w * dpr);
                        canvas.height = Math.round(h * dpr);
                        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
                    }
                    resize();
                    window.addEventListener('resize', resize, { passive: true });

                    const embers = Array.from({ length: 42 }, (_, i) => ({
                        x: ((i * 89) % 100) / 100,
                        y: ((i * 47) % 100) / 100,
                        vy: 0.12 + (i % 5) * 0.04,
                        r: 1.2 + (i % 3) * 0.75,
                        phase: i * 0.65,
                        kind: i % 3
                    }));

                    let ptrX = -999, ptrY = -999;
                    shell.addEventListener('pointermove', (e) => {
                        const rect = shell.getBoundingClientRect();
                        ptrX = e.clientX - rect.left;
                        ptrY = e.clientY - rect.top;
                        const quad = shell.querySelector('.hub-quad-grid');
                        if (quad && rect.width > 0 && rect.height > 0 && !reduced) {
                            const nx = ((ptrX / rect.width) - 0.5) * 2;
                            const ny = ((ptrY / rect.height) - 0.5) * 2;
                            quad.style.setProperty('--hub-mx', nx.toFixed(3));
                            quad.style.setProperty('--hub-my', ny.toFixed(3));
                        }
                    }, { passive: true });

                    // Mutable active key callback prevents stale closures across Hub remounts
                    window.__karhutlaHubKeyFn = (e) => {
                        if (!document.querySelector('.hub-shell')) return;
                        if (document.querySelector('.modal-backdrop')) return;
                        const tag = (e.target && e.target.tagName) || '';
                        if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
                        if (e.ctrlKey || e.metaKey || e.altKey) return;
                        if (e.key === '1' || e.key === '2' || e.key === '3' || e.key === '4') {
                            e.preventDefault();
                            dioxus.send(e.key);
                        }
                    };
                    if (!window.__karhutlaHubKeyBound) {
                        window.__karhutlaHubKeyBound = true;
                        document.addEventListener('keydown', (e) => {
                            window.__karhutlaHubKeyFn && window.__karhutlaHubKeyFn(e);
                        });
                    }

                    let prev = performance.now();
                    let scanY = 0;

                    function frame(now) {
                        if (!document.body.contains(canvas)) {
                            window.removeEventListener('resize', resize);
                            mgr.stopAll();
                            return;
                        }
                        const dt = Math.min(0.05, Math.max(0.008, (now - prev) / 1000));
                        prev = now;
                        const nowSec = now / 1000;

                        ctx.clearRect(0, 0, w, h);
                        const isLight = document.documentElement.getAttribute('data-theme') === 'light';
                        if (!isLight) {
                            const hy = h * 0.64;
                            ctx.save();
                            ctx.strokeStyle = 'rgba(56, 242, 255, 0.14)';
                            ctx.lineWidth = 1;
                            for (let r = 0; r <= 7; r++) {
                                const t = r / 7;
                                const y = hy + (t * t) * (h - hy);
                                ctx.beginPath();
                                ctx.moveTo(0, y);
                                ctx.lineTo(w, y);
                                ctx.stroke();
                            }
                            for (let c = -6; c <= 6; c++) {
                                ctx.beginPath();
                                ctx.moveTo(w * 0.5 + c * (w * 0.035), hy);
                                ctx.lineTo(w * 0.5 + c * (w * 0.16), h);
                                ctx.stroke();
                            }

                            const beamX = ((nowSec * 110) % (w + 460)) - 230;
                            const beamGrad = ctx.createLinearGradient(beamX, 0, beamX + 200, h);
                            beamGrad.addColorStop(0, 'rgba(255, 77, 46, 0)');
                            beamGrad.addColorStop(0.5, 'rgba(56, 242, 255, 0.055)');
                            beamGrad.addColorStop(1, 'rgba(245, 217, 10, 0)');
                            ctx.fillStyle = beamGrad;
                            ctx.beginPath();
                            ctx.moveTo(beamX, 0);
                            ctx.lineTo(beamX + 180, 0);
                            ctx.lineTo(beamX - 40, h);
                            ctx.lineTo(beamX - 220, h);
                            ctx.closePath();
                            ctx.fill();

                            scanY = (scanY + dt * 56) % h;
                            ctx.fillStyle = 'rgba(56, 242, 255, 0.055)';
                            ctx.fillRect(0, scanY, w, 16);

                            for (let i = 0; i < embers.length; i++) {
                                const e = embers[i];
                                e.y -= e.vy * dt;
                                if (e.y < -0.04) e.y = 1.04;
                                const ex = (e.x * w) + Math.sin(nowSec * 1.7 + e.phase) * 14;
                                const ey = e.y * h;
                                ctx.fillStyle = e.kind === 0
                                    ? 'rgba(245, 217, 10, 0.72)'
                                    : (e.kind === 1 ? 'rgba(255, 92, 53, 0.68)' : 'rgba(56, 242, 255, 0.65)');
                                ctx.fillRect(ex, ey, e.r * 1.45, e.r * 1.45);
                            }

                            if (ptrX >= 0 && ptrY >= 0) {
                                const grad = ctx.createRadialGradient(ptrX, ptrY, 0, ptrX, ptrY, 210);
                                grad.addColorStop(0, 'rgba(56, 242, 255, 0.14)');
                                grad.addColorStop(0.45, 'rgba(245, 217, 10, 0.06)');
                                grad.addColorStop(1, 'rgba(56, 242, 255, 0)');
                                ctx.fillStyle = grad;
                                ctx.fillRect(ptrX - 210, ptrY - 210, 420, 420);

                                ctx.beginPath();
                                ctx.arc(ptrX, ptrY, 18 + Math.sin(nowSec * 4) * 3, 0, Math.PI * 2);
                                ctx.strokeStyle = 'rgba(56, 242, 255, 0.45)';
                                ctx.lineWidth = 1.5;
                                ctx.stroke();
                            }
                            ctx.restore();
                        }

                        if (!reduced) {
                            requestAnimationFrame(frame);
                        }
                    }

                    requestAnimationFrame(frame);
                })()
                "#
            );
            let mut eval = dioxus::document::eval(&script);

            while let Ok(key) = eval.recv::<String>().await {
                if *view.peek() != AppView::Home {
                    continue;
                }
                if let Some(flag) = key.strip_prefix("HubAudio:") {
                    hub_audio_on.set(flag == "1");
                    continue;
                }
                {
                    let s = state.read();
                    if s.docs_modal_open || s.conn_modal_open || s.help_open || s.confirm_modal.is_some() {
                        continue;
                    }
                }
                match key.as_str() {
                    "1" => view.set(AppView::Dashboard),
                    "2" => state.write().docs_modal_open = true,
                    "3" => view.set(AppView::Flasher),
                    "4" => view.set(AppView::LogAnalyzer),
                    _ => {}
                }
            }
        });
    });

    let (is_embedded, lan_url, broker_ok, esp_online, total_samples, mqtt_count, theme, fi_now, fsm_now) = {
        let s = state.read();
        let samples = s.sitl_history.len() + s.esp_history.len();
        let (fi, st) = s
            .active_latest()
            .map(|r| (format!("{:.0}", r.fi), r.state.clone()))
            .unwrap_or_else(|| ("--".to_string(), "STANDBY".to_string()));
        (
            s.is_embedded_host,
            s.embedded_lan_url.clone(),
            s.sim.broker_connected,
            s.esp.online || s.sim.esp_online,
            samples,
            s.mqtt_logs.len(),
            s.theme,
            fi,
            st,
        )
    };

    let tk = hub_ticks();
    let total_s = (tk / 2) + 120;
    let mm = (total_s / 60) % 60;
    let ss = total_s % 60;
    let ff = (tk % 2) * 12;
    let hub_tc = format!("00:{mm:02}:{ss:02}:{ff:02}");

    rsx! {
        div { class: "hub-shell", "data-aud-score": "{AUDIO_DARK_SCORE}",
            canvas { id: "hub-fx-canvas", class: "hub-fx-canvas", "aria-hidden": "true" }

            header { class: "hub-topbar",
                div { class: "brand-group",
                    div { class: "brand-badge", aria_hidden: "true", IcoFlame {} }
                    div {
                        h1 { class: "hub-title crt-aberration", "KARHUTLA EDGE-IOT // 4-SCREEN COMMAND HUB" }
                        p { class: "brand-sub",
                            if !lan_url.is_empty() {
                                "EMBEDDED HOST AKTIF • LAN {lan_url} • BROKER :6669"
                            } else {
                                "PUSAT KENDALI MULTI-LAYAR • BROKER :6669 • PILIH STASIUN OPERASI"
                            }
                        }
                    }
                }

                div { class: "status-cluster",
                    span {
                        class: "pill-badge",
                        "data-tone": if broker_ok { "ok" } else { "warn" },
                        span { class: "status-dot", aria_hidden: "true" }
                        if broker_ok { "Broker :6669 Online" } else { "Broker Standby" }
                    }
                    span {
                        class: "pill-badge",
                        "data-tone": if esp_online { "ok" } else { "idle" },
                        span { class: "status-dot", aria_hidden: "true" }
                        if esp_online { "ESP32 Online" } else { "ESP32 Standby" }
                    }
                    span { class: "pill-badge", "{total_samples} Sampel • {fsm_now}" }
                }

                div { class: "topbar-actions",
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-hub-audio",
                        if hub_audio_on() { "🔊 Ambience ON" } else { "🔇 Suara" }
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-hub-theme",
                        onclick: move |_| {
                            let next = if theme == ThemePref::Light { ThemePref::Dark } else { ThemePref::Light };
                            set_theme(state, next);
                        },
                        if theme == ThemePref::Light { IcoMoon {} } else { IcoSun {} }
                        if theme == ThemePref::Light { "CRT Gelap" } else { "Proyektor Terang" }
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-hub-replay-intro",
                        onclick: move |_| view.set(AppView::Intro),
                        "Putar Intro Cinema"
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-hub-help",
                        onclick: move |_| state.write().help_open = true,
                        IcoHelp {}
                        "Glosarium"
                    }
                }
            }

            WifiPowerSaveBanner { require_local_host: false }

            main { class: "hub-quad-stage", aria_label: "4 Layar Kendali Utama Karhutla",
                div { class: "hub-quad-grid",
                    // SCREEN 1: LIVESTREAM TELEMETRY & SERVER
                    article {
                        id: "hub-screen-live",
                        class: "hub-screen",
                        "data-screen": "1",
                        "data-accent": "ember",
                        role: "button",
                        tabindex: "0",
                        onclick: move |_| view.set(AppView::Dashboard),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                view.set(AppView::Dashboard);
                            }
                        },
                        img { class: "hub-screen-poster", src: MEDIA_BAHAYA, alt: "Pratinjau Livestream Karhutla" }
                        video {
                            class: "hub-screen-vid",
                            src: VIDEO_FIRE,
                            poster: MEDIA_BAHAYA,
                            r#loop: true,
                            muted: true,
                            playsinline: true,
                        }
                        div { class: "hub-screen-scrim" }
                        div { class: "hub-sweep-beam", aria_hidden: "true" }
                        span { class: "hub-corner tl", aria_hidden: "true" }
                        span { class: "hub-corner tr", aria_hidden: "true" }
                        span { class: "hub-corner bl", aria_hidden: "true" }
                        span { class: "hub-corner br", aria_hidden: "true" }
                        div { class: "hub-screen-inner",
                            div { class: "hub-screen-osd",
                                span { class: "hub-ch-tag",
                                    kbd { class: "hub-key-badge", "[1]" }
                                    "CH-01 // LIVE & SERVER"
                                }
                                span { class: "hub-live-pill",
                                    span { class: "status-dot", aria_hidden: "true" }
                                    "FI {fi_now} • {fsm_now}"
                                }
                            }
                            div { class: "hub-screen-mid",
                                div { class: "hub-screen-copy",
                                    h2 { class: "hub-screen-title crt-aberration", "LIVESTREAM & SERVER" }
                                    p { class: "hub-screen-desc",
                                        "Pantau grafik Kalman 20Hz real-time, jalankan simulasi SITL/HILS, kendalikan kipas PWM, & atur broker LAN."
                                    }
                                }
                                svg { class: "hub-mini-scope", view_box: "0 0 120 42", "aria-hidden": "true",
                                    polyline {
                                        fill: "none",
                                        stroke: "currentColor",
                                        "stroke-width": "2.2",
                                        points: "2,34 18,31 30,27 42,35 54,18 66,7 78,15 92,5 106,21 118,12",
                                    }
                                }
                            }
                            div { class: "hub-screen-actions",
                                button {
                                    r#type: "button",
                                    class: "cmd-btn btn-primary",
                                    id: "btn-screen-live-go",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        view.set(AppView::Dashboard);
                                    },
                                    "Buka Telemetri →"
                                }
                                button {
                                    r#type: "button",
                                    class: "chip-btn",
                                    id: "btn-screen-conn",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        state.write().open_conn_modal();
                                    },
                                    "Koneksi Server / LAN"
                                }
                                if cfg!(feature = "desktop") && is_embedded {
                                    button {
                                        r#type: "button",
                                        class: "chip-btn",
                                        onclick: move |e| {
                                            e.stop_propagation();
                                            view.set(AppView::ServerOnly);
                                        },
                                        "Server Headless"
                                    }
                                }
                            }
                        }
                    }

                    // SCREEN 2: ARCHIVAL VIDEOS & DOCUMENTARY THEATER
                    article {
                        id: "hub-screen-videos",
                        class: "hub-screen",
                        "data-screen": "2",
                        "data-accent": "yellow",
                        role: "button",
                        tabindex: "0",
                        onclick: move |_| state.write().docs_modal_open = true,
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                state.write().docs_modal_open = true;
                            }
                        },
                        img { class: "hub-screen-poster", src: MEDIA_STANDBY, alt: "Pratinjau Arsip Dokumentasi" }
                        video {
                            class: "hub-screen-vid",
                            src: VIDEO_NASA_SMOKE,
                            poster: MEDIA_STANDBY,
                            r#loop: true,
                            muted: true,
                            playsinline: true,
                        }
                        div { class: "hub-screen-scrim" }
                        div { class: "hub-sweep-beam", aria_hidden: "true" }
                        div { class: "hub-film-edge", aria_hidden: "true" }
                        span { class: "hub-corner tl", aria_hidden: "true" }
                        span { class: "hub-corner tr", aria_hidden: "true" }
                        span { class: "hub-corner bl", aria_hidden: "true" }
                        span { class: "hub-corner br", aria_hidden: "true" }
                        div { class: "hub-screen-inner",
                            div { class: "hub-screen-osd",
                                span { class: "hub-ch-tag",
                                    kbd { class: "hub-key-badge", "[2]" }
                                    "CH-02 // ARSIP VIDEO"
                                }
                                span { class: "hub-meta-tag", "▶ 4 REELS LIVE" }
                            }
                            div { class: "hub-screen-copy",
                                h2 { class: "hub-screen-title crt-aberration", "TONTON ARSIP VIDEO" }
                                p { class: "hub-screen-desc",
                                    "Putar rekaman dokumentasi karhutla USDA, NASA SVS, Pika Smoke Plume, citra NOAA CIRA & arsip Kalimantan '97."
                                }
                            }
                            div { class: "hub-screen-actions",
                                button {
                                    r#type: "button",
                                    class: "cmd-btn btn-primary",
                                    id: "btn-screen-videos-go",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        state.write().docs_modal_open = true;
                                    },
                                    "Buka Teater Video →"
                                }
                                button {
                                    r#type: "button",
                                    class: "chip-btn",
                                    id: "btn-screen-videos-intro",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        view.set(AppView::Intro);
                                    },
                                    "Putar Intro Cepat"
                                }
                            }
                        }
                    }

                    // SCREEN 3: FIRMWARE FLASHER STATION
                    article {
                        id: "hub-screen-flash",
                        class: "hub-screen",
                        "data-screen": "3",
                        "data-accent": "cyan",
                        role: "button",
                        tabindex: "0",
                        onclick: move |_| view.set(AppView::Flasher),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                view.set(AppView::Flasher);
                            }
                        },
                        img { class: "hub-screen-poster", src: MEDIA_WASPADA, alt: "Pratinjau Stasiun Flash Firmware" }
                        video {
                            class: "hub-screen-vid",
                            src: VIDEO_SMOKE,
                            poster: MEDIA_WASPADA,
                            r#loop: true,
                            muted: true,
                            playsinline: true,
                        }
                        div { class: "hub-screen-scrim" }
                        div { class: "hub-sweep-beam", aria_hidden: "true" }
                        span { class: "hub-corner tl", aria_hidden: "true" }
                        span { class: "hub-corner tr", aria_hidden: "true" }
                        span { class: "hub-corner bl", aria_hidden: "true" }
                        span { class: "hub-corner br", aria_hidden: "true" }
                        div { class: "hub-screen-inner",
                            div { class: "hub-screen-osd",
                                span { class: "hub-ch-tag",
                                    kbd { class: "hub-key-badge", "[3]" }
                                    "CH-03 // FIRMWARE"
                                }
                                span { class: "hub-hex-stream", "0x0000 // ESP32-IDF // 460800" }
                            }
                            div { class: "hub-screen-copy",
                                h2 { class: "hub-screen-title crt-aberration", "FLASH FIRMWARE" }
                                p { class: "hub-screen-desc",
                                    "Upload firmware Embassy Rust (RIIL/HILS), C++ PlatformIO, atau .bin esptool ke node ESP32 serta generator CLI."
                                }
                            }
                            div { class: "hub-screen-actions",
                                button {
                                    r#type: "button",
                                    class: "cmd-btn btn-primary",
                                    id: "btn-screen-flash-go",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        view.set(AppView::Flasher);
                                    },
                                    "Buka Stasiun Flasher →"
                                }
                            }
                        }
                    }

                    // SCREEN 4: LOG & CSV ANALYZER STATION
                    article {
                        id: "hub-screen-logs",
                        class: "hub-screen",
                        "data-screen": "4",
                        "data-accent": "ok",
                        role: "button",
                        tabindex: "0",
                        onclick: move |_| view.set(AppView::LogAnalyzer),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                view.set(AppView::LogAnalyzer);
                            }
                        },
                        img { class: "hub-screen-poster", src: MEDIA_NORMAL, alt: "Pratinjau Analisis Log" }
                        video {
                            class: "hub-screen-vid",
                            src: VIDEO_SAT_FIRE,
                            poster: MEDIA_NORMAL,
                            r#loop: true,
                            muted: true,
                            playsinline: true,
                        }
                        div { class: "hub-screen-scrim" }
                        div { class: "hub-sweep-beam", aria_hidden: "true" }
                        span { class: "hub-corner tl", aria_hidden: "true" }
                        span { class: "hub-corner tr", aria_hidden: "true" }
                        span { class: "hub-corner bl", aria_hidden: "true" }
                        span { class: "hub-corner br", aria_hidden: "true" }
                        div { class: "hub-screen-inner",
                            div { class: "hub-screen-osd",
                                span { class: "hub-ch-tag",
                                    kbd { class: "hub-key-badge", "[4]" }
                                    "CH-04 // LOG & CSV LAB"
                                }
                                span { class: "hub-meta-tag", "{total_samples} BARIS • {mqtt_count} MQTT" }
                            }
                            div { class: "hub-screen-mid",
                                div { class: "hub-screen-copy",
                                    h2 { class: "hub-screen-title crt-aberration", "ANALISIS LOG & CSV" }
                                    p { class: "hub-screen-desc",
                                        "Inspeksi histori lonjakan WASPADA/BAHAYA, impor file .csv lokal, grafik tren FI, & ekspor laporan telemetri."
                                    }
                                }
                                div { class: "hub-mini-bars", aria_hidden: "true",
                                    span { class: "hm-1" }
                                    span { class: "hm-2" }
                                    span { class: "hm-3" }
                                    span { class: "hm-4" }
                                    span { class: "hm-5" }
                                    span { class: "hm-6" }
                                }
                            }
                            div { class: "hub-screen-actions",
                                button {
                                    r#type: "button",
                                    class: "cmd-btn btn-primary",
                                    id: "btn-screen-logs-go",
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        view.set(AppView::LogAnalyzer);
                                    },
                                    "Buka Analisis Log →"
                                }
                            }
                        }
                    }
                }
            }

            footer { class: "intro-hud-bottom hub-footer",
                div { class: "intro-hud-left-marks",
                    span { class: "intro-tiny-mark", "QUAD-HUB" }
                    span { class: "intro-tiny-mark", "[1] LIVE • [2] VIDEO • [3] FLASH • [4] LOG" }
                }
                div { class: "intro-marquee-viewport",
                    div { class: "intro-marquee-track",
                        span { class: "intro-marquee-item",
                            "KARHUTLA EDGE-IOT COMMAND HUB // PILIH LAYAR 1–4 ATAU TEKAN ANGKA KEYBOARD // EMBASSY RUST NO_STD + DIOXUS // MQTT :6669 //"
                        }
                        span { class: "intro-marquee-item", aria_hidden: "true",
                            "KARHUTLA EDGE-IOT COMMAND HUB // PILIH LAYAR 1–4 ATAU TEKAN ANGKA KEYBOARD // EMBASSY RUST NO_STD + DIOXUS // MQTT :6669 //"
                        }
                    }
                }
                div { class: "intro-hud-tc",
                    div { class: "vu-bars", "data-live": "true", aria_hidden: "true",
                        span { class: "vu-b1" }
                        span { class: "vu-b2" }
                        span { class: "vu-b3" }
                        span { class: "vu-b4" }
                        span { class: "vu-b5" }
                    }
                    span { class: "intro-tc-val crt-aberration", "{hub_tc}" }
                }
            }
        }
    }
}

#[component]
pub fn FlasherWorkspace(mut view: Signal<AppView>) -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut flash_target = use_signal(|| FlashTarget::RustRiil);
    let mut serial_port = use_signal(|| {
        if cfg!(target_os = "windows") {
            "COM3".to_string()
        } else {
            "/dev/ttyUSB0".to_string()
        }
    });
    let mut bin_path = use_signal(String::new);
    #[cfg_attr(not(feature = "desktop"), allow(unused_mut))]
    let mut flash_busy = use_signal(|| false);
    let mut flash_output = use_signal(|| {
        "Siap melakukan flashing ESP32. Pilih target Rust / C++ / Python, tentukan port serial (atau kosongkan untuk auto-detect espflash), lalu klik Flash Firmware atau salin perintah CLI di bawah."
            .to_string()
    });
    let mut copied_msg = use_signal(|| false);

    let esp_online = {
        let s = state.read();
        s.esp.online || s.sim.esp_online
    };

    let cli_preview = build_cli_command(flash_target(), &serial_port(), &bin_path());
    let cli_copy = cli_preview.clone();

    rsx! {
        div { class: "station-shell", id: "flasher-station",
            header { class: "home-header station-header",
                div {
                    h1 { class: "home-header-title crt-aberration", "CH-03 // STASIUN FLASH FIRMWARE ESP32" }
                    p { class: "home-header-sub",
                        "RUST EMBASSY (RIIL / HILS) • C++ PLATFORMIO (ESP-IDF) • PYTHON ESPTOOL (.BIN)"
                    }
                }
                div { class: "status-cluster",
                    span {
                        class: "pill-badge",
                        "data-tone": if esp_online { "ok" } else { "idle" },
                        span { class: "status-dot", aria_hidden: "true" }
                        if esp_online { "ESP32 Terdeteksi" } else { "ESP32 Standby" }
                    }
                    button {
                        r#type: "button",
                        class: "chip-btn",
                        id: "btn-flash-back-hub",
                        onclick: move |_| view.set(AppView::Home),
                        "← Hub 4-Layar"
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
                        id: "btn-flash-open-live",
                        onclick: move |_| view.set(AppView::Dashboard),
                        "Buka Telemetri Live →"
                    }
                }
            }

            WifiPowerSaveBanner { require_local_host: false }

            section { class: "flash-panel", aria_label: "Flash Firmware ESP32",
                div { class: "panel-head-row",
                    div {
                        h2 { class: "panel-title", "Konfigurasi Target & Port Serial" }
                        div { class: "brand-sub",
                            "Mendukung binary .bin siap pakai (tanpa perlu compile ulang) maupun toolchain lokal (espflash / pio / esptool)."
                        }
                    }
                    span { class: "pill-badge", "{flash_target().label()}" }
                }

                div { class: "flash-grid",
                    label { class: "flash-field",
                        "Target Firmware"
                        select {
                            class: "op-select",
                            value: "{flash_target().key()}",
                            onchange: move |e| {
                                copied_msg.set(false);
                                flash_target.set(FlashTarget::from_key(&e.value()));
                            },
                            option { value: "rust_riil", "Rust Embassy — Mode RIIL" }
                            option { value: "rust_hils", "Rust Embassy — Mode HILS" }
                            option { value: "cpp_pio", "C++ / PlatformIO (ESP-IDF)" }
                            option { value: "python_esptool", "Python / MicroPython (.bin)" }
                        }
                    }

                    label { class: "flash-field",
                        "Port Serial (COMx / ttyUSBx)"
                        input {
                            class: "conn-input",
                            r#type: "text",
                            value: "{serial_port()}",
                            placeholder: "COM3 atau /dev/ttyUSB0",
                            oninput: move |e| {
                                copied_msg.set(false);
                                serial_port.set(e.value());
                            },
                        }
                    }

                    label { class: "flash-field",
                        "Path Binary .bin (Opsional untuk Rust)"
                        input {
                            class: "conn-input",
                            r#type: "text",
                            value: "{bin_path()}",
                            placeholder: "firmware.bin (kosong = build & flash)",
                            oninput: move |e| {
                                copied_msg.set(false);
                                bin_path.set(e.value());
                            },
                        }
                    }

                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
                        id: "btn-flash-exec",
                        disabled: flash_busy(),
                        onclick: move |_| {
                            #[cfg(feature = "desktop")]
                            {
                                let tgt = flash_target();
                                let port = serial_port();
                                let bin = bin_path();
                                flash_busy.set(true);
                                flash_output.set(format!("Menjalankan flashing {} pada port `{}`...", tgt.label(), port));
                                spawn(async move {
                                    let res = tokio::task::spawn_blocking(move || {
                                        run_flash_command(tgt, &port, &bin)
                                    })
                                    .await;
                                    match res {
                                        Ok(Ok(out)) => flash_output.set(format!("[OK]\n{out}")),
                                        Ok(Err(err)) => flash_output.set(format!("[ERROR]\n{err}")),
                                        Err(e) => flash_output.set(format!("[ERROR] Task panic: {e}")),
                                    }
                                    flash_busy.set(false);
                                });
                            }
                            #[cfg(not(feature = "desktop"))]
                            {
                                flash_output.set(
                                    "Flashing serial langsung berjalan dari aplikasi Desktop (karhutla-ui). Pada browser Web, salin perintah CLI di bawah dan jalankan di terminal."
                                        .to_string(),
                                );
                            }
                        },
                        if flash_busy() { "Sedang Flashing..." } else { "Flash Firmware" }
                    }
                }

                div { class: "cli-cmd-box",
                    div { class: "cli-cmd-head",
                        span { class: "sim-zone-label", "GENERATOR PERINTAH CLI TERMINAL (WEB / DESKTOP)" }
                        button {
                            r#type: "button",
                            class: "chip-btn",
                            id: "btn-copy-flash-cli",
                            onclick: move |_| {
                                let js = serde_json::to_string(&cli_copy).unwrap_or_default();
                                let _ = dioxus::document::eval(&format!("navigator.clipboard?.writeText({js})"));
                                copied_msg.set(true);
                            },
                            if copied_msg() { "Tersalin ✓" } else { "Salin Perintah" }
                        }
                    }
                    code { class: "cli-cmd-code", id: "flash-cli-preview", "{cli_preview}" }
                }

                pre { class: "flash-log", "{flash_output()}" }
            }
        }
    }
}

#[component]
pub fn ServerOnlyConsole(mut view: Signal<AppView>) -> Element {
    let state = use_context::<Signal<AppState>>();
    let s = state.read();
    let lan_url = if s.embedded_lan_url.trim().is_empty() {
        "http://127.0.0.1:8080".to_string()
    } else {
        s.embedded_lan_url.clone()
    };
    let broker_ok = s.sim.broker_connected;
    let esp_online = s.sim.esp_online;
    let broker_port = s.sim.broker_port;
    drop(s);

    rsx! {
        div { class: "server-only-shell",
            WifiPowerSaveBanner { require_local_host: false }
            div { class: "panel-card",
                div { class: "panel-head-row",
                    div {
                        h1 { class: "panel-title", "Karhutla Embedded Server — Mode Headless" }
                        div { class: "brand-sub", "Grafik UI dinonaktifkan untuk menghemat resource. Perangkat lain di LAN tetap bisa terhubung." }
                    }
                    span {
                        class: "pill-badge",
                        "data-tone": if broker_ok { "ok" } else { "warn" },
                        span { class: "status-dot" }
                        if broker_ok { "Server & Broker Aktif" } else { "Broker Belum Terhubung" }
                    }
                }

                div { class: "server-meta-grid",
                    div { class: "server-meta-box",
                        span { "Web UI LAN URL" }
                        strong { "{lan_url}" }
                    }
                    div { class: "server-meta-box",
                        span { "MQTT Broker Port" }
                        strong { ":{broker_port}" }
                    }
                    div { class: "server-meta-box",
                        span { "Status Node ESP32" }
                        strong { if esp_online { "ONLINE" } else { "OFFLINE / STANDBY" } }
                    }
                }

                div { class: "modal-actions",
                    button {
                        r#type: "button",
                        class: "cmd-btn",
                        onclick: move |_| view.set(AppView::Home),
                        "← Hub 4-Layar"
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
                        onclick: move |_| view.set(AppView::Dashboard),
                        "Buka Dashboard UI"
                    }
                }
            }
        }
    }
}
