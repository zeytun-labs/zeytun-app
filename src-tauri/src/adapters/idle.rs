//! How long nobody has touched the keyboard or mouse. No permission needed.

/// Seconds since the last input, or `None` when the system can't tell.
pub fn idle_seconds() -> Option<u64> {
    imp::idle_seconds()
}

#[cfg(target_os = "macos")]
mod imp {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
    }
    /// Real devices only, not events made by programs.
    const HID_SYSTEM_STATE: i32 = 1;
    const ANY_INPUT: u32 = !0;

    pub fn idle_seconds() -> Option<u64> {
        // SAFETY: takes two plain numbers and only reads system state.
        let seconds =
            unsafe { CGEventSourceSecondsSinceLastEventType(HID_SYSTEM_STATE, ANY_INPUT) };
        (seconds.is_finite() && seconds >= 0.0).then_some(seconds as u64)
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    pub fn idle_seconds() -> Option<u64> {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a valid, correctly sized struct for the call.
        unsafe {
            GetLastInputInfo(&mut info)
                .as_bool()
                // Both wrap every 49 days, together.
                .then(|| u64::from(GetTickCount().wrapping_sub(info.dwTime)) / 1000)
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::process::Command;

    /// Wayland lets no app ask for this directly. GNOME answers over D-Bus;
    /// elsewhere the session says since when it has been idle.
    pub fn idle_seconds() -> Option<u64> {
        gnome().or_else(session)
    }

    fn run(program: &str, args: &[&str]) -> Option<String> {
        let output = Command::new(program).args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn gnome() -> Option<u64> {
        super::parse_gnome(&run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.gnome.Mutter.IdleMonitor",
                "--object-path",
                "/org/gnome/Mutter/IdleMonitor/Core",
                "--method",
                "org.gnome.Mutter.IdleMonitor.GetIdletime",
            ],
        )?)
    }

    fn session() -> Option<u64> {
        let id = std::env::var("XDG_SESSION_ID").ok()?;
        let text = run(
            "loginctl",
            &["show-session", &id, "-p", "IdleHint", "-p", "IdleSinceHint"],
        )?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        super::parse_session(&text, now.as_secs())
    }
}

/// "(uint64 5230,)", in milliseconds.
#[cfg(any(target_os = "linux", test))]
fn parse_gnome(text: &str) -> Option<u64> {
    let number = text.trim().strip_prefix("(uint64 ")?.strip_suffix(",)")?;
    Some(number.parse::<u64>().ok()? / 1000)
}

/// "IdleHint=yes" and "IdleSinceHint=<microseconds since 1970>", one per line.
#[cfg(any(target_os = "linux", test))]
fn parse_session(text: &str, now: u64) -> Option<u64> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
    };
    match value("IdleHint")? {
        "yes" => {
            let since = value("IdleSinceHint")?.parse::<u64>().ok()? / 1_000_000;
            Some(now.saturating_sub(since))
        }
        _ => Some(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_linux_desktops_answer() {
        assert_eq!(parse_gnome("(uint64 5230,)\n"), Some(5));
        assert_eq!(parse_gnome("Error: no such name"), None);
        assert_eq!(
            parse_session("IdleHint=yes\nIdleSinceHint=1000000000\n", 1600),
            Some(600)
        );
        assert_eq!(
            parse_session("IdleHint=no\nIdleSinceHint=0\n", 1600),
            Some(0)
        );
        assert_eq!(parse_session("", 1600), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_computer_can_tell() {
        assert!(idle_seconds().is_some());
    }
}
