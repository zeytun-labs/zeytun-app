//! Versions and system details for the About page.

/// The core this build ships, from the pinned release.
pub fn core_version() -> Option<String> {
    let release: serde_json::Value =
        serde_json::from_str(include_str!("../../scripts/core-release.json")).ok()?;
    let version = release["tag"].as_str()?.strip_prefix("zeytun-core-v")?;
    Some(version.to_string())
}

/// Like `macOS 26.5, Apple silicon`.
pub fn system() -> String {
    use sysinfo::System;
    let name = match std::env::consts::OS {
        "macos" => System::os_version().map(|version| format!("macOS {version}")),
        "windows" => System::long_os_version(),
        _ => System::name().map(|name| match System::os_version() {
            Some(version) => format!("{name} {version}"),
            None => name,
        }),
    };
    let chip = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "Apple silicon",
        ("macos", _) => "Intel",
        (_, "aarch64") => "ARM",
        _ => "64-bit",
    };
    let name = name.unwrap_or_else(|| std::env::consts::OS.to_string());
    format!("{name}, {chip}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pinned_core_has_a_version() {
        let version = super::core_version().expect("the tag names a version");
        assert!(semver::Version::parse(&version).is_ok(), "got {version}");
    }

    #[test]
    fn the_system_is_named() {
        let system = super::system();
        assert!(system.contains(", "), "got {system}");
        #[cfg(target_os = "macos")]
        assert!(system.starts_with("macOS "), "got {system}");
    }
}
