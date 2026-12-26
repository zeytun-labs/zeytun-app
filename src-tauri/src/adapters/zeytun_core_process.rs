// src-tauri/src/adapters/zeytun_core_process.rs
//
// Three-Tier Defense against orphaned/zombie `zeytun-core` processes:
//
//   Tier 1 — Pre-flight cleanup (sysinfo): before spawning, scan the process
//            table and SIGKILL any stray `zeytun-core` left over from a prior
//            crash / force-quit. Guarantees a clean slate.
//
//   Tier 2 — Graceful shutdown (Drop + explicit stop): the `Child` handle lives
//            in this manager (held in Tauri managed state). `stop()` and the
//            `Drop` impl both `kill()` + `wait()` the core AND the watchdog on a
//            normal shutdown / RunEvent::Exit.
//
//   Tier 3 — Watchdog (force-quit / crash): right after a successful spawn we
//            launch a detached `sh` watchdog that polls the parent (app) PID and
//            `kill -9`s the core the instant the parent dies abruptly — the case
//            Drop can never catch (SIGKILL / Force Quit).

use std::{
    collections::VecDeque,
    io::{BufRead, Read},
    path::Path,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use sysinfo::{ProcessesToUpdate, System};

/// The exact process name we hunt for in Tier 1. Matches the on-disk binary
/// name resolved in `manager.rs`.
const CORE_PROCESS_NAME: &str = if cfg!(target_os = "windows") {
    "zeytun-core.exe"
} else {
    "zeytun-core"
};

#[cfg(target_os = "windows")]
struct JobWrapper(windows::Win32::Foundation::HANDLE);

#[cfg(target_os = "windows")]
unsafe impl Send for JobWrapper {}

#[cfg(target_os = "windows")]
unsafe impl Sync for JobWrapper {}

#[cfg(target_os = "windows")]
impl Drop for JobWrapper {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct ZeytunCoreProcessManager {
    child: Mutex<Option<Child>>,
    /// Tier 3: handle to the detached `sh` watchdog guarding the current core (Unix).
    watchdog: Mutex<Option<Child>>,
    #[cfg(target_os = "windows")]
    job: Mutex<Option<JobWrapper>>,
    /// Unprivileged core (app data). Runs every non-TUN session and every
    /// `check`; never setuid.
    binary_path: PathBuf,
    /// macOS: session with the privileged helper, which runs the root core.
    #[cfg(target_os = "macos")]
    helper: crate::adapters::helper_client::HelperSession,
    /// macOS: the current core runs inside the helper, not as our child.
    #[cfg(target_os = "macos")]
    via_helper: std::sync::atomic::AtomicBool,
    /// Last lines the running core printed, so an exit after spawn can say why.
    recent_output: Arc<Mutex<VecDeque<String>>>,
}

/// Lines of core output kept for error messages.
const RECENT_OUTPUT_LINES: usize = 8;

/// Capabilities the core needs for TUN + auto_route on Linux.
#[cfg(target_os = "linux")]
const LINUX_CORE_CAPS: &str = "cap_net_admin,cap_net_raw,cap_net_bind_service+ep";

/// True when the generated config declares a `tun` inbound. Parses JSON
/// rather than substring-matching so formatting changes cannot hide TUN.
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) fn config_uses_tun(config_path: &str) -> bool {
    std::fs::read_to_string(config_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .is_some_and(|config| inbounds_include_tun(&config))
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos", test))]
fn inbounds_include_tun(config: &serde_json::Value) -> bool {
    config
        .get("inbounds")
        .and_then(|inbounds| inbounds.as_array())
        .is_some_and(|inbounds| {
            inbounds
                .iter()
                .any(|inbound| inbound.get("type").and_then(|t| t.as_str()) == Some("tun"))
        })
}

#[cfg(target_os = "linux")]
fn linux_has_net_admin_cap(binary: &std::path::Path) -> bool {
    Command::new("getcap")
        .arg(binary)
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("cap_net_admin"))
}

/// TUN on Linux. File capabilities only work on a file no other user program
/// can change, so TUN never runs the app-data copy: the first TUN start asks
/// polkit once to copy the *bundled* core (read-only in an AppImage, root-owned
/// in a .deb) and its Cronet library into a root-owned versioned directory,
/// then grants only that copy the network capabilities. A user-writable
/// `libcronet.so` beside a capable binary would hand those capabilities to
/// any program the user runs.
#[cfg(target_os = "linux")]
pub(crate) mod linux_tun {
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const BASE: &str = if cfg!(debug_assertions) {
        "/opt/zeytun-dev"
    } else {
        "/opt/zeytun"
    };

    /// Root-owned directory for this app version's capable core.
    pub fn root() -> PathBuf {
        Path::new(BASE).join(format!("core-{}", env!("CARGO_PKG_VERSION")))
    }

    pub fn binary() -> PathBuf {
        root().join("zeytun-core")
    }

    fn root_only(path: &Path) -> bool {
        std::fs::symlink_metadata(path)
            .is_ok_and(|meta| meta.uid() == 0 && meta.mode() & 0o022 == 0 && !meta.is_symlink())
    }

    /// Ready when every path from `/opt` down is root-owned and not writable
    /// by others, the core carries the capabilities, and core and library
    /// match the bundle byte for byte.
    pub fn is_current() -> bool {
        let Some(source) = crate::adapters::privileged_core::bundled_core_source() else {
            return false;
        };
        let (root, core, lib) = (root(), binary(), root().join("libcronet.so"));
        let parents_ok = [Path::new(BASE), root.as_path(), core.as_path()]
            .into_iter()
            .all(root_only);
        let same = |installed: &Path, bundled: &Path| {
            crate::adapters::privileged_core::sha256_file(bundled)
                .and_then(|hash| crate::adapters::privileged_core::verify_sha256(installed, &hash))
                .is_ok()
        };
        let bundled_lib = source.with_file_name("libcronet.so");
        let lib_ok = !bundled_lib.is_file() || (root_only(&lib) && same(&lib, &bundled_lib));
        parents_ok && lib_ok && same(&core, source) && super::linux_has_net_admin_cap(&core)
    }

    /// Installed by root from the bundle, never from app data. `install`
    /// writes beside the target and renames, so a running core keeps its file.
    const SCRIPT: &str = r#"set -eu
dir=$1; core=$2; lib=$3; caps=$4
install -d -o root -g root -m 755 "${dir%/*}" "$dir"
install -o root -g root -m 755 "$core" "$dir/zeytun-core.new"
setcap "$caps" "$dir/zeytun-core.new"
mv -f "$dir/zeytun-core.new" "$dir/zeytun-core"
if [ -f "$lib" ]; then
  install -o root -g root -m 644 "$lib" "$dir/libcronet.so.new"
  mv -f "$dir/libcronet.so.new" "$dir/libcronet.so"
fi
for old in "${dir%/*}"/core-*; do
  [ "$old" = "$dir" ] || rm -rf -- "$old"
done"#;

    /// Returns the capable core, asking polkit to install it when needed.
    pub fn ensure() -> Result<PathBuf, String> {
        if is_current() {
            return Ok(binary());
        }
        let source = crate::adapters::privileged_core::bundled_core_source()
            .ok_or("TUN needs the core that ships with Zeytun, and it was not found.")?;
        let output = Command::new("pkexec")
            .args(["/bin/sh", "-c", SCRIPT, "zeytun-tun-setup"])
            .arg(root())
            .arg(source)
            .arg(source.with_file_name("libcronet.so"))
            .arg(super::LINUX_CORE_CAPS)
            .output()
            .map_err(|e| format!("TUN needs pkexec (polkit) to ask for permission: {e}"))?;
        // pkexec: 126 = the user dismissed the prompt, 127 = not authorized or no agent.
        match output.status.code() {
            Some(0) => {}
            Some(126) => return Err("Permission for TUN was cancelled.".into()),
            Some(127) => {
                return Err(
                    "TUN permission was refused, or no polkit agent is running to ask for it."
                        .into(),
                )
            }
            _ => {
                return Err(format!(
                    "TUN setup failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        if !is_current() {
            return Err(
                "TUN setup finished, but the installed core does not match Zeytun's.".into(),
            );
        }
        Ok(binary())
    }
}

/// How long to keep retrying a start that fails only because a previous root
/// core's sockets still hold our ports: 2*MSL on macOS (30s) plus margin.
/// Only reachable when the helper was removed while it ran the core; with the
/// helper, every session stays root and no port changes hands.
#[cfg(target_os = "macos")]
const PORT_RELEASE_WAIT: Duration = Duration::from_secs(35);
#[cfg(target_os = "macos")]
const PORT_RETRY_INTERVAL: Duration = Duration::from_secs(1);

#[cfg(any(target_os = "macos", test))]
fn is_port_in_use_error(error: &str) -> bool {
    error.contains("address already in use")
}

/// Re-run `attempt` while it fails with "address already in use", until it
/// succeeds, fails differently, or `budget` runs out. `first` is the result
/// of the attempt already made.
#[cfg(target_os = "macos")]
fn retry_while_port_in_use(
    first: Result<(), String>,
    budget: Duration,
    attempt: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    retry_while_port_in_use_every(first, budget, PORT_RETRY_INTERVAL, attempt)
}

#[cfg(any(target_os = "macos", test))]
fn retry_while_port_in_use_every(
    first: Result<(), String>,
    budget: Duration,
    interval: Duration,
    mut attempt: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + budget;
    let mut result = first;
    while let Err(error) = &result {
        if !is_port_in_use_error(error) || std::time::Instant::now() >= deadline {
            break;
        }
        thread::sleep(interval);
        result = attempt();
    }
    result
}

impl ZeytunCoreProcessManager {
    pub fn new(binary_path: PathBuf) -> Self {
        Self {
            child: Mutex::new(None),
            watchdog: Mutex::new(None),
            #[cfg(target_os = "windows")]
            job: Mutex::new(None),
            binary_path,
            #[cfg(target_os = "macos")]
            helper: crate::adapters::helper_client::HelperSession::new(
                crate::adapters::privileged_core::helper_socket_path(),
            ),
            #[cfg(target_os = "macos")]
            via_helper: std::sync::atomic::AtomicBool::new(false),
            recent_output: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// The core's last output lines, newest last, without terminal colors.
    pub fn recent_output(&self) -> String {
        #[cfg(target_os = "macos")]
        if self.uses_helper() {
            return self
                .helper
                .status()
                .map(|status| status.output.join("\n"))
                .unwrap_or_default();
        }
        self.recent_output
            .lock()
            .map(|lines| lines.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    }

    pub fn start(&self, config_path: &str) -> Result<(), String> {
        // Validate with the unprivileged core, on the user's own file, before
        // anything is elevated.
        self.check_config(config_path)?;
        self.ensure_setuid(config_path)?;
        #[cfg(target_os = "macos")]
        {
            let was_helper = self.uses_helper();
            if self.should_use_helper(config_path)? {
                return self.start_via_helper(config_path);
            }
            if was_helper {
                let _ = self.helper.stop();
                self.helper.disconnect();
                self.via_helper
                    .store(false, std::sync::atomic::Ordering::SeqCst);
            }
            let binary = self.binary_path.clone();
            let result = self.start_internal(&binary, config_path);
            // The helper was removed while its root core ran: that core's
            // sockets in TIME_WAIT block an unprivileged bind for up to 2*MSL,
            // since macOS won't share a port across users.
            if was_helper {
                return retry_while_port_in_use(result, PORT_RELEASE_WAIT, || {
                    self.start_internal(&binary, config_path)
                });
            }
            result
        }
        #[cfg(target_os = "linux")]
        {
            let binary = if config_uses_tun(config_path) {
                linux_tun::ensure()?
            } else {
                self.binary_path.clone()
            };
            self.start_internal(&binary, config_path)
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let binary = self.binary_path.clone();
            self.start_internal(&binary, config_path)
        }
    }

    #[cfg(target_os = "macos")]
    fn uses_helper(&self) -> bool {
        self.via_helper.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Once the helper is installed every session runs through it, TUN or
    /// not, so toggling TUN never moves the core between root and the user.
    /// Without it, plain sessions stay unprivileged and the first TUN start
    /// installs it (the only admin prompt).
    #[cfg(target_os = "macos")]
    fn should_use_helper(&self, config_path: &str) -> Result<bool, String> {
        if crate::adapters::privileged_core::helper_is_current() {
            return Ok(true);
        }
        if !config_uses_tun(config_path) {
            return Ok(false);
        }
        crate::adapters::privileged_core::install_helper()?;
        Ok(true)
    }

    #[cfg(target_os = "macos")]
    fn start_via_helper(&self, config_path: &str) -> Result<(), String> {
        self.stop_child();
        if let Ok(mut lines) = self.recent_output.lock() {
            lines.clear();
        }
        self.via_helper
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.helper.start(Path::new(config_path)).map(|_| ())
    }

    /// Ensure the core binary has sufficient permissions before spawning.
    /// On macOS: handled by `resolve_launch` (root-owned core, staged config).
    /// On Linux: grants file capabilities if TUN inbound is configured.
    /// On Windows: verifies process elevation if TUN inbound is configured.
    fn ensure_setuid(&self, config_path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let _ = config_path;
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            // TUN runs a separate root-owned copy; see `linux_tun`.
            let _ = config_path;
            Ok(())
        }
        #[cfg(target_os = "windows")]
        {
            if config_uses_tun(config_path) && !is_elevated() {
                return Err(
                    "TUN mode requires Administrator privileges on Windows. Please relaunch Zeytun as Administrator."
                        .to_string(),
                );
            }
            Ok(())
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            let _ = config_path;
            Ok(())
        }
    }

    fn start_internal(&self, binary: &Path, config_path: &str) -> Result<(), String> {
        // Always stop existing child first — never early-return while still running
        // (that skipped new config after retry_rulesets write).
        {
            let mut guard = self.child.lock().map_err(|e| e.to_string())?;
            if let Some(mut child) = guard.take() {
                self.stop_watchdog();
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        // ---- Tier 1: pre-flight cleanup ------------------------------------
        // Kill any orphaned cores from a previous run before spawning a new one.
        self.kill_orphaned_processes();

        // cwd = config dir so experimental.cache_file path "cache.db" lands next to config.
        let mut cmd = Command::new(binary);
        cmd.arg("run").arg("-c").arg(config_path);
        if let Some(dir) = std::path::Path::new(config_path).parent() {
            cmd.current_dir(dir);
        }
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to start zeytun-core: {e}"))?;

        thread::sleep(Duration::from_millis(250));

        let mut guard = self.child.lock().map_err(|e| e.to_string())?;

        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            let stdout = read_pipe(child.stdout.take());
            let stderr = read_pipe(child.stderr.take());
            let message = [stderr.trim(), stdout.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n");

            let final_message = message;

            return Err(format!(
                "zeytun-core exited during startup ({status}): {}",
                if final_message.is_empty() {
                    "no output".to_string()
                } else {
                    final_message
                }
            ));
        }

        if let Ok(mut lines) = self.recent_output.lock() {
            lines.clear();
        }
        drain_pipe(child.stdout.take(), Arc::clone(&self.recent_output));
        drain_pipe(child.stderr.take(), Arc::clone(&self.recent_output));

        // ---- Tier 3: launch the watchdog / job object ---------------------
        #[cfg(target_os = "windows")]
        {
            if let Ok(job_handle) = attach_to_job_object(&child) {
                if let Ok(mut jg) = self.job.lock() {
                    *jg = Some(JobWrapper(job_handle));
                }
            }
        }

        // Capture the child PID before moving the handle into managed state,
        // then guard it with a detached watchdog keyed to *this* app's PID.
        let child_pid = child.id();
        *guard = Some(child);
        drop(guard);
        self.spawn_watchdog(child_pid);

        Ok(())
    }

    /// Tier 1: SIGKILL every stray `zeytun-core` currently in the process table
    /// that matches this app's binary path (excluding this app itself).
    /// Best-effort — failures are non-fatal.
    fn kill_orphaned_processes(&self) {
        let self_pid = std::process::id();
        let expected_canonical = std::fs::canonicalize(&self.binary_path).ok();
        // A TUN session on Linux runs the root-owned copy instead.
        #[cfg(target_os = "linux")]
        let privileged_canonical = std::fs::canonicalize(linux_tun::binary()).ok();
        #[cfg(not(target_os = "linux"))]
        let privileged_canonical: Option<std::path::PathBuf> = None;
        let expected_name = self
            .binary_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(CORE_PROCESS_NAME);

        let mut system = System::new();
        system.refresh_processes(ProcessesToUpdate::All, true);

        for (pid, process) in system.processes() {
            // Never target ourselves.
            if pid.as_u32() == self_pid {
                continue;
            }

            // Only kill processes matching our binary path (canonicalized).
            // This prevents dev instances from killing a production core or vice-versa.
            let matches = if let (Some(expected), Some(proc_exe)) = (
                &expected_canonical,
                process.exe().and_then(|p| std::fs::canonicalize(p).ok()),
            ) {
                proc_exe == *expected || privileged_canonical.as_ref() == Some(&proc_exe)
            } else {
                let name_matches = process
                    .name()
                    .to_str()
                    .map(|n| {
                        n == CORE_PROCESS_NAME
                            || n == "zeytun-core"
                            || n == "zeytun-core.exe"
                            || n == expected_name
                    })
                    .unwrap_or(false);
                let exe_matches = process
                    .exe()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        n == CORE_PROCESS_NAME
                            || n == "zeytun-core"
                            || n == "zeytun-core.exe"
                            || n == expected_name
                    })
                    .unwrap_or(false);
                name_matches || exe_matches
            };

            if matches {
                let _ = process.kill();
            }
        }
    }

    /// Tier 3: spawn a detached `sh` watchdog that kills the core (`kill -9`) as
    /// soon as this app's PID disappears. Survives the app being SIGKILLed /
    /// Force-Quit because it is reparented to launchd. The old watchdog (if any)
    /// is reaped first so only one guards the live core.
    #[cfg(unix)]
    fn spawn_watchdog(&self, child_pid: u32) {
        let parent_pid = std::process::id();
        let watchdog_script = format!(
            "while kill -0 {parent_pid} 2>/dev/null; do sleep 1; done; kill -9 {child_pid}"
        );

        let spawned = Command::new("sh")
            .arg("-c")
            .arg(&watchdog_script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        if let Ok(watchdog) = spawned {
            if let Ok(mut guard) = self.watchdog.lock() {
                // Reap any previous watchdog before replacing it.
                if let Some(mut old) = guard.take() {
                    let _ = old.kill();
                    let _ = old.wait();
                }
                *guard = Some(watchdog);
            }
        }
    }

    #[cfg(not(unix))]
    fn spawn_watchdog(&self, _child_pid: u32) {
        // On Windows, Job Object with JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        // kernel-enforces child termination when this parent process dies.
    }

    /// Kill + reap the current watchdog (Tier 2 cleanup companion to `stop`).
    fn stop_watchdog(&self) {
        if let Ok(mut guard) = self.watchdog.lock() {
            if let Some(mut watchdog) = guard.take() {
                let _ = watchdog.kill();
                let _ = watchdog.wait();
            }
        }
    }

    pub fn stop(&self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        if self.uses_helper() {
            return self.helper.stop();
        }
        self.stop_child();
        Ok(())
    }

    /// Stop the unprivileged child core, if any.
    fn stop_child(&self) {
        // Tier 2: tear the watchdog down first so it can't `kill -9` a PID that
        // may be reused after we reap the core.
        self.stop_watchdog();

        #[cfg(target_os = "windows")]
        if let Ok(mut jg) = self.job.lock() {
            *jg = None;
        }

        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    pub fn reload(&self, config_path: &str) -> Result<(), String> {
        self.check_config(config_path)?;

        // The helper restages and restarts its root core from the config
        // content we send; an unprivileged core that must now run TUN has to
        // move into the helper. Neither needs a prompt once it is installed.
        #[cfg(target_os = "macos")]
        if self.uses_helper() || config_uses_tun(config_path) {
            return self.start(config_path);
        }

        let guard = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(child) = guard.as_ref() {
            let _pid = child.id();

            // Send SIGHUP to the core process
            #[cfg(unix)]
            {
                unsafe {
                    libc::kill(_pid as i32, libc::SIGHUP);
                }
            }
            #[cfg(windows)]
            {
                // Fallback to restart on Windows since SIGHUP is UNIX-only
                drop(guard);
                return self.restart(config_path);
            }
        }

        Ok(())
    }

    pub fn restart(&self, config_path: &str) -> Result<(), String> {
        self.stop()?;
        self.start(config_path)
    }

    pub fn is_running(&self) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        if self.uses_helper() {
            return self.helper.status().map(|status| status.running);
        }
        let mut guard = self.child.lock().map_err(|e| e.to_string())?;
        let Some(child) = guard.as_mut() else {
            return Ok(false);
        };

        match child.try_wait() {
            Ok(Some(_)) => {
                *guard = None;
                Ok(false)
            }
            Ok(None) => Ok(true),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn current_pid(&self) -> Result<Option<u32>, String> {
        #[cfg(target_os = "macos")]
        if self.uses_helper() {
            return self.helper.status().map(|status| status.pid);
        }
        let guard = self.child.lock().map_err(|e| e.to_string())?;
        Ok(guard.as_ref().map(|child| child.id()))
    }

    pub fn binary_path(&self) -> &Path {
        &self.binary_path
    }

    fn check_config(&self, config_path: &str) -> Result<(), String> {
        let output = Command::new(&self.binary_path)
            .arg("check")
            .arg("-c")
            .arg(config_path)
            .output()
            .map_err(|e| format!("Failed to check zeytun-core config: {e}"))?;

        if output.status.success() {
            return Ok(());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = [stderr.trim(), stdout.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n");

        Err(format!(
            "zeytun-core config check failed: {}",
            if message.is_empty() {
                output.status.to_string()
            } else {
                message
            }
        ))
    }
}

impl Drop for ZeytunCoreProcessManager {
    fn drop(&mut self) {
        // Tier 2: normal-shutdown safety net. Reap the watchdog first, then the
        // core, so no `kill -9` fires against a recycled PID.
        self.stop_watchdog();

        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn read_pipe<T: Read>(pipe: Option<T>) -> String {
    let Some(mut pipe) = pipe else {
        return String::new();
    };

    let mut output = String::new();
    let _ = pipe.read_to_string(&mut output);
    output
}

/// Keep reading so the core never blocks on a full pipe, remembering only the
/// last few lines for diagnostics.
fn drain_pipe<T>(pipe: Option<T>, recent: Arc<Mutex<VecDeque<String>>>)
where
    T: Read + Send + 'static,
{
    if let Some(pipe) = pipe {
        thread::spawn(move || {
            let mut reader = std::io::BufReader::new(pipe);
            let mut raw = Vec::new();
            loop {
                raw.clear();
                match reader.read_until(b'\n', &mut raw) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let line = strip_ansi(&String::from_utf8_lossy(&raw));
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if let Ok(mut lines) = recent.lock() {
                    if lines.len() == RECENT_OUTPUT_LINES {
                        lines.pop_front();
                    }
                    lines.push_back(line.to_string());
                }
            }
        });
    }
}

/// Remove terminal color sequences (`ESC [ ... m`) from core log lines.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn attach_to_job_object(child: &Child) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    unsafe {
        let job =
            CreateJobObjectW(None, None).map_err(|e| format!("CreateJobObjectW failed: {e}"))?;

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

        if let Err(e) = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) {
            let _ = CloseHandle(job);
            return Err(format!("SetInformationJobObject failed: {e}"));
        }

        let raw_handle = child.as_raw_handle();
        let target_handle = HANDLE(raw_handle as *mut _);

        if let Err(e) = AssignProcessToJobObject(job, target_handle) {
            let _ = CloseHandle(job);
            return Err(format!("AssignProcessToJobObject failed: {e}"));
        }

        Ok(job)
    }
}

#[cfg(target_os = "windows")]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_ok() {
            let mut elevation = TOKEN_ELEVATION::default();
            let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
            let res = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut _),
                size,
                &mut size,
            );
            let _ = CloseHandle(token);
            if res.is_ok() {
                return elevation.TokenIsElevated != 0;
            }
        }
        false
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_elevated() -> bool {
    true
}

/// Whether the system asks the user before `binary` can run TUN.
pub fn tun_needs_permission(binary: &std::path::Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = binary;
        !crate::adapters::privileged_core::helper_is_current()
    }
    #[cfg(target_os = "linux")]
    {
        let _ = binary;
        !linux_tun::is_current()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = binary;
        !is_elevated()
    }
}

#[cfg(target_os = "windows")]
pub fn relaunch_as_admin() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to get current executable path: {e}"))?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_string = args
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{}\"", a)
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let file_wide: Vec<u16> = current_exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let args_wide: Vec<u16> = std::ffi::OsStr::new(&args_string)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let verb_wide: Vec<u16> = std::ffi::OsStr::new("runas")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let cwd_wide: Option<Vec<u16>> = std::env::current_dir().ok().map(|cwd| {
        cwd.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    });

    unsafe {
        let h_instance = ShellExecuteW(
            None,
            PCWSTR(verb_wide.as_ptr()),
            PCWSTR(file_wide.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(args_wide.as_ptr())
            },
            cwd_wide
                .as_ref()
                .map(|d| PCWSTR(d.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            SW_SHOW,
        );

        let code = h_instance.0 as isize;
        if code > 32 {
            Ok(())
        } else if code == 5 || code == 1223 {
            Err("Administrator privileges request was cancelled by user.".to_string())
        } else {
            Err(format!("UAC elevation failed (error code {code})."))
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn relaunch_as_admin() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn port_retry_stops_on_success() {
        let mut calls = 0;
        let result = super::retry_while_port_in_use_every(
            Err("listen tcp 127.0.0.1:19999: bind: address already in use".into()),
            std::time::Duration::from_secs(5),
            std::time::Duration::ZERO,
            || {
                calls += 1;
                if calls < 3 {
                    Err("bind: address already in use".into())
                } else {
                    Ok(())
                }
            },
        );
        assert!(result.is_ok());
        assert_eq!(calls, 3);
    }

    #[test]
    fn port_retry_ignores_other_errors() {
        let mut calls = 0;
        let result = super::retry_while_port_in_use_every(
            Err("config invalid".into()),
            std::time::Duration::from_secs(5),
            std::time::Duration::ZERO,
            || {
                calls += 1;
                Ok(())
            },
        );
        assert_eq!(result.unwrap_err(), "config invalid");
        assert_eq!(calls, 0);
    }

    #[test]
    fn port_retry_gives_up_after_budget() {
        let result = super::retry_while_port_in_use_every(
            Err("bind: address already in use".into()),
            std::time::Duration::from_millis(30),
            std::time::Duration::from_millis(5),
            || Err("bind: address already in use".into()),
        );
        assert!(super::is_port_in_use_error(&result.unwrap_err()));
    }

    #[test]
    fn core_output_keeps_the_last_lines_without_colors() {
        let text = (0..12)
            .map(|i| format!("\u{1b}[31mFATAL\u{1b}[0m line {i}\n"))
            .collect::<String>();
        let recent = std::sync::Arc::new(std::sync::Mutex::new(Default::default()));
        super::drain_pipe(
            Some(std::io::Cursor::new(text.into_bytes())),
            recent.clone(),
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while recent.lock().unwrap().back().map(String::as_str) != Some("FATAL line 11") {
            assert!(std::time::Instant::now() < deadline, "drain did not finish");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let lines = recent.lock().unwrap();
        assert_eq!(lines.len(), super::RECENT_OUTPUT_LINES);
        assert_eq!(lines.front().map(String::as_str), Some("FATAL line 4"));
    }

    #[test]
    fn tun_detection_parses_inbounds_not_substrings() {
        use serde_json::json;
        assert!(super::inbounds_include_tun(
            &json!({"inbounds": [{"type": "mixed"}, {"type":"tun"}]})
        ));
        // A "tun" string elsewhere (e.g. an outbound tag) is not a TUN inbound.
        assert!(!super::inbounds_include_tun(
            &json!({"inbounds": [{"type": "mixed"}], "outbounds": [{"type": "tun"}]})
        ));
        assert!(!super::inbounds_include_tun(&json!({})));
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn test_is_elevated_callable() {
        // Function executes without panic and returns a boolean
        let _ = super::is_elevated();
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn test_job_object_kills_child_on_close() {
        use std::process::Command;
        use std::time::{Duration, Instant};
        use windows::Win32::Foundation::CloseHandle;

        let mut child = Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .spawn()
            .expect("spawn powershell");

        let job = match super::attach_to_job_object(&child) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("attach job object: {error}");
            }
        };

        // Closing the job object handle must trigger JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        // SAFETY: attach_to_job_object returned an owned, valid handle; close it once.
        let closed = unsafe { CloseHandle(job) };
        let deadline = Instant::now() + Duration::from_secs(5);
        let exited = loop {
            match child.try_wait() {
                Ok(Some(_)) => break Ok(true),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => break Ok(false),
                Err(error) => break Err(error),
            }
        };

        // Reap the child even when closing the job or observing termination fails.
        if !matches!(exited, Ok(true)) {
            let _ = child.kill();
        }
        let reaped = child.wait();
        closed.expect("close job object");
        reaped.expect("wait for child process");
        assert!(
            exited.expect("query child process"),
            "Job Object did not terminate the child within five seconds"
        );
    }
}
