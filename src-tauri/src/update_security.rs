//! One trust policy for native installation and release verification. No renderer
//! can supply a public key, target version, identity, endpoint, or raw bytes.
use base64::Engine;
use flate2::read::GzDecoder;
use semver::Version;
use serde_json::Value;
use std::path::Path;
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
    path::Component,
};
use url::Url;

pub const REPOSITORY: &str = "zeytun-labs/zeytun-app";
pub const PRODUCTION_ID: &str = "com.zeytun.app";
pub const LAB_ID: &str = "com.zeytun.app.lab";
const MAX_METADATA: u64 = 1024 * 1024;
const MAX_EXPANDED: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug)]
pub struct BundleRequirements {
    pub version: Version,
    pub identifier: String,
    pub arch: String,
    pub kind: BundleKind,
}

/// The updater archive format of one release target. Checks follow the target
/// being verified, not the host, so CI on one OS can gate another OS's archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleKind {
    /// `Zeytun.app` packed as `.app.tar.gz`.
    MacApp,
    /// NSIS `*_x64-setup.exe`, run by the updater with `/UPDATE`.
    WindowsNsis,
    /// `*_<version>_amd64.AppImage`, swapped in place of the running AppImage.
    LinuxAppImage,
}

impl BundleKind {
    /// The format this build installs, or `None` where in-app updates are off.
    pub fn host() -> Option<Self> {
        if cfg!(target_os = "macos") {
            Some(Self::MacApp)
        } else if cfg!(target_os = "windows") {
            Some(Self::WindowsNsis)
        } else if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
            // A .deb belongs to the package manager; only the AppImage replaces itself.
            Some(Self::LinuxAppImage)
        } else {
            None
        }
    }

    /// Splits an updater platform key such as `darwin-aarch64` or `windows-x86_64`.
    pub fn from_target(target: &str) -> Result<(Self, &str)> {
        let (kind, arch) = if let Some(arch) = target.strip_prefix("darwin-") {
            (Self::MacApp, arch)
        } else if let Some(arch) = target.strip_prefix("windows-") {
            (Self::WindowsNsis, arch)
        } else if let Some(arch) = target.strip_prefix("linux-") {
            (Self::LinuxAppImage, arch)
        } else {
            return Err("Unsupported release target".into());
        };
        if !["aarch64", "x86_64"].contains(&arch) {
            return Err("Unsupported release target".into());
        }
        Ok((kind, arch))
    }

    fn archive_suffix(self, arch: &str, version: &Version) -> Result<String> {
        Ok(match self {
            Self::MacApp => ".app.tar.gz".into(),
            Self::WindowsNsis => match arch {
                "x86_64" => "_x64-setup.exe".into(),
                "aarch64" => "_arm64-setup.exe".into(),
                _ => return Err("Unsupported Windows architecture".into()),
            },
            // The AppImage carries no version Zeytun can read without unpacking
            // its squashfs, so the signed asset's name must state it.
            Self::LinuxAppImage => match arch {
                "x86_64" => format!("_{version}_amd64.AppImage"),
                "aarch64" => format!("_{version}_aarch64.AppImage"),
                _ => return Err("Unsupported Linux architecture".into()),
            },
        })
    }
}

/// Construction is private to successful authentication and metadata checks.
pub struct VerifiedArchive(Vec<u8>);
impl VerifiedArchive {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

pub fn verify_archive(
    bytes: Vec<u8>,
    signature: &str,
    pubkey: &str,
    expected: &BundleRequirements,
) -> Result<VerifiedArchive> {
    let decode = |text: &str| -> Result<String> {
        String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(text.trim())
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    };
    let key = minisign_verify::PublicKey::decode(&decode(pubkey)?).map_err(|e| e.to_string())?;
    let signature =
        minisign_verify::Signature::decode(&decode(signature)?).map_err(|e| e.to_string())?;
    key.verify(&bytes, &signature, true)
        .map_err(|e| e.to_string())?;
    verify_bundle(&bytes, expected)?;
    Ok(VerifiedArchive(bytes))
}

/// Reads the signed archive without extracting it. Reject ambiguity between the
/// metadata we inspect and the paths the updater will install.
pub fn verify_bundle(bytes: &[u8], expected: &BundleRequirements) -> Result<()> {
    match expected.kind {
        BundleKind::WindowsNsis => verify_windows_installer(bytes, expected),
        BundleKind::MacApp => verify_mac_archive(bytes, expected),
        BundleKind::LinuxAppImage => verify_appimage(bytes, expected),
    }
}

fn verify_mac_archive(bytes: &[u8], expected: &BundleRequirements) -> Result<()> {
    {
        let mut archive = tar::Archive::new(GzDecoder::new(bytes));
        let mut root = None;
        let mut paths = HashSet::new();
        let mut metadata = None;
        let mut executables = HashMap::new();
        let mut expanded = 0u64;
        for entry in archive.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path().map_err(|e| e.to_string())?.into_owned();
            let parts: Vec<_> = path
                .components()
                .map(|component| match component {
                    Component::Normal(part) => part
                        .to_str()
                        .map(str::to_owned)
                        .ok_or("Non-UTF8 archive path"),
                    _ => Err("Unsafe archive path"),
                })
                .collect::<std::result::Result<_, _>>()?;
            let first = parts
                .first()
                .filter(|p| p.ends_with(".app"))
                .ok_or("Expected a single .app archive root")?;
            if root.as_ref().is_some_and(|r| r != first) {
                return Err("Multiple app roots".into());
            }
            root = Some(first.clone());
            if !paths.insert(path) || paths.len() > MAX_ENTRIES {
                return Err("Duplicate or excessive archive entries".into());
            }
            let kind = entry.header().entry_type();
            // This app's release format contains regular files and directories only.
            // Reject links, devices and extension entries rather than following them.
            if !kind.is_file() && !kind.is_dir() {
                return Err("Unsupported archive entry type".into());
            }
            expanded = expanded
                .checked_add(entry.size())
                .ok_or("Archive size overflow")?;
            if expanded > MAX_EXPANDED {
                return Err("Expanded archive is too large".into());
            }
            if parts.len() == 3 && parts[1] == "Contents" && parts[2] == "Info.plist" {
                if !kind.is_file() || entry.size() > MAX_METADATA {
                    return Err("Invalid bundle metadata".into());
                }
                let mut data = Vec::new();
                entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
                metadata =
                    Some(plist::Value::from_reader(Cursor::new(data)).map_err(|e| e.to_string())?);
            } else if parts.len() == 4
                && parts[1] == "Contents"
                && parts[2] == "MacOS"
                && kind.is_file()
            {
                let mut header = Vec::new();
                entry
                    .take(1024)
                    .read_to_end(&mut header)
                    .map_err(|e| e.to_string())?;
                executables.insert(parts[3].clone(), header);
            }
        }
        let metadata = metadata.ok_or("Missing bundle Info.plist")?;
        validate_bundle_metadata(&metadata, expected)?;
        let executable = metadata
            .as_dictionary()
            .and_then(|m| m.get("CFBundleExecutable"))
            .and_then(plist::Value::as_string)
            .filter(|name| !name.is_empty() && !name.contains(['/', '\\']))
            .ok_or("Missing or invalid CFBundleExecutable")?;
        let header = executables
            .get(executable)
            .ok_or("Missing bundle executable")?;
        if !mach_o_has_arch(header, &expected.arch) {
            return Err("Bundle architecture does not match target".into());
        }
        Ok(())
    }
}

pub fn validate_bundle_metadata(
    metadata: &plist::Value,
    expected: &BundleRequirements,
) -> Result<()> {
    let dict = metadata
        .as_dictionary()
        .ok_or("Invalid Info.plist dictionary")?;
    let get = |key| {
        dict.get(key)
            .and_then(plist::Value::as_string)
            .ok_or_else(|| format!("Missing {key}"))
    };
    let version = Version::parse(get("CFBundleShortVersionString")?).map_err(|e| e.to_string())?;
    if version != expected.version {
        return Err("Signed bundle version does not match release version".into());
    }
    let build = Version::parse(get("CFBundleVersion")?).map_err(|e| e.to_string())?;
    if build != expected.version {
        return Err("Signed bundle build version does not match release version".into());
    }
    if get("CFBundleIdentifier")? != expected.identifier {
        return Err("Signed bundle identifier does not match app".into());
    }
    Ok(())
}

/// Product name Windows installers carry in their version resource. The NSIS
/// stub has no bundle identifier, so this plus the signing key stands in for it.
pub const PRODUCT_NAME: &str = "Zeytun";

/// Reads the version resource of the signed NSIS installer without running it.
/// The stub is always 32-bit, so the architecture is bound by the asset name.
fn verify_windows_installer(bytes: &[u8], expected: &BundleRequirements) -> Result<()> {
    if expected.identifier != PRODUCTION_ID {
        return Err("Windows updates exist only for the production app".into());
    }
    let resources = pe_resource_section(bytes)?;
    let version =
        Version::parse(&version_string(resources, "ProductVersion")?).map_err(|e| e.to_string())?;
    if version != expected.version {
        return Err("Signed installer version does not match release version".into());
    }
    let file_version =
        Version::parse(&version_string(resources, "FileVersion")?).map_err(|e| e.to_string())?;
    if file_version != expected.version {
        return Err("Signed installer file version does not match release version".into());
    }
    if version_string(resources, "ProductName")? != PRODUCT_NAME {
        return Err("Signed installer is not Zeytun".into());
    }
    Ok(())
}

/// An AppImage is an ELF runtime for its architecture with a squashfs after
/// it, marked by the `AI\x02` type-2 magic at offset 8. The runtime's machine
/// binds the architecture; the version is bound by the signed asset name.
fn verify_appimage(bytes: &[u8], expected: &BundleRequirements) -> Result<()> {
    if expected.identifier != PRODUCTION_ID {
        return Err("Linux updates exist only for the production app".into());
    }
    if bytes.get(..4) != Some(b"\x7fELF") || bytes.get(8..11) != Some(b"AI\x02") {
        return Err("Update is not a type-2 AppImage".into());
    }
    // 64-bit, little-endian, then e_machine at 18.
    if bytes.get(4..6) != Some(&[2, 1]) {
        return Err("Update is not a 64-bit little-endian AppImage".into());
    }
    let machine = match expected.arch.as_str() {
        "x86_64" => 0x3e,
        "aarch64" => 0xb7,
        _ => return Err("Unsupported Linux architecture".into()),
    };
    if read_u16(bytes, 18)? != machine {
        return Err("AppImage architecture does not match target".into());
    }
    Ok(())
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16> {
    let raw = bytes.get(at..at + 2).ok_or("Truncated installer")?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32> {
    let raw = bytes.get(at..at + 4).ok_or("Truncated installer")?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

/// Returns the raw `.rsrc` section of a PE file.
fn pe_resource_section(bytes: &[u8]) -> Result<&[u8]> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("Installer is not a Windows executable".into());
    }
    let pe = read_u32(bytes, 0x3c)? as usize;
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("Installer has no PE header".into());
    }
    let sections = read_u16(bytes, pe + 6)? as usize;
    let optional = read_u16(bytes, pe + 20)? as usize;
    let table = pe + 24 + optional;
    let mut found = None;
    for index in 0..sections.min(96) {
        let header = table + index * 40;
        if bytes.get(header..header + 8) == Some(b".rsrc\0\0\0") {
            if found.is_some() {
                return Err("Installer has more than one resource section".into());
            }
            let size = read_u32(bytes, header + 16)? as usize;
            let start = read_u32(bytes, header + 20)? as usize;
            found = Some(
                bytes
                    .get(start..start.checked_add(size).ok_or("Invalid resource section")?)
                    .ok_or("Truncated resource section")?,
            );
        }
    }
    found.ok_or_else(|| "Installer has no version resource".into())
}

/// Finds one `StringFileInfo` value. Every copy of the key must agree, so a
/// second language table cannot carry a different version.
fn version_string(resources: &[u8], key: &str) -> Result<String> {
    let needle: Vec<u8> = key
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut value = None;
    let mut from = 0;
    while let Some(found) = resources[from..]
        .windows(needle.len())
        .position(|window| window == needle.as_slice())
    {
        let at = from + found;
        from = at + 1;
        // A String block is wLength, wValueLength (in UTF-16 units), wType, szKey.
        if at < 6 || read_u16(resources, at - 2)? != 1 {
            continue;
        }
        let units = read_u16(resources, at - 4)? as usize;
        let start = (at + needle.len()).next_multiple_of(4);
        let raw = resources
            .get(start..start + units * 2)
            .ok_or("Truncated version resource")?;
        let text: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect();
        let text = String::from_utf16(&text).map_err(|e| e.to_string())?;
        if value.as_ref().is_some_and(|seen| seen != &text) {
            return Err(format!("Installer has conflicting {key} values"));
        }
        value = Some(text);
    }
    value.ok_or_else(|| format!("Installer is missing {key}"))
}

fn mach_o_has_arch(bytes: &[u8], arch: &str) -> bool {
    let cpu = match arch {
        "aarch64" => 0x0100_000c,
        "x86_64" => 0x0100_0007,
        _ => return false,
    };
    if bytes.len() < 8 {
        return false;
    }
    match &bytes[..4] {
        [0xcf, 0xfa, 0xed, 0xfe] => u32::from_le_bytes(bytes[4..8].try_into().unwrap()) == cpu,
        [0xfe, 0xed, 0xfa, 0xcf] => u32::from_be_bytes(bytes[4..8].try_into().unwrap()) == cpu,
        [0xca, 0xfe, 0xba, 0xbe] | [0xca, 0xfe, 0xba, 0xbf] => {
            let count = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
            let stride = if bytes[3] == 0xbf { 32 } else { 20 };
            count <= 16
                && bytes.len() >= 8 + count * stride
                && (0..count).any(|i| {
                    u32::from_be_bytes(bytes[8 + i * stride..12 + i * stride].try_into().unwrap())
                        == cpu
                })
        }
        _ => false,
    }
}

pub fn ensure_newer(target: &Version, current: &Version) -> Result<()> {
    if !target.cmp_precedence(current).is_gt() {
        return Err("Update must be newer than the installed app".into());
    }
    Ok(())
}

fn public_key_material(encoded: &str) -> Result<Vec<u8>> {
    let text = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|e| e.to_string())?;
    let text = std::str::from_utf8(&text).map_err(|e| e.to_string())?;
    minisign_verify::PublicKey::decode(text).map_err(|e| e.to_string())?;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(text.lines().nth(1).ok_or("Missing public key bytes")?)
        .map_err(|e| e.to_string())?;
    Ok(raw.get(10..).ok_or("Invalid public key")?.to_vec())
}

fn insecure_flag(plugin: &Value, names: &[&str]) -> Result<bool> {
    let mut enabled = false;
    for name in names {
        if let Some(value) = plugin.get(*name) {
            enabled |= value
                .as_bool()
                .ok_or_else(|| format!("Invalid boolean flag {name}"))?;
        }
    }
    Ok(enabled)
}

/// Only the explicit lab feature AND isolated identifier may enable HTTP.
/// Ordinary debug builds retain production trust/endpoint rules.
pub fn lab_endpoint(config: &Value, lab_enabled: bool) -> Result<Option<Url>> {
    let plugin = &config["plugins"]["updater"];
    if insecure_flag(
        plugin,
        &[
            "dangerousAcceptInvalidCerts",
            "dangerous-accept-invalid-certs",
            "dangerousAcceptInvalidHostnames",
            "dangerous-accept-invalid-hostnames",
        ],
    )? {
        return Err("Invalid TLS certificates are forbidden".into());
    }
    if lab_enabled && config["identifier"] == LAB_ID {
        let endpoints = plugin["endpoints"]
            .as_array()
            .ok_or("Missing lab endpoints")?;
        if endpoints.len() != 1 || plugin["dangerousInsecureTransportProtocol"] != true {
            return Err("Lab requires one explicit loopback endpoint".into());
        }
        let endpoint = Url::parse(endpoints[0].as_str().ok_or("Invalid lab endpoint")?)
            .map_err(|e| e.to_string())?;
        if endpoint.scheme() != "http"
            || endpoint.host_str() != Some("127.0.0.1")
            || endpoint.port().is_none()
            || endpoint.path() != "/latest.json"
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
        {
            return Err("Lab endpoint must be an explicit 127.0.0.1 HTTP URL".into());
        }
        let production: Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).map_err(|e| e.to_string())?;
        if public_key_material(plugin["pubkey"].as_str().ok_or("Missing lab public key")?)?
            == public_key_material(
                production["plugins"]["updater"]["pubkey"]
                    .as_str()
                    .ok_or("Missing production public key")?,
            )?
        {
            return Err("Lab must use a separate signing key".into());
        }
        return Ok(Some(endpoint));
    }
    if config["identifier"] == LAB_ID
        || insecure_flag(
            plugin,
            &[
                "dangerousInsecureTransportProtocol",
                "dangerous-insecure-transport-protocol",
            ],
        )?
    {
        return Err("Lab updater settings require the lab feature and isolated identifier".into());
    }
    let endpoints = plugin["endpoints"]
        .as_array()
        .ok_or("Missing production endpoint")?;
    let expected = format!("https://github.com/{REPOSITORY}/releases/latest/download/latest.json");
    if endpoints.len() != 1 || endpoints[0] != expected {
        return Err("Unexpected production updater endpoint".into());
    }
    Ok(None)
}

pub fn validate_asset_url(
    url: &Url,
    expected: &BundleRequirements,
    lab: Option<&Url>,
) -> Result<String> {
    let version = &expected.version;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Invalid updater asset URL".into());
    }
    let filename = if let Some(endpoint) = lab {
        if url.origin() != endpoint.origin() {
            return Err("Lab asset must stay on its loopback origin".into());
        }
        let parts: Vec<_> = url.path_segments().ok_or("Invalid asset path")?.collect();
        if parts.len() != 1 {
            return Err("Invalid lab asset path".into());
        }
        parts[0].to_owned()
    } else {
        let prefix = format!("https://github.com/{REPOSITORY}/releases/download/v{version}/");
        url.as_str()
            .strip_prefix(&prefix)
            .filter(|name| !name.contains('/'))
            .ok_or("Asset must belong to the selected release tag")?
            .to_owned()
    };
    let filename = percent_encoding::percent_decode_str(&filename)
        .decode_utf8()
        .map_err(|e| e.to_string())?
        .into_owned();
    let suffix = expected.kind.archive_suffix(&expected.arch, version)?;
    if filename.len() <= suffix.len()
        || !filename.ends_with(&suffix)
        || filename.contains(['/', '\\'])
        || filename.starts_with('.')
    {
        return Err("Invalid updater archive filename".into());
    }
    Ok(filename)
}

pub fn verify_release(
    config: &Value,
    manifest: &Value,
    artifacts: &Path,
    target: &str,
) -> Result<()> {
    verify_manifest(config, manifest, artifacts, target, false)
}

pub fn verify_manifest(
    config: &Value,
    manifest: &Value,
    artifacts: &Path,
    target: &str,
    lab_enabled: bool,
) -> Result<()> {
    if !lab_enabled && config["identifier"] != PRODUCTION_ID {
        return Err("Release must use production identity".into());
    }
    let lab = lab_endpoint(config, lab_enabled)?;
    if lab_enabled && lab.is_none() {
        return Err("Expected isolated lab config".into());
    }
    serde_json::from_value::<tauri_plugin_updater::RemoteRelease>(manifest.clone())
        .map_err(|e| e.to_string())?;
    let version = Version::parse(
        config["version"]
            .as_str()
            .ok_or("Missing release version")?,
    )
    .map_err(|e| e.to_string())?;
    if manifest["version"].as_str() != Some(version.to_string().as_str()) {
        return Err("Manifest version does not match config".into());
    }
    let (kind, arch) = BundleKind::from_target(target)?;
    if lab_enabled && kind != BundleKind::MacApp {
        return Err("The updater lab is macOS-only".into());
    }
    let expected = BundleRequirements {
        version,
        identifier: if lab_enabled {
            LAB_ID.into()
        } else {
            PRODUCTION_ID.into()
        },
        arch: arch.into(),
        kind,
    };
    let platform = &manifest["platforms"][target];
    let url = Url::parse(platform["url"].as_str().ok_or("Missing asset URL")?)
        .map_err(|e| e.to_string())?;
    let filename = validate_asset_url(&url, &expected, lab.as_ref())?;
    let bytes = std::fs::read(artifacts.join(filename)).map_err(|e| e.to_string())?;
    verify_archive(
        bytes,
        platform["signature"].as_str().ok_or("Missing signature")?,
        config["plugins"]["updater"]["pubkey"]
            .as_str()
            .ok_or("Missing public key")?,
        &expected,
    )?;
    Ok(())
}
