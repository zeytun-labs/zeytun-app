// src-tauri/src/adapters/privileged_core.rs
//
// macOS TUN needs zeytun-core to run as root. The app installs a launchd
// helper once (one admin prompt): `zeytun-core helper`, run by launchd from a
// root-owned copy of the bundled core. After that the app sends the helper
// config *content* over a unix socket and the helper validates it, stages it
// in its own root-owned directory and runs the core. See
// docs/macos-privileged-core.md. This module keeps everything root touches
// out of the user's reach:
//
//   * The core copy lives in a root-owned directory
//     (`/Library/Application Support/Zeytun/bin`), never in app data, as a
//     plain 0755 binary. Nothing is setuid any more.
//   * It is copied from the app bundle *as the user* into a root-owned temp
//     file and its SHA-256 is checked against the hash baked into the app
//     before it is moved into place.
//   * The launchd plist names that exact core and the installing user's uid;
//     the helper only answers that uid.
//
// Without the helper (TUN never used), sessions run the unprivileged
// app-data copy as the user.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use sha2::{Digest, Sha256};

/// Root-owned install prefix for the privileged core and its staged config.
///
/// Each build identity gets its own prefix, like the ports in `constants.rs`.
/// Installing a core deletes the other versions in `bin/`, so a shared prefix
/// would let a `make dev` TUN session remove the installed app's setuid core
/// and overwrite the config it is running.
#[cfg(all(
    target_os = "macos",
    not(debug_assertions),
    not(feature = "updater-lab")
))]
pub const PRIVILEGED_ROOT: &str = "/Library/Application Support/Zeytun";
#[cfg(all(target_os = "macos", debug_assertions, not(feature = "updater-lab")))]
pub const PRIVILEGED_ROOT: &str = "/Library/Application Support/Zeytun Dev";
#[cfg(all(target_os = "macos", feature = "updater-lab"))]
pub const PRIVILEGED_ROOT: &str = "/Library/Application Support/Zeytun Lab";

static BUNDLED_CORE: OnceLock<PathBuf> = OnceLock::new();

/// Remember where the app bundle's zeytun-core lives. Only this copy is ever
/// promoted to root; the app-data copy is user-writable.
pub fn set_bundled_core_source(path: &Path) {
    let _ = BUNDLED_CORE.set(path.to_path_buf());
}

pub fn bundled_core_source() -> Option<&'static Path> {
    BUNDLED_CORE.get().map(PathBuf::as_path)
}

/// Lowercase hex SHA-256 of a file, streamed.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Ok when `path` hashes to `expected` (lowercase hex SHA-256).
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(format!(
            "SHA-256 mismatch for {}: expected {expected}, got {actual}",
            path.display()
        ))
    }
}

/// The ownership rule a root-executed core (or any directory above it) must
/// satisfy: owned by root, not writable by group or other. `setuid` asks for
/// the setuid bit as well.
pub fn is_trusted_root_file(uid: u32, mode: u32, setuid: bool) -> bool {
    uid == 0 && mode & 0o022 == 0 && (!setuid || mode & 0o4000 != 0)
}

/// Delete setuid binaries left in a user-writable directory by older builds
/// (which made the app-data copy setuid-root). Their directory belongs to the
/// user, so unlinking works without privileges. Returns what was removed.
#[cfg(unix)]
pub fn remove_stale_setuid_cores(dir: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_core = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with("zeytun-core"));
        let is_setuid = fs::symlink_metadata(&path)
            .is_ok_and(|meta| meta.file_type().is_file() && meta.mode() & 0o6000 != 0);
        if is_core && is_setuid && fs::remove_file(&path).is_ok() {
            removed.push(path);
        }
    }
    removed
}

/// Delete files in the unprivileged runtime config directory that the user
/// no longer owns. Older builds ran the setuid core there, so root created
/// `cache.db`; the unprivileged core then fails at startup with
/// "open cache.db: permission denied". These are caches the core recreates,
/// and the directory is the user's, so unlinking needs no privilege. Only
/// regular files directly in `dir` are touched. Returns what was removed.
#[cfg(unix)]
pub fn remove_foreign_owned_files(dir: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let own_uid = unsafe { libc::getuid() };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let foreign = fs::symlink_metadata(&path)
            .is_ok_and(|meta| meta.file_type().is_file() && meta.uid() != own_uid);
        if foreign && fs::remove_file(&path).is_ok() {
            removed.push(path);
        }
    }
    removed
}

#[cfg(target_os = "macos")]
pub fn privileged_core_path() -> PathBuf {
    Path::new(PRIVILEGED_ROOT)
        .join("bin")
        .join(format!("zeytun-core-{}", env!("CARGO_PKG_VERSION")))
}

/// SHA-256 of the bundled core, baked in by `build.rs` from
/// `resources/bin/<platform>/zeytun-core`. It lives inside the code-signed app
/// binary, so replacing the core inside the .app cannot also replace the hash
/// it is checked against.
pub const EMBEDDED_CORE_SHA256: Option<&str> = option_env!("ZEYTUN_CORE_SHA256");

/// The hash the privileged core must match. Release builds without an
/// embedded hash refuse TUN rather than trust the file on disk; debug builds
/// (no native resources at compile time) fall back to hashing the bundle.
pub fn expected_core_sha256(bundled: &Path) -> Result<String, String> {
    match EMBEDDED_CORE_SHA256 {
        Some(hash) => Ok(hash.to_ascii_lowercase()),
        None if cfg!(debug_assertions) => sha256_file(bundled),
        None => Err(
            "This build has no embedded zeytun-core hash, so TUN mode is disabled. Reinstall Zeytun."
                .to_string(),
        ),
    }
}

/// launchd label of the privileged helper, one per build identity like
/// `PRIVILEGED_ROOT`, so a dev build never replaces the installed app's helper.
#[cfg(all(
    target_os = "macos",
    not(debug_assertions),
    not(feature = "updater-lab")
))]
pub const HELPER_LABEL: &str = "com.zeytun.helper";
#[cfg(all(target_os = "macos", debug_assertions, not(feature = "updater-lab")))]
pub const HELPER_LABEL: &str = "com.zeytun.helper.dev";
#[cfg(all(target_os = "macos", feature = "updater-lab"))]
pub const HELPER_LABEL: &str = "com.zeytun.helper.lab";

#[cfg(target_os = "macos")]
pub fn helper_socket_path() -> PathBuf {
    Path::new(PRIVILEGED_ROOT).join("run").join("helper.sock")
}

#[cfg(target_os = "macos")]
fn helper_plist_path() -> PathBuf {
    Path::new("/Library/LaunchDaemons").join(format!("{HELPER_LABEL}.plist"))
}

/// True when `installed` is a root-owned binary, not writable by group or
/// other, whose bytes match `expected_sha256`. A setuid bit left by older
/// installs is tolerated here; installing the helper clears it.
#[cfg(unix)]
pub fn installed_core_is_trusted(installed: &Path, expected_sha256: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = fs::symlink_metadata(installed) else {
        return false;
    };
    meta.file_type().is_file()
        && is_trusted_root_file(meta.uid(), meta.mode(), false)
        && verify_sha256(installed, expected_sha256).is_ok()
}

/// Hashing the ~90 MB core on every start is wasteful, so the trust check is
/// remembered for the file's (size, mtime). Root replacing the file changes
/// both; nobody else can write it.
#[cfg(target_os = "macos")]
fn installed_core_is_trusted_cached(installed: &Path, expected_sha256: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    use std::sync::Mutex;
    type Key = (PathBuf, u64, i64, i64, String);
    static CACHE: Mutex<Option<Key>> = Mutex::new(None);
    let Ok(meta) = fs::symlink_metadata(installed) else {
        return false;
    };
    let key = (
        installed.to_path_buf(),
        meta.size(),
        meta.mtime(),
        meta.mtime_nsec(),
        expected_sha256.to_string(),
    );
    if let Ok(cache) = CACHE.lock() {
        if cache.as_ref() == Some(&key) {
            return meta.file_type().is_file()
                && is_trusted_root_file(meta.uid(), meta.mode(), false);
        }
    }
    let trusted = installed_core_is_trusted(installed, expected_sha256);
    if trusted {
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Some(key);
        }
    }
    trusted
}

/// The plist launchd runs, for the core this app version ships and this
/// user. Only root can write it.
#[cfg(target_os = "macos")]
fn helper_plist(core: &Path, uid: u32) -> String {
    let core = xml_escape(&core.to_string_lossy());
    let socket = xml_escape(&helper_socket_path().to_string_lossy());
    let log = xml_escape(
        &Path::new(PRIVILEGED_ROOT)
            .join("run")
            .join("helper.log")
            .to_string_lossy(),
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{HELPER_LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{core}</string>
		<string>helper</string>
		<string>--socket</string>
		<string>{socket}</string>
		<string>--uid</string>
		<string>{uid}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>StandardOutPath</key>
	<string>{log}</string>
	<key>StandardErrorPath</key>
	<string>{log}</string>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "macos")]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// True when the helper for this app version and user is installed and
/// answering: the root-owned core matches the bundled hash, the plist runs
/// exactly that core for this uid, and the socket handshakes. Anything else
/// (first use, app update, another user) needs `install_helper`.
#[cfg(target_os = "macos")]
pub fn helper_is_current() -> bool {
    let Some(bundled) = bundled_core_source() else {
        return false;
    };
    let Ok(expected) = expected_core_sha256(bundled) else {
        return false;
    };
    let core = privileged_core_path();
    let uid = unsafe { libc::getuid() };
    installed_core_is_trusted_cached(&core, &expected)
        && fs::read_to_string(helper_plist_path())
            .is_ok_and(|plist| plist == helper_plist(&core, uid))
        && crate::adapters::helper_client::probe(&helper_socket_path())
}

/// Runs as root inside the single admin prompt that installs the helper.
/// Arguments arrive as positional parameters, never spliced into the script:
///   $1 caller uid   $2 bundled core   $3 expected sha256 ("-" = keep core)
///   $4 root prefix  $5 core file name $6 launchd label  $7 plist path
///   $8 plist body
/// The core is read with `sudo -u` as the caller, so a symlink in a user path
/// cannot make root copy a file the user could not read themselves, and it
/// is hashed before it becomes root-owned. Older installs' setuid core and
/// staged config are removed: the helper replaces both.
#[cfg(target_os = "macos")]
const HELPER_INSTALL_SCRIPT: &str = r##"set -eu
umask 022
uid="$1"; src_core="$2"; expected="$3"; root="$4"; core_name="$5"; label="$6"; plist="$7"; body="$8"
for d in "$root" "$root/bin" "$root/run"; do
  if [ -L "$d" ]; then echo "refusing symlinked $d" >&2; exit 2; fi
  mkdir -p "$d"; chown root:wheel "$d"; chmod 755 "$d"
done
if [ "$expected" != "-" ]; then
  tmp=$(mktemp "$root/bin/.zeytun-core.XXXXXX")
  /usr/bin/sudo -n -u "#$uid" /bin/cat -- "$src_core" > "$tmp"
  actual=$(/usr/bin/shasum -a 256 "$tmp" | /usr/bin/cut -d' ' -f1)
  if [ "$actual" != "$expected" ]; then
    rm -f "$tmp"; echo "zeytun-core SHA-256 mismatch: refusing to install" >&2; exit 3
  fi
  mv -f "$tmp" "$root/bin/$core_name"
fi
chown root:wheel "$root/bin/$core_name"; chmod 755 "$root/bin/$core_name"
for old in "$root"/bin/zeytun-core-*; do
  if [ "$old" != "$root/bin/$core_name" ]; then rm -f "$old"; fi
done
rm -f "$root/run/config.json" "$root/run/config.sha256"
/bin/launchctl bootout "system/$label" 2>/dev/null || true
tmp=$(mktemp "/Library/LaunchDaemons/.zeytun-helper.XXXXXX")
printf '%s' "$body" > "$tmp"
chown root:wheel "$tmp"; chmod 644 "$tmp"; mv -f "$tmp" "$plist"
/bin/launchctl bootstrap system "$plist"
"##;

/// Stops the helper (and with it the core it runs), removes its plist and
/// the whole root-owned prefix. The prefix is checked against the known
/// install locations so a bad argument can never `rm -rf` anything else.
#[cfg(target_os = "macos")]
const HELPER_UNINSTALL_SCRIPT: &str = r##"set -eu
label="$1"; plist="$2"; root="$3"
case "$root" in
  "/Library/Application Support/Zeytun"|"/Library/Application Support/Zeytun Dev"|"/Library/Application Support/Zeytun Lab") ;;
  *) echo "refusing to remove $root" >&2; exit 2 ;;
esac
/bin/launchctl bootout "system/$label" 2>/dev/null || true
rm -f "$plist"
rm -rf "$root"
"##;

/// Run `script` as root behind the macOS admin prompt.
#[cfg(target_os = "macos")]
fn run_as_admin(script: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    use std::process::Command;
    let output = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "set cmd to \"/bin/sh -c \" & quoted form of (item 1 of argv) & \" zeytun-privileged\"",
            "-e",
            "repeat with i from 2 to count of argv",
            "-e",
            "set cmd to cmd & \" \" & quoted form of (item i of argv)",
            "-e",
            "end repeat",
            "-e",
            "do shell script cmd with administrator privileges",
            "-e",
            "end run",
        ])
        .arg(script)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to execute osascript: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("SHA-256 mismatch") {
        return Err(
            "The bundled zeytun-core changed during install and was not trusted. Reinstall Zeytun."
                .to_string(),
        );
    }
    if stderr.contains("-128") {
        return Err("Administrator approval was cancelled.".to_string());
    }
    Err(format!(
        "Administrator approval is needed to install the Zeytun helper. {}",
        stderr.trim()
    ))
}

/// Install (or update) the privileged helper with one admin prompt, then
/// wait until it answers. After this, TUN and every core start run through
/// the helper without prompting.
#[cfg(target_os = "macos")]
pub fn install_helper() -> Result<(), String> {
    use std::ffi::OsStr;

    let bundled = bundled_core_source()
        .ok_or("Bundled zeytun-core not found; cannot install the Zeytun helper")?;
    let expected = expected_core_sha256(bundled)?;
    let core = privileged_core_path();
    let core_arg = if installed_core_is_trusted(&core, &expected) {
        "-".to_string()
    } else {
        expected.clone()
    };
    let core_name = core
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid privileged core path")?
        .to_string();
    let uid = unsafe { libc::getuid() };
    let uid_arg = uid.to_string();
    let plist = helper_plist_path();
    let body = helper_plist(&core, uid);

    run_as_admin(
        HELPER_INSTALL_SCRIPT,
        &[
            OsStr::new(&uid_arg),
            bundled.as_os_str(),
            OsStr::new(&core_arg),
            OsStr::new(PRIVILEGED_ROOT),
            OsStr::new(&core_name),
            OsStr::new(HELPER_LABEL),
            plist.as_os_str(),
            OsStr::new(&body),
        ],
    )?;

    // Belt and braces: never talk to a helper running a core we cannot
    // vouch for.
    if !installed_core_is_trusted(&core, &expected) {
        return Err("The Zeytun helper's core failed verification after install".to_string());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !crate::adapters::helper_client::probe(&helper_socket_path()) {
        if std::time::Instant::now() >= deadline {
            return Err("The Zeytun helper was installed but did not start".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(())
}

/// Whether a helper plist for this build is present (installed, maybe stale).
#[cfg(target_os = "macos")]
pub fn helper_installed() -> bool {
    helper_plist_path().exists()
}

/// Remove the helper and its root-owned files (one admin prompt).
#[cfg(target_os = "macos")]
pub fn uninstall_helper() -> Result<(), String> {
    use std::ffi::OsStr;
    let plist = helper_plist_path();
    run_as_admin(
        HELPER_UNINSTALL_SCRIPT,
        &[
            OsStr::new(HELPER_LABEL),
            plist.as_os_str(),
            OsStr::new(PRIVILEGED_ROOT),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new() -> Self {
            let dir = std::env::temp_dir()
                .join(format!("zeytun-privileged-core-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // SHA-256("abc"), FIPS 180-2 test vector.
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn sha256_matches_known_vector() {
        let dir = ScratchDir::new();
        let path = dir.path().join("core");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(sha256_file(&path).unwrap(), ABC_SHA256);
    }

    #[test]
    fn verify_sha256_rejects_tampered_binary() {
        let dir = ScratchDir::new();
        let bundled = dir.path().join("bundled");
        let planted = dir.path().join("planted");
        fs::write(&bundled, b"real core").unwrap();
        fs::write(&planted, b"real core + payload").unwrap();

        let expected = sha256_file(&bundled).unwrap();
        assert!(verify_sha256(&bundled, &expected).is_ok());
        assert!(verify_sha256(&bundled, &expected.to_uppercase()).is_ok());
        let err = verify_sha256(&planted, &expected).unwrap_err();
        assert!(err.contains("mismatch"), "{err}");
    }

    #[test]
    fn verify_sha256_errors_on_missing_file() {
        let dir = ScratchDir::new();
        assert!(verify_sha256(&dir.path().join("missing"), ABC_SHA256).is_err());
    }

    #[test]
    fn expected_hash_prefers_embedded_value() {
        let dir = ScratchDir::new();
        let bundled = dir.path().join("core");
        fs::write(&bundled, b"abc").unwrap();
        let expected = expected_core_sha256(&bundled).unwrap();
        match EMBEDDED_CORE_SHA256 {
            // The on-disk file must not be able to change the expected hash.
            Some(embedded) => assert_eq!(expected, embedded.to_ascii_lowercase()),
            None => assert_eq!(expected, ABC_SHA256),
        }
    }

    #[cfg(unix)]
    #[test]
    fn keeps_files_the_user_owns() {
        let dir = ScratchDir::new();
        let cache = dir.path().join("cache.db");
        fs::write(&cache, b"db").unwrap();
        assert!(remove_foreign_owned_files(dir.path()).is_empty());
        assert!(cache.exists());
        assert!(remove_foreign_owned_files(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn trusted_root_file_rule() {
        assert!(is_trusted_root_file(0, 0o104755, true));
        assert!(is_trusted_root_file(0, 0o100600, false));
        // Not root-owned.
        assert!(!is_trusted_root_file(501, 0o104755, true));
        // Group- or world-writable.
        assert!(!is_trusted_root_file(0, 0o104775, true));
        assert!(!is_trusted_root_file(0, 0o104757, true));
        // setuid required but missing.
        assert!(!is_trusted_root_file(0, 0o100755, true));
    }

    #[cfg(unix)]
    #[test]
    fn user_owned_core_is_never_trusted() {
        let dir = ScratchDir::new();
        let core = dir.path().join("zeytun-core");
        fs::write(&core, b"abc").unwrap();
        // Right bytes, wrong owner: a planted copy in a user directory must
        // not pass even when its hash matches.
        assert!(!installed_core_is_trusted(&core, ABC_SHA256));
        assert!(!installed_core_is_trusted(
            &dir.path().join("missing"),
            ABC_SHA256
        ));
    }

    #[cfg(unix)]
    #[test]
    fn removes_only_setuid_core_leftovers() {
        use std::os::unix::fs::PermissionsExt;
        let dir = ScratchDir::new();
        let stale = dir.path().join("zeytun-core-0.0.9");
        let current = dir.path().join("zeytun-core-0.1.0");
        let other = dir.path().join("helper");
        for path in [&stale, &current, &other] {
            fs::write(path, b"bin").unwrap();
        }
        fs::set_permissions(&stale, fs::Permissions::from_mode(0o4755)).unwrap();
        fs::set_permissions(&current, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&other, fs::Permissions::from_mode(0o4755)).unwrap();

        let removed = remove_stale_setuid_cores(dir.path());
        assert_eq!(removed, vec![stale.clone()]);
        assert!(!stale.exists());
        assert!(current.exists());
        assert!(other.exists());
    }
}
