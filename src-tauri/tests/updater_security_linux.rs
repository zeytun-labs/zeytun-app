//! Linux AppImage rules. They run on every host, because the release gate
//! may verify the Linux archive from another OS.
use semver::Version;
use serde_json::{json, Value};
use std::path::PathBuf;
use zeytun_lib::update_security::*;

const KEY: &str = include_str!("fixtures/updater/linux-fixture.pub");
const RELEASE: &str = "Zeytun_3.0.0_amd64.AppImage";
const ARM: &str = "Zeytun_3.0.0_aarch64.AppImage";
const TARGET: &str = "linux-x86_64";
const BASE: &str = "https://github.com/zeytun-labs/zeytun-app/releases/download";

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
        kind: BundleKind::LinuxAppImage,
    }
}
fn config() -> Value {
    let mut config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    config["version"] = json!("3.0.0");
    config["plugins"]["updater"]["pubkey"] = json!(KEY.trim());
    config
}
fn manifest(file: &str, signed: &str) -> Value {
    json!({"version":"3.0.0","platforms":{TARGET:{
        "url":format!("{BASE}/v3.0.0/{file}"),
        "signature":signature(signed).trim()}}})
}

#[test]
fn signed_appimage_of_the_tag_passes() {
    assert!(verify_release(&config(), &manifest(RELEASE, RELEASE), &fixture(""), TARGET).is_ok());
    assert!(verify_archive(read(RELEASE), &signature(RELEASE), KEY, &expected()).is_ok());
}

#[test]
fn appimage_for_another_architecture_is_rejected() {
    let error = verify_archive(read(ARM), &signature(ARM), KEY, &expected())
        .err()
        .unwrap();
    assert!(error.contains("architecture"), "{error}");
}

#[test]
fn signature_and_appimage_magic_are_required() {
    assert!(verify_archive(read(RELEASE), &signature(ARM), KEY, &expected()).is_err());
    let error = verify_bundle(&read("not-appimage_3.0.0_amd64.AppImage"), &expected()).unwrap_err();
    assert!(error.contains("AppImage"), "{error}");
    for bytes in [
        b"".to_vec(),
        b"\x7fELF".to_vec(),
        read(RELEASE)[..12].to_vec(),
    ] {
        assert!(verify_bundle(&bytes, &expected()).is_err());
    }
}

#[test]
fn asset_name_must_state_the_release_version_and_architecture() {
    let check = |url: &str| validate_asset_url(&url.parse().unwrap(), &expected(), None);
    assert_eq!(check(&format!("{BASE}/v3.0.0/{RELEASE}")).unwrap(), RELEASE);
    for name in [
        "Zeytun_1.0.0_amd64.AppImage",
        "Zeytun_3.0.0_aarch64.AppImage",
        "Zeytun_3.0.0_amd64.deb",
        "Zeytun_3.0.0_x64-setup.exe",
        "_3.0.0_amd64.AppImage",
    ] {
        assert!(check(&format!("{BASE}/v3.0.0/{name}")).is_err(), "{name}");
    }
    assert!(check(&format!("{BASE}/v1.0.0/{RELEASE}")).is_err());
}

#[test]
fn linux_targets_map_to_appimages() {
    assert_eq!(
        BundleKind::from_target("linux-x86_64").unwrap(),
        (BundleKind::LinuxAppImage, "x86_64")
    );
    assert!(BundleKind::from_target("linux-i686").is_err());
}
