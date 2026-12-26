// src-tauri/src/adapters/system_proxy.rs

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub struct SystemProxyManager;

/// Marker file proving Zeytun (not the user or another app) turned the OS
/// proxy on. Survives crashes / force-quit so the next launch can clean up
/// only what we changed.
static OWNERSHIP_MARKER: OnceLock<PathBuf> = OnceLock::new();
/// In-process mirror of the marker, for when the marker path is unset or
/// the file write failed.
static OWNED_IN_PROCESS: AtomicBool = AtomicBool::new(false);

const MARKER_FILE_NAME: &str = "system-proxy.owned";

impl SystemProxyManager {
    /// Register where the ownership marker lives. Call once, before any
    /// `enable`/`disable` (first call wins).
    pub fn set_state_dir(dir: &Path) {
        let _ = OWNERSHIP_MARKER.set(dir.join(MARKER_FILE_NAME));
    }

    /// Point the OS proxy at Zeytun and record that we own it.
    pub fn enable(&self, host: &str, port: u16) -> Result<(), String> {
        // Record ownership *before* touching the OS so a crash mid-apply
        // still leaves a marker for the next launch to clean up.
        Self::mark_owned(host, port);
        // Covers what no in-process cleanup can: SIGKILL, native crashes,
        // force-quit. Needs the marker's directory to find it later.
        if let Some(dir) = OWNERSHIP_MARKER.get().and_then(|path| path.parent()) {
            crate::proxy_watchdog::ensure_started(dir);
        }
        self.apply_enable(host, port)
    }

    /// Turn the OS proxy off, but only if Zeytun owns the current setting.
    pub fn disable(&self) -> Result<(), String> {
        if !Self::is_owned() {
            // A proxy we never set belongs to the user (or another app).
            return Ok(());
        }
        // Keep the marker on failure: a proxy left pointing at a dead local
        // port breaks the user's network, so the next disable/launch retries.
        self.apply_disable()?;
        Self::clear_owned();
        Ok(())
    }

    /// `true` when this process or a previous (crashed) run enabled the proxy.
    fn is_owned() -> bool {
        OWNED_IN_PROCESS.load(Ordering::SeqCst)
            || OWNERSHIP_MARKER.get().is_some_and(|path| path.exists())
    }

    fn mark_owned(host: &str, port: u16) {
        OWNED_IN_PROCESS.store(true, Ordering::SeqCst);
        if let Some(path) = OWNERSHIP_MARKER.get() {
            let _ = std::fs::write(path, format!("{}:{port}", normalize_proxy_host(host)));
        }
    }

    fn clear_owned() {
        OWNED_IN_PROCESS.store(false, Ordering::SeqCst);
        if let Some(path) = OWNERSHIP_MARKER.get() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Normalize proxy target host. `0.0.0.0`, `::`, or empty string are unspecified
/// bind addresses (INADDR_ANY) and illegal as connect destinations on Windows
/// (WSAEADDRNOTAVAIL 10049). Local OS system proxy must always target loopback.
fn normalize_proxy_host(host: &str) -> &str {
    match host {
        "0.0.0.0" | "::" | "" => "127.0.0.1",
        other => other,
    }
}

#[cfg(target_os = "macos")]
impl SystemProxyManager {
    /// Enable system proxy across all active/enabled network services.
    /// Attempts all services; succeeds if at least one service was successfully configured.
    fn apply_enable(&self, host: &str, port: u16) -> Result<(), String> {
        let host = normalize_proxy_host(host);
        let services = self.network_services();
        let port_str = port.to_string();
        let mut first_error = None;
        let mut any_success = false;

        for service in &services {
            let mut service_ok = true;
            for args in [
                &["-setwebproxy", service.as_str(), host, port_str.as_str()][..],
                &[
                    "-setsecurewebproxy",
                    service.as_str(),
                    host,
                    port_str.as_str(),
                ][..],
                &[
                    "-setsocksfirewallproxy",
                    service.as_str(),
                    host,
                    port_str.as_str(),
                ][..],
                &["-setwebproxystate", service.as_str(), "on"][..],
                &["-setsecurewebproxystate", service.as_str(), "on"][..],
                &["-setsocksfirewallproxystate", service.as_str(), "on"][..],
            ] {
                if let Err(err) = self.run_networksetup(args) {
                    first_error.get_or_insert(err);
                    service_ok = false;
                }
            }
            if service_ok {
                any_success = true;
            }
        }

        if any_success || services.is_empty() {
            Ok(())
        } else {
            first_error.map_or(Ok(()), Err)
        }
    }

    /// Disable system proxy across all network services.
    fn apply_disable(&self) -> Result<(), String> {
        let mut first_error = None;
        for service in self.network_services() {
            for setting in [
                "-setwebproxystate",
                "-setsecurewebproxystate",
                "-setsocksfirewallproxystate",
            ] {
                if let Err(error) = self.run_networksetup(&[setting, &service, "off"]) {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Discover all active, non-disabled network services via `networksetup`.
    /// Filters out disabled services (prefixed with `*`) and header lines.
    /// Falls back to `["Wi-Fi"]` if `networksetup` fails.
    fn network_services(&self) -> Vec<String> {
        use std::process::Command;

        if let Ok(output) = Command::new("networksetup")
            .arg("-listallnetworkservices")
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let services: Vec<String> = stdout
                    .lines()
                    .map(|line| line.trim())
                    .filter(|line| !line.is_empty())
                    .filter(|line| !line.starts_with('*'))
                    .filter(|line| !line.starts_with("An asterisk"))
                    .map(|line| line.to_string())
                    .collect();
                if !services.is_empty() {
                    return services;
                }
            }
        }
        vec!["Wi-Fi".to_string()]
    }

    fn run_networksetup(&self, args: &[&str]) -> Result<(), String> {
        use std::process::Command;

        let output = Command::new("networksetup")
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        Ok(())
    }
}

#[cfg(target_os = "windows")]
impl SystemProxyManager {
    const INTERNET_SETTINGS: &'static str =
        r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    /// Enable system proxy in Windows registry and notify WinINet.
    fn apply_enable(&self, host: &str, port: u16) -> Result<(), String> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        use winreg::RegKey;

        let effective_host = normalize_proxy_host(host);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(Self::INTERNET_SETTINGS, KEY_SET_VALUE)
            .map_err(|e| format!("Failed to open Internet Settings registry key: {e}"))?;

        let proxy_server = format!("{}:{}", effective_host, port);
        key.set_value("ProxyServer", &proxy_server)
            .map_err(|e| format!("Failed to set ProxyServer: {e}"))?;

        key.set_value("ProxyEnable", &1u32)
            .map_err(|e| format!("Failed to set ProxyEnable: {e}"))?;

        let proxy_override = "<local>;localhost;127.*";
        let _ = key.set_value("ProxyOverride", &proxy_override);

        self.refresh_wininet();
        Ok(())
    }

    /// Disable system proxy in Windows registry and notify WinINet.
    fn apply_disable(&self) -> Result<(), String> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(Self::INTERNET_SETTINGS, KEY_SET_VALUE)
            .map_err(|e| format!("Failed to open Internet Settings registry key: {e}"))?;

        key.set_value("ProxyEnable", &0u32)
            .map_err(|e| format!("Failed to set ProxyEnable: {e}"))?;

        self.refresh_wininet();
        Ok(())
    }

    fn refresh_wininet(&self) {
        use windows::Win32::Networking::WinInet::{
            InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
        };

        unsafe {
            let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
            let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
        }
    }
}

/// Linux has no single system proxy: GNOME-based desktops (GNOME, Unity,
/// Cinnamon, MATE, Budgie) read `org.gnome.system.proxy`, KDE reads
/// `kioslaverc`. Zeytun sets every one it finds; browsers and most apps follow
/// the desktop's setting.
#[cfg(target_os = "linux")]
impl SystemProxyManager {
    const IGNORE_HOSTS: [&'static str; 4] = ["localhost", "127.0.0.0/8", "::1", "*.local"];

    fn apply_enable(&self, host: &str, port: u16) -> Result<(), String> {
        let host = normalize_proxy_host(host);
        let mut applied = false;
        if let Some(gsettings) = linux_tool("gsettings") {
            let ignore = format!(
                "[{}]",
                Self::IGNORE_HOSTS.map(|h| format!("'{h}'")).join(", ")
            );
            let port = port.to_string();
            for schema in ["http", "https", "socks"] {
                let schema = format!("org.gnome.system.proxy.{schema}");
                run_linux(&gsettings, &["set", &schema, "host", host])?;
                run_linux(&gsettings, &["set", &schema, "port", &port])?;
            }
            run_linux(
                &gsettings,
                &["set", "org.gnome.system.proxy", "ignore-hosts", &ignore],
            )?;
            // Set the mode last, once the addresses it points to are in place.
            run_linux(
                &gsettings,
                &["set", "org.gnome.system.proxy", "mode", "manual"],
            )?;
            applied = true;
        }
        if let Some(kwrite) = kde_config_tool() {
            let http = format!("http://{host} {port}");
            let socks = format!("socks://{host} {port}");
            let ignore = Self::IGNORE_HOSTS.join(",");
            for (key, value) in [
                ("httpProxy", http.as_str()),
                ("httpsProxy", http.as_str()),
                ("socksProxy", socks.as_str()),
                ("NoProxyFor", ignore.as_str()),
                ("ProxyType", "1"),
            ] {
                run_kde(&kwrite, key, value)?;
            }
            notify_kde();
            applied = true;
        }
        if applied {
            Ok(())
        } else {
            Err(format!(
                "This desktop has no proxy setting Zeytun can change. Use TUN, or set your apps' proxy to {host}:{port}."
            ))
        }
    }

    fn apply_disable(&self) -> Result<(), String> {
        let mut result = Ok(());
        if let Some(gsettings) = linux_tool("gsettings") {
            result = run_linux(
                &gsettings,
                &["set", "org.gnome.system.proxy", "mode", "none"],
            );
        }
        if let Some(kwrite) = kde_config_tool() {
            // Try KDE even when GNOME failed: both may be in use.
            let kde = run_kde(&kwrite, "ProxyType", "0");
            notify_kde();
            result = result.and(kde);
        }
        result
    }
}

/// A tool on `PATH`, or `None` when this desktop does not have it.
#[cfg(target_os = "linux")]
fn linux_tool(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join(name))
        .find(|path| path.is_file())
}

/// Plasma 6 ships `kwriteconfig6`, Plasma 5 `kwriteconfig5`. Only used on a
/// KDE session, so a stray binary elsewhere does not get a kioslaverc written.
#[cfg(target_os = "linux")]
fn kde_config_tool() -> Option<PathBuf> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE")) {
        return None;
    }
    linux_tool("kwriteconfig6").or_else(|| linux_tool("kwriteconfig5"))
}

#[cfg(target_os = "linux")]
fn run_linux(tool: &Path, args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new(tool)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run {}: {e}", tool.display()))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{} {} failed: {}",
            tool.display(),
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(target_os = "linux")]
fn run_kde(tool: &Path, key: &str, value: &str) -> Result<(), String> {
    run_linux(
        tool,
        &[
            "--file",
            "kioslaverc",
            "--group",
            "Proxy Settings",
            "--key",
            key,
            value,
        ],
    )
}

/// Running KDE apps reread `kioslaverc` only when told to.
#[cfg(target_os = "linux")]
fn notify_kde() {
    if let Some(dbus) = linux_tool("dbus-send") {
        let _ = std::process::Command::new(dbus)
            .args([
                "--type=signal",
                "/KIO/Scheduler",
                "org.kde.KIO.Scheduler.reparseSlaveConfiguration",
                "string:",
            ])
            .output();
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
impl SystemProxyManager {
    fn apply_enable(&self, _host: &str, _port: u16) -> Result<(), String> {
        Err("System proxy is not supported on this system.".into())
    }

    fn apply_disable(&self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_proxy_host() {
        assert_eq!(normalize_proxy_host("0.0.0.0"), "127.0.0.1");
        assert_eq!(normalize_proxy_host("::"), "127.0.0.1");
        assert_eq!(normalize_proxy_host(""), "127.0.0.1");
        assert_eq!(normalize_proxy_host("127.0.0.1"), "127.0.0.1");
        assert_eq!(normalize_proxy_host("localhost"), "localhost");
        assert_eq!(normalize_proxy_host("192.168.1.100"), "192.168.1.100");
    }

    #[test]
    fn parses_network_services_output_ignoring_disabled_and_headers() {
        let sample = "An asterisk (*) denotes that a network service is disabled.\nAX88179A\n*Thunderbolt Bridge\nWi-Fi\n*Surge\n";
        let services: Vec<String> = sample
            .lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .filter(|line| !line.starts_with('*'))
            .filter(|line| !line.starts_with("An asterisk"))
            .map(|line| line.to_string())
            .collect();

        assert_eq!(services, vec!["AX88179A".to_string(), "Wi-Fi".to_string()]);
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn windows_proxy_roundtrip() {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey(super::SystemProxyManager::INTERNET_SETTINGS)
            .unwrap();
        let orig_enable: Option<u32> = key.get_value("ProxyEnable").ok();
        let orig_server: Option<String> = key.get_value("ProxyServer").ok();

        let mgr = super::SystemProxyManager;
        mgr.enable("0.0.0.0", 39999).unwrap();

        let key = hkcu
            .open_subkey(super::SystemProxyManager::INTERNET_SETTINGS)
            .unwrap();
        let new_enable: u32 = key.get_value("ProxyEnable").unwrap();
        let new_server: String = key.get_value("ProxyServer").unwrap();
        assert_eq!(new_enable, 1);
        assert_eq!(new_server, "127.0.0.1:39999");

        // Restore original user settings
        if let Some(orig_enable) = orig_enable {
            if orig_enable == 1 {
                if let Some(orig_server) = orig_server {
                    let parts: Vec<&str> = orig_server.split(':').collect();
                    let port = parts.get(1).and_then(|p| p.parse().ok()).unwrap_or(8080);
                    let host = parts.first().copied().unwrap_or("127.0.0.1");
                    let _ = mgr.enable(host, port);
                }
            } else {
                let _ = mgr.disable();
            }
        }
    }
}
