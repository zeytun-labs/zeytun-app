//! Turns the OS proxy back off if Zeytun dies without cleaning up.
//!
//! A system proxy left pointing at a dead local port breaks the user's whole
//! network. Graceful exits and panics already disable it, and the next launch
//! clears a stale ownership marker, but a SIGKILL, a native crash, or a
//! force-quit from Activity Monitor runs none of that code. So when Zeytun
//! first enables the proxy it starts this watchdog: the same binary, launched
//! with `--proxy-watchdog <pid> <state-dir>`, that waits for the app to exit
//! and then runs the normal `disable()`. That call is a no-op when the app
//! already cleaned up, because the ownership marker is gone by then.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::adapters::system_proxy::SystemProxyManager;

const ARG: &str = "--proxy-watchdog";

static STARTED: AtomicBool = AtomicBool::new(false);

/// Run the watchdog if this process was launched as one. Call first thing in
/// `main()`; returns `true` when the caller should exit right after.
pub fn run_from_args() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(ARG.as_ref()) {
        return false;
    }
    let pid = args.next().and_then(|p| p.to_str()?.parse::<u32>().ok());
    let dir = args.next().map(PathBuf::from);
    if let (Some(pid), Some(dir)) = (pid, dir) {
        wait_for_exit(pid);
        SystemProxyManager::set_state_dir(&dir);
        let _ = SystemProxyManager.disable();
    }
    true
}

/// Start the watchdog for this app process (once). Best effort: if it can't
/// be spawned, the next launch still cleans up through the marker.
pub fn ensure_started(state_dir: &Path) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        STARTED.store(false, Ordering::SeqCst);
        return;
    };
    let mut command = std::process::Command::new(exe);
    command
        .arg(ARG)
        .arg(std::process::id().to_string())
        .arg(state_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    detach(&mut command);
    if command.spawn().is_err() {
        STARTED.store(false, Ordering::SeqCst);
    }
}

#[cfg(unix)]
fn detach(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // Own process group: a Ctrl+C or group kill aimed at the app (e.g.
    // `tauri dev`) must not take the watchdog down with it.
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut std::process::Command) {}

/// Block until process `pid` has exited.
#[cfg(unix)]
fn wait_for_exit(pid: u32) {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return;
    };
    // Not our child once reparented, so poll. `kill(pid, 0)` only checks
    // existence; EPERM still means "alive".
    loop {
        // SAFETY: signal 0 performs error checking only and sends nothing.
        let alive = unsafe { libc::kill(pid, 0) } == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        if !alive {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(windows)]
fn wait_for_exit(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
    };
    // SAFETY: plain Win32 calls; the handle is closed before returning.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn wait_for_exit(_pid: u32) {}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn wait_for_exit_returns_once_the_process_is_gone() {
        let mut child = std::process::Command::new("sleep")
            .arg("0.2")
            .spawn()
            .unwrap();
        let pid = child.id();
        let _ = child.wait();
        let start = std::time::Instant::now();
        wait_for_exit(pid);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }
}
