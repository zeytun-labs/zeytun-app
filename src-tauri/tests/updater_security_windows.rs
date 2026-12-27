//! Windows installer rules. They run on every host, because the release gate
//! may verify the Windows archive from another OS.
use semver::Version;
use serde_json::{json, Value};
use std::path::PathBuf;
use zeytun_lib::update_security::*;

const KEY: &str = include_str!("fixtures/updater/windows-fixture.pub");
const RELEASE: &str = "Zeytun_3.0.0_x64-setup.exe";
const OLDER: &str = "Zeytun_1.0.0_x64-setup.exe";
const FOREIGN: &str = "Other_3.0.0_x64-setup.exe";
const TARGET: &str = "windows-x86_64";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/updater")
        .join(name)
}
fn read(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).unwrap()
}
fn signature(name: &str) -> String {
    std::fs::read_to_string(fixture(&format!("{name}.sig"))).unwrap()
}
fn expected() -> BundleRequirements {
    BundleRequirements {
        version: Version::parse("3.0.0").unwrap(),
        identifier: PRODUCTION_ID.into(),
        arch: "x86_64".into(),
        kind: BundleKind::WindowsNsis,
    }
}
fn config() -> Value {
    let mut config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    config["version"] = json!("3.0.0");
    config["plugins"]["updater"]["pubkey"] = json!(KEY.trim());
    config
}
/// Points the manifest's only Windows asset at `file`, signed as `signed`.
fn manifest(file: &str, signed: &str) -> Value {
    json!({"version":"3.0.0","platforms":{TARGET:{
        "url":format!("https://github.com/zeytun-labs/zeytun-app/releases/download/v3.0.0/{file}"),
        "signature":signature(signed).trim()}}})
}
fn artifacts() -> PathBuf {
    fixture("")
}

#[test]
fn signed_installer_with_matching_version_and_name_passes() {
    assert!(verify_release(&config(), &manifest(RELEASE, RELEASE), &artifacts(), TARGET).is_ok());
    assert!(verify_archive(read(RELEASE), &signature(RELEASE), KEY, &expected()).is_ok());
}

#[test]
fn authentic_older_installer_cannot_be_served_as_a_new_version() {
    let error = verify_archive(read(OLDER), &signature(OLDER), KEY, &expected())
        .err()
        .unwrap();
    assert!(error.contains("version"), "{error}");
}

#[test]
fn signed_installer_of_another_product_is_rejected() {
    let error = verify_archive(read(FOREIGN), &signature(FOREIGN), KEY, &expected())
        .err()
        .unwrap();
    assert!(error.contains("not Zeytun"), "{error}");
}

#[test]
fn signature_must_cover_the_exact_installer() {
    assert!(verify_archive(read(RELEASE), &signature(OLDER), KEY, &expected()).is_err());
    let mut tampered = read(RELEASE);
    *tampered.last_mut().unwrap() ^= 1;
    assert!(verify_archive(tampered, &signature(RELEASE), KEY, &expected()).is_err());
}

#[test]
fn conflicting_or_malformed_version_resources_fail_closed() {
    let error = verify_bundle(&read("conflicting-setup.exe"), &expected()).unwrap_err();
    assert!(error.contains("conflicting"), "{error}");
    for bytes in [b"".to_vec(), b"MZ".to_vec(), read(RELEASE)[..0x80].to_vec()] {
        assert!(verify_bundle(&bytes, &expected()).is_err());
    }
    let mut not_pe = read(RELEASE);
    not_pe[0x40] = b'X';
    assert!(verify_bundle(&not_pe, &expected()).is_err());
}

#[test]
fn windows_assets_must_be_the_architecture_installer_of_the_tag() {
    let base = "https://github.com/zeytun-labs/zeytun-app/releases/download";
    let check = |url: &str| validate_asset_url(&url.parse().unwrap(), &expected(), None);
    assert_eq!(check(&format!("{base}/v3.0.0/{RELEASE}")).unwrap(), RELEASE);
    for url in [
        format!("{base}/v1.0.0/{RELEASE}"),
        format!("{base}/v3.0.0/Zeytun_3.0.0_arm64-setup.exe"),
        format!("{base}/v3.0.0/Zeytun_3.0.0_x64_en-US.msi"),
        format!("{base}/v3.0.0/Zeytun.app.tar.gz"),
        format!("{base}/v3.0.0/_x64-setup.exe"),
    ] {
        assert!(check(&url).is_err(), "{url}");
    }
}

#[test]
fn manifest_targets_pick_the_matching_archive_format() {
    assert_eq!(
        BundleKind::from_target("windows-x86_64").unwrap(),
        (BundleKind::WindowsNsis, "x86_64")
    );
    assert_eq!(
        BundleKind::from_target("darwin-aarch64").unwrap(),
        (BundleKind::MacApp, "aarch64")
    );
    for target in ["freebsd-x86_64", "windows-i686", "darwin", ""] {
        assert!(BundleKind::from_target(target).is_err(), "{target}");
    }
    // A Windows platform entry pointing at a mac archive is refused.
    let mut wrong = manifest(RELEASE, RELEASE);
    wrong["platforms"][TARGET]["url"] = json!(
        "https://github.com/zeytun-labs/zeytun-app/releases/download/v3.0.0/Zeytun.app.tar.gz"
    );
    assert!(verify_release(&config(), &wrong, &artifacts(), TARGET).is_err());
}

#[test]
fn updater_lab_is_refused_for_windows_targets() {
    let mut config = config();
    config["identifier"] = json!(LAB_ID);
    config["plugins"]["updater"]["endpoints"] = json!(["http://127.0.0.1:9876/latest.json"]);
    config["plugins"]["updater"]["dangerousInsecureTransportProtocol"] = json!(true);
    assert!(verify_manifest(
        &config,
        &manifest(RELEASE, RELEASE),
        &artifacts(),
        TARGET,
        true
    )
    .is_err());
}

/// Checks a real installer built by `tauri build`, e.g. a CI artifact:
/// `ZEYTUN_WINDOWS_INSTALLER=path/Zeytun_0.3.1-beta_x64-setup.exe cargo test -- --ignored`
#[test]
#[ignore]
fn real_tauri_installer_carries_the_app_version() {
    let path = std::env::var("ZEYTUN_WINDOWS_INSTALLER").expect("ZEYTUN_WINDOWS_INSTALLER");
    let version: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let mut expected = expected();
    expected.version = Version::parse(version["version"].as_str().unwrap()).unwrap();
    verify_bundle(&std::fs::read(path).unwrap(), &expected).unwrap();
}
