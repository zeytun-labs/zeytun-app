//! Installed Linux apps, read from freedesktop `.desktop` entries, so Activity
//! and Rules can show "Firefox" with its icon instead of a bare binary name.
//! Covers system and user dirs plus Flatpak and Snap exports.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    pub name: String,
    pub icon: Option<String>,
    /// Program the entry starts, as written (`TryExec` or the first word of `Exec`).
    pub exec: Option<String>,
    pub wm_class: Option<String>,
    pub desktop_path: PathBuf,
}

fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) => dirs.push(PathBuf::from(dir)),
        None => dirs.extend(home.as_ref().map(|h| h.join(".local/share"))),
    }
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(system.split(':').map(PathBuf::from));
    dirs.extend(home.map(|h| h.join(".local/share/flatpak/exports/share")));
    dirs.push("/var/lib/flatpak/exports/share".into());
    dirs.push("/var/lib/snapd/desktop".into());
    dirs.dedup();
    dirs
}

/// Every app entry, read once per run (first entry for a desktop id wins,
/// so a user's own override hides the system one, as the spec says).
pub fn apps() -> &'static [DesktopApp] {
    static APPS: OnceLock<Vec<DesktopApp>> = OnceLock::new();
    APPS.get_or_init(|| {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for dir in data_dirs() {
            collect(&dir.join("applications"), 0, &mut seen, &mut out);
        }
        out
    })
}

fn collect(
    dir: &Path,
    depth: u32,
    seen: &mut std::collections::HashSet<String>,
    out: &mut Vec<DesktopApp>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && depth < 2 {
            collect(&path, depth + 1, seen, out);
        } else if path.extension().is_some_and(|e| e == "desktop") {
            let id = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !seen.insert(id) {
                continue;
            }
            if let Some(app) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| parse_desktop_entry(&text, &path))
            {
                out.push(app);
            }
        }
    }
}

/// Reads the `[Desktop Entry]` group of an application entry.
pub(crate) fn parse_desktop_entry(text: &str, path: &Path) -> Option<DesktopApp> {
    let mut in_entry = false;
    let (mut name, mut icon, mut exec, mut try_exec, mut wm_class) = (None, None, None, None, None);
    let mut is_app = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        let value = value.trim().to_string();
        match key.trim() {
            "Type" => is_app = value == "Application",
            "Name" => name = Some(value),
            "Icon" => icon = Some(value),
            "Exec" => exec = Some(value),
            "TryExec" => try_exec = Some(value),
            "StartupWMClass" => wm_class = Some(value),
            "Hidden" if value == "true" => return None,
            _ => {}
        }
    }
    if !is_app {
        return None;
    }
    Some(DesktopApp {
        name: name.filter(|n| !n.is_empty())?,
        icon: icon.filter(|i| !i.is_empty()),
        exec: try_exec.or_else(|| exec.as_deref().and_then(exec_program)),
        wm_class,
        desktop_path: path.to_path_buf(),
    })
}

/// Splits an `Exec` line into words, honouring the spec's double quotes and
/// backslash escapes inside them.
pub(crate) fn exec_words(exec: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut escaped, mut started) =
        (Vec::new(), String::new(), false, false, false);
    for c in exec.chars() {
        match c {
            _ if escaped => {
                word.push(c);
                escaped = false;
            }
            '\\' if quoted => escaped = true,
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words
}

/// First real word of an `Exec` line: skips `env VAR=x` and field codes.
pub(crate) fn exec_program(exec: &str) -> Option<String> {
    let words = exec_words(exec);
    let mut words = words.into_iter();
    let mut word = words.next()?;
    if Path::new(&word).file_name().is_some_and(|n| n == "env") {
        word = loop {
            let next = words.next()?;
            match next.as_str() {
                // `env -u NAME` and `env -C DIR` take a value.
                "-u" | "--unset" | "-C" | "--chdir" => {
                    words.next()?;
                }
                w if w.starts_with('-') || w.contains('=') => {}
                _ => break next,
            }
        };
    }
    (!word.starts_with('%')).then_some(word)
}

fn base_name(value: &str) -> String {
    let name = Path::new(value)
        .file_name()
        .map_or(value.into(), |n| n.to_string_lossy().into_owned());
    name.to_lowercase()
}

/// Finds the app for a process name (`firefox`) or path
/// (`/opt/google/chrome/chrome`). Matches, best first: the program the entry
/// runs, its desktop id or window class, then a program in the same folder
/// (Chrome's entry runs a `google-chrome` wrapper beside the `chrome` binary).
pub fn find(value: &str) -> Option<&'static DesktopApp> {
    find_in(value, apps())
}

pub(crate) fn find_in<'a>(value: &str, apps: &'a [DesktopApp]) -> Option<&'a DesktopApp> {
    let want = base_name(value);
    if want.is_empty() {
        return None;
    }
    let exec_matches =
        |app: &&DesktopApp| app.exec.as_deref().is_some_and(|e| base_name(e) == want);
    let id_matches = |app: &&DesktopApp| {
        let stem = app
            .desktop_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        stem == want
            || stem.rsplit('.').next() == Some(want.as_str())
            || app
                .wm_class
                .as_deref()
                .is_some_and(|c| c.to_lowercase() == want)
    };
    let same_folder = |app: &&DesktopApp| {
        let process_dir = Path::new(value).parent().filter(|p| p.is_absolute())?;
        let program = which(app.exec.as_deref()?)?;
        let program = std::fs::canonicalize(&program).unwrap_or(program);
        (program.parent()? == process_dir).then_some(())
    };
    apps.iter()
        .find(exec_matches)
        .or_else(|| apps.iter().find(id_matches))
        .or_else(|| apps.iter().find(|app| same_folder(app).is_some()))
}

fn which(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program));
    }
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join(program))
        .find(|path| path.is_file())
}

/// The icon file for an entry's `Icon=` value, from the hicolor theme every
/// app installs into, or `pixmaps`. Prefers scalable art, then large PNGs.
pub fn icon_file(icon: &str) -> Option<PathBuf> {
    let path = Path::new(icon);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_path_buf());
    }
    const SIZES: [&str; 7] = [
        "scalable", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32",
    ];
    let dirs = data_dirs();
    for theme_dir in dirs.iter().map(|d| d.join("icons/hicolor")) {
        for size in SIZES {
            for ext in ["svg", "png"] {
                let file = theme_dir
                    .join(size)
                    .join("apps")
                    .join(format!("{icon}.{ext}"));
                if file.is_file() {
                    return Some(file);
                }
            }
        }
    }
    dirs.iter()
        .map(|d| d.join("pixmaps"))
        .chain([PathBuf::from("/usr/share/pixmaps")])
        .flat_map(|dir| ["png", "svg", "xpm"].map(|ext| dir.join(format!("{icon}.{ext}"))))
        .find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, exec: &str, wm: Option<&str>) -> DesktopApp {
        DesktopApp {
            name: id.into(),
            icon: None,
            exec: Some(exec.into()),
            wm_class: wm.map(Into::into),
            desktop_path: PathBuf::from(format!("/usr/share/applications/{id}.desktop")),
        }
    }

    #[test]
    fn parses_only_the_desktop_entry_group() {
        let text =
            "[Desktop Entry]\nType=Application\nName=Firefox\nName[fa]=فایرفاکس\nIcon=firefox\n\
            Exec=env MOZ_ENABLE_WAYLAND=1 /usr/lib/firefox/firefox %u\nStartupWMClass=firefox\n\
            [Desktop Action new-window]\nName=New Window\nExec=firefox --new-window\n";
        let app = parse_desktop_entry(text, Path::new("/x/firefox.desktop")).unwrap();
        assert_eq!(app.name, "Firefox");
        assert_eq!(app.icon.as_deref(), Some("firefox"));
        assert_eq!(app.exec.as_deref(), Some("/usr/lib/firefox/firefox"));
        assert!(parse_desktop_entry(
            "[Desktop Entry]\nType=Link\nName=Docs\n",
            Path::new("/x.desktop")
        )
        .is_none());
        assert!(parse_desktop_entry(
            "[Desktop Entry]\nType=Application\nName=A\nHidden=true\n",
            Path::new("/x.desktop")
        )
        .is_none());
    }

    #[test]
    fn exec_skips_env_and_field_codes() {
        assert_eq!(
            exec_program("\"/opt/My App/app\" %F").as_deref(),
            Some("/opt/My App/app")
        );
        assert_eq!(
            exec_program("env -u X FOO=1 telegram-desktop -- %u").as_deref(),
            Some("telegram-desktop")
        );
        assert_eq!(exec_program("%U"), None);
    }

    #[test]
    fn finds_apps_by_program_id_or_window_class() {
        let apps = [
            app(
                "org.telegram.desktop",
                "telegram-desktop",
                Some("TelegramDesktop"),
            ),
            app("code", "/usr/share/code/code", None),
            app("org.gnome.Nautilus", "nautilus", None),
            app(
                "google-chrome",
                "/usr/bin/google-chrome-stable",
                Some("Google-chrome"),
            ),
        ];
        assert_eq!(
            find_in("telegram-desktop", &apps).unwrap().name,
            "org.telegram.desktop"
        );
        assert_eq!(find_in("/usr/share/code/code", &apps).unwrap().name, "code");
        assert_eq!(
            find_in("Nautilus", &apps).unwrap().name,
            "org.gnome.Nautilus"
        );
        assert_eq!(
            find_in("google-chrome", &apps).unwrap().name,
            "google-chrome"
        );
        assert!(find_in("sshd", &apps).is_none());
        assert!(find_in("", &apps).is_none());
    }
}
