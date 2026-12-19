use crate::state::AppState;
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppView {
    Home,
    Dashboard,
    ServerOnly,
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

#[cfg(feature = "desktop")]
fn find_repo_subdir_from<'a>(
    starts: impl IntoIterator<Item = &'a std::path::Path>,
    rel: &str,
    marker: &str,
) -> Option<std::path::PathBuf> {
    for start in starts {
        for anc in start.ancestors() {
            let candidate = anc.join(rel);
            if candidate.join(marker).exists() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(feature = "desktop")]
fn find_repo_subdir(rel: &str, marker: &str) -> Option<std::path::PathBuf> {
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut starts = Vec::with_capacity(3);
    if let Some(p) = cwd.as_deref() {
        starts.push(p);
    }
    if let Some(p) = exe.as_deref() {
        starts.push(p);
    }
    starts.push(manifest);
    find_repo_subdir_from(starts, rel, marker)
}

#[cfg(feature = "desktop")]
fn run_flash_command(target: FlashTarget, port: &str, bin_path: &str) -> Result<String, String> {
    use std::process::Command;

    let port = port.trim();
    let bin = bin_path.trim();
    let mut work_dir: Option<std::path::PathBuf> = None;
    let mut mqtt_host_env: Option<String> = None;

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
                let fw_dir = find_repo_subdir("firmware/karhutla_esp32_rs/firmware", "Cargo.toml")
                    .ok_or_else(|| {
                        "Folder `firmware/karhutla_esp32_rs/firmware` tidak ditemukan. Jalankan aplikasi dari dalam repo atau gunakan file .bin siap pakai.".to_string()
                    })?;
                let mut a = vec![
                    "espflash".to_string(),
                    "flash".to_string(),
                    "--release".to_string(),
                    "--no-default-features".to_string(),
                    "--features".to_string(),
                    feat.to_string(),
                ];
                if let Some(parent) = fw_dir.parent() {
                    let pt = parent.join("partitions.csv");
                    if pt.exists() {
                        a.push("--partition-table".to_string());
                        a.push(pt.to_string_lossy().into_owned());
                    }
                }
                if !port.is_empty() {
                    a.push("--port".to_string());
                    a.push(port.to_string());
                }
                if std::env::var_os("KARHUTLA_MQTT_HOST").is_none() {
                    let (ip, is_fallback) = karhutla_server::engine::detect_lan_ip_info();
                    if !is_fallback {
                        mqtt_host_env = Some(ip);
                    }
                }
                work_dir = Some(fw_dir);
                ("cargo", a)
            }
        }
        FlashTarget::CppPlatformIo => {
            let pio_dir = find_repo_subdir("firmware/karhutla_esp32", "platformio.ini")
                .ok_or_else(|| {
                    "Folder `firmware/karhutla_esp32` tidak ditemukan. Jalankan aplikasi dari dalam repo atau gunakan file .bin siap pakai.".to_string()
                })?;
            let mut a = vec![
                "run".to_string(),
                "-d".to_string(),
                pio_dir.to_string_lossy().into_owned(),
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
    if let Some(dir) = work_dir.as_deref() {
        cmd.current_dir(dir);
    }
    if let Some(host) = mqtt_host_env.as_deref() {
        cmd.env("KARHUTLA_MQTT_HOST", host);
    }

    let output = cmd.output().map_err(|e| {
        format!(
            "Gagal menjalankan `{prog}`: {e}. Pastikan `{prog}` tersedia di PATH atau gunakan binary .bin siap pakai."
        )
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let dir_prefix = work_dir
        .as_deref()
        .map(|d| format!("(cd {}) ", d.display()))
        .unwrap_or_default();
    let env_prefix = mqtt_host_env
        .as_deref()
        .map(|h| format!("KARHUTLA_MQTT_HOST={h} "))
        .unwrap_or_default();
    let combined = format!(
        "{}{}$ {} {}\n{}\n{}",
        dir_prefix,
        env_prefix,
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
    let mut flash_target = use_signal(|| FlashTarget::RustRiil);
    let mut serial_port = use_signal(|| {
        if cfg!(target_os = "windows") {
            "COM3".to_string()
        } else {
            "/dev/ttyUSB0".to_string()
        }
    });
    let mut bin_path = use_signal(String::new);
    let mut flash_busy = use_signal(|| false);
    let mut flash_output = use_signal(|| {
        "Siap melakukan flashing ESP32. Pilih target Rust / C++ / Python, tentukan port serial (atau kosongkan untuk auto-detect espflash), lalu klik Flash Firmware.".to_string()
    });

    let (is_embedded, lan_url, broker_ok, esp_online) = {
        let s = state.read();
        (
            s.is_embedded_host,
            s.embedded_lan_url.clone(),
            s.sim.broker_connected,
            s.sim.esp_online,
        )
    };

    rsx! {
        div { class: "home-shell",
            header { class: "home-header",
                div {
                    div { class: "home-header-title", "Karhutla Edge-IoT — Control Launcher" }
                    	div { class: "home-header-sub",
    				if !lan_url.is_empty() {
        				"Embedded Host Aktif • LAN: {lan_url} • Broker :6669"
    				} else {
        				"Mode Client / Web • Broker Default :6669"
    				}
			    }
                }
                div { class: "status-cluster",
                    span {
                        class: "pill-badge",
                        "data-tone": if broker_ok { "ok" } else { "warn" },
                        span { class: "status-dot" }
                        if broker_ok { "Broker Online" } else { "Broker Offline" }
                    }
                    span {
                        class: "pill-badge",
                        "data-tone": if esp_online { "ok" } else { "idle" },
                        span { class: "status-dot" }
                        if esp_online { "ESP32 Terdeteksi" } else { "ESP32 Belum Terdeteksi" }
                    }
                }
            }
            WifiPowerSaveBanner { require_local_host: false }

            section { class: "home-mode-grid", aria_label: "Pilih Mode Operasi",
                // 1. Server + UI
                article { class: "home-mode-card", "data-featured": "true",
                    div {
                        div { class: "home-mode-kicker", "01 / RECOMMENDED" }
                        h2 { class: "home-mode-title", "Start Server + UI" }
                        p { class: "home-mode-desc",
                            "Menjalankan Embedded Host (SITL/HILS + MQTT Bridge) sekaligus membuka pusat telemetri & kendali penuh."
                        }
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
                        onclick: move |_| view.set(AppView::Dashboard),
                        "Buka Server + Dashboard"
                    }
                }

                // 2. Server Only
                article { class: "home-mode-card",
                    div {
                        div { class: "home-mode-kicker", "02 / HEADLESS LAN" }
                        h2 { class: "home-mode-title", "Server Only" }
                        p { class: "home-mode-desc",
                            "Menahan UI grafik agar hemat CPU/RAM dan hanya menampilkan status server LAN & broker :6669 untuk diakses dari HP/laptop lain."
                        }
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn",
                        disabled: !is_embedded,
                        onclick: move |_| view.set(AppView::ServerOnly),
                        if is_embedded { "Masuk Mode Server Only" } else { "Hanya di Aplikasi Desktop" }
                    }
                }

                // 3. UI Only
                article { class: "home-mode-card",
                    div {
                        div { class: "home-mode-kicker", "03 / REMOTE CLIENT" }
                        h2 { class: "home-mode-title", "UI Only (Remote / Direct)" }
                        p { class: "home-mode-desc",
                            "Buka dashboard dan sambungkan langsung ke Server LAN lain atau broker MQTT eksternal tanpa menjalankan simulasi lokal."
                        }
                    }
                    button {
                        r#type: "button",
                        class: "cmd-btn",
                        onclick: move |_| {
                            state.write().conn_modal_open = true;
                            view.set(AppView::Dashboard);
                        },
                        "Pilih Server LAN & Buka UI"
                    }
                }
            }

            // Firmware Flasher Panel
            section { class: "flash-panel", aria_label: "Flash Firmware ESP32",
                div { class: "panel-head-row",
                    div {
                        h2 { class: "panel-title", "Flash Firmware ESP32 (Rust / C++ / Python)" }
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
                            onchange: move |e| flash_target.set(FlashTarget::from_key(&e.value())),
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
                            oninput: move |e| serial_port.set(e.value()),
                        }
                    }

                    label { class: "flash-field",
                        "Path Binary .bin (Opsional untuk Rust)"
                        input {
                            class: "conn-input",
                            r#type: "text",
                            value: "{bin_path()}",
                            placeholder: "firmware.bin (kosong = build & flash)",
                            oninput: move |e| bin_path.set(e.value()),
                        }
                    }

                    button {
                        r#type: "button",
                        class: "cmd-btn btn-primary",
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
                                    "Flashing serial hanya tersedia pada aplikasi Desktop (Windows/Linux). Jalankan karhutla-ui.exe untuk flashing ESP32."
                                        .to_string(),
                                );
                            }
                        },
                        if flash_busy() { "Sedang Flashing..." } else { "Flash Firmware" }
                    }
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
                        "Kembali ke Home"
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
