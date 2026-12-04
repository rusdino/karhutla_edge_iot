//! Linux Wi-Fi power-save detection/disable helper.

#[cfg(target_os = "linux")]
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiPowerSaveStatus {
    pub iface: String,
    pub power_save_on: bool,
}

pub fn is_valid_iface_name(iface: &str) -> bool {
    !iface.is_empty()
        && iface.len() <= 32
        && iface
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub fn parse_iw_interfaces(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Interface "))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter(|n| !n.starts_with("p2p-dev-") && is_valid_iface_name(n))
        .map(|n| n.to_string())
        .collect()
}

pub fn parse_power_save_on(output: &str) -> Option<bool> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("power save: on") {
        Some(true)
    } else if lower.contains("power save: off") {
        Some(false)
    } else {
        None
    }
}

pub fn manual_disable_cmd(iface: &str) -> String {
    format!("sudo iw dev {iface} set power_save off")
}

#[cfg(target_os = "linux")]
fn find_iw_bin() -> &'static str {
    ["/usr/sbin/iw", "/sbin/iw", "/usr/bin/iw"]
        .into_iter()
        .find(|p| std::path::Path::new(p).is_file())
        .unwrap_or("iw")
}

#[cfg(target_os = "linux")]
fn query_power_save(iface: &str) -> Option<bool> {
    let out = Command::new(find_iw_bin())
        .args(["dev", iface, "get", "power_save"])
        .output()
        .ok()?;
    parse_power_save_on(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(target_os = "linux")]
pub fn detect_wifi_power_save() -> Option<WifiPowerSaveStatus> {
    let out = Command::new(find_iw_bin()).arg("dev").output().ok()?;
    let ifaces = parse_iw_interfaces(&String::from_utf8_lossy(&out.stdout));
    let mut first_off = None;
    for iface in ifaces {
        match query_power_save(&iface) {
            Some(true) => {
                return Some(WifiPowerSaveStatus { iface, power_save_on: true });
            }
            Some(false) if first_off.is_none() => {
                first_off = Some(WifiPowerSaveStatus { iface, power_save_on: false });
            }
            _ => {}
        }
    }
    first_off
}

#[cfg(not(target_os = "linux"))]
pub fn detect_wifi_power_save() -> Option<WifiPowerSaveStatus> {
    None
}

#[cfg(target_os = "linux")]
pub fn disable_wifi_power_save_pkexec(iface: &str) -> Result<WifiPowerSaveStatus, String> {
    if !is_valid_iface_name(iface) {
        return Err(format!("Nama interface tidak valid: '{iface}'."));
    }
    let manual = manual_disable_cmd(iface);
    let out = Command::new("pkexec")
        .args([find_iw_bin(), "dev", iface, "set", "power_save", "off"])
        .output()
        .map_err(|e| format!("Gagal menjalankan pkexec ({e}). Jalankan manual: {manual}"))?;
    if !out.status.success() {
        return Err(format!(
            "Gagal mematikan power save (dibatalkan/ditolak). Jalankan manual: {manual}"
        ));
    }
    let power_save_on = query_power_save(iface).unwrap_or(false);
    Ok(WifiPowerSaveStatus { iface: iface.to_string(), power_save_on })
}

#[cfg(not(target_os = "linux"))]
pub fn disable_wifi_power_save_pkexec(_iface: &str) -> Result<WifiPowerSaveStatus, String> {
    Err("Hanya didukung di Linux.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_iw_interfaces_skips_p2p() {
        let o = "phy#0\n\tInterface wlp1s0\n\t\tifindex 3\n\tInterface p2p-dev-wlp1s0\n";
        assert_eq!(parse_iw_interfaces(o), vec!["wlp1s0".to_string()]);
    }

    #[test]
    fn parse_power_save_variants() {
        assert_eq!(parse_power_save_on("Power save: on"), Some(true));
        assert_eq!(parse_power_save_on("Power save: off"), Some(false));
        assert_eq!(parse_power_save_on("whatever"), None);
    }

    #[test]
    fn validates_iface_name() {
        assert!(is_valid_iface_name("wlp1s0"));
        assert!(is_valid_iface_name("wlan0"));
        assert!(!is_valid_iface_name("; rm -rf"));
        assert!(!is_valid_iface_name(""));
        assert!(!is_valid_iface_name("wl an"));
    }
}
