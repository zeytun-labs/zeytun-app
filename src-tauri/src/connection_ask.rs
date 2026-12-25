//! Connection Ask: the queue of held connections waiting for the user, and
//! the popup window that shows them.
//!
//! The queue lives here, in Rust, not in the popup's page. macOS may kill the
//! WebView process of a hidden window, and Tauri then reloads the page; a
//! queue held in JavaScript was wiped by that while the window could still be
//! on screen (the "glow without a card" bug). Now Rust owns both the queue and
//! the window's visibility (shown exactly while the queue is non-empty), and
//! the page only renders what it pulls on mount and receives on every change.
//!
//! On macOS the popup is a non-activating `NSPanel`, so showing it or clicking
//! its buttons doesn't activate Zeytun and pull the main window to the front.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::core::dto::RuleType;
use crate::core::manager::connection_answers::{
    app_match, site_match, AddedRules, HeldConnection, Keep,
};

pub const WINDOW_LABEL: &str = "connection-ask";
/// Emitted with the whole queue (newest state) after every change.
pub const QUEUE_EVENT: &str = "connection-ask-queue";

const DEFAULT_TIMEOUT_MS: u64 = 60_000;
/// Keep the window up this long after the queue empties so the card's leave
/// transition can play (longer than `LEAVE_MS` in the page).
const HIDE_DELAY: Duration = Duration::from_millis(200);
/// How long the "rule added" message with its Undo stays.
const ANSWER_SHOWN: Duration = Duration::from_secs(7);
/// The card plus room for its shadow on every side.
const WIDTH: f64 = 468.0;
const HEIGHT: f64 = 500.0;

/// One held connection, as the dialog renders it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PendingAsk {
    pub id: String,
    pub process_name: String,
    pub process_path: String,
    pub process_bundle: Option<String>,
    pub dest_host: String,
    pub dest_port: String,
    /// Only known when the app connected to an address itself.
    pub dest_ip: Option<String>,
    pub group_key: Option<String>,
    pub timeout_ms: u64,
    pub expires_at_ms: u64,
}

impl PendingAsk {
    /// Build from a core `CONNECTION_ASK` event. `None` without an id.
    pub fn from_event(
        event_id: &str,
        attrs: &HashMap<String, String>,
        now_ms: u64,
    ) -> Option<Self> {
        let get = |key: &str| attrs.get(key).filter(|v| !v.is_empty()).cloned();
        let id = get("id").or_else(|| Some(event_id.to_string()).filter(|v| !v.is_empty()))?;
        // A missing, zero, or garbage timeout would expire the ask instantly.
        let timeout_ms = get("timeout_ms")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_TIMEOUT_MS);
        Some(Self {
            id,
            process_name: get("process_name").unwrap_or_else(|| "Unknown".into()),
            process_path: get("process_path").unwrap_or_default(),
            process_bundle: get("process_bundle"),
            dest_host: get("dest_host").or_else(|| get("dest")).unwrap_or_default(),
            dest_port: get("dest_port").unwrap_or_default(),
            dest_ip: get("dest")
                .and_then(|dest| dest.parse::<std::net::SocketAddr>().ok())
                .map(|dest| dest.ip().to_string()),
            group_key: get("group_key"),
            timeout_ms,
            expires_at_ms: now_ms + timeout_ms,
        })
    }
}

impl PendingAsk {
    /// What makes two requests come from the same app.
    pub fn app(&self) -> &str {
        match &self.process_bundle {
            Some(bundle) => bundle,
            None if self.process_path.is_empty() => &self.process_name,
            None => &self.process_path,
        }
    }

    pub fn held(&self) -> HeldConnection {
        HeldConnection {
            id: self.id.clone(),
            group_key: self.group_key.clone(),
        }
    }
}

/// What the user chose.
#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    /// See [`PendingAsk::app`].
    pub apps: Vec<String>,
    /// Only this website, instead of everything the app does.
    pub site: Option<String>,
    /// A group or server tag, `direct` or `block`.
    pub to: String,
    pub keep: Keep,
}

impl Answer {
    /// The rules that say the same as this answer.
    pub fn matches(&self, asks: &[PendingAsk]) -> Vec<(RuleType, String)> {
        if let Some(site) = &self.site {
            return vec![site_match(site)];
        }
        let mut matches = Vec::new();
        for ask in asks.iter().filter(|ask| !ask.process_path.is_empty()) {
            let found = app_match(&ask.process_path, ask.process_bundle.as_deref());
            if !matches.contains(&found) {
                matches.push(found);
            }
        }
        matches
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnsweredApp {
    pub name: String,
    pub path: String,
}

/// The message after an answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answered {
    pub apps: Vec<AnsweredApp>,
    pub site: Option<String>,
    pub to: String,
    pub keep: Keep,
    pub can_undo: bool,
    #[serde(skip)]
    number: u64,
    #[serde(skip)]
    added: AddedRules,
}

/// Everything the page shows: pending asks (oldest first) and the last answer.
#[derive(Debug, Clone, Default, Serialize)]
pub struct AskState {
    pub asks: Vec<PendingAsk>,
    pub answered: Option<Answered>,
    #[serde(skip)]
    answers: u64,
}

#[derive(Debug, Default)]
pub struct AskQueue {
    state: Mutex<AskState>,
}

impl AskQueue {
    fn with_state<R>(&self, f: impl FnOnce(&mut AskState) -> R) -> R {
        f(&mut self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    fn with<R>(&self, f: impl FnOnce(&mut Vec<PendingAsk>) -> R) -> R {
        self.with_state(|state| f(&mut state.asks))
    }

    /// The asks this answer is about.
    pub fn matching(&self, answer: &Answer) -> Vec<PendingAsk> {
        let mut asks = self.with(|items| items.clone());
        asks.retain(|ask| match &answer.site {
            // The rule for a website counts for every app.
            Some(site) => ask.dest_host == *site,
            None => answer.apps.iter().any(|app| app == ask.app()),
        });
        asks
    }

    /// These were answered: drop them and remember what to say about it.
    pub fn answered(&self, answer: &Answer, asks: &[PendingAsk], added: AddedRules) {
        self.with_state(|state| {
            state
                .asks
                .retain(|q| !asks.iter().any(|ask| ask.id == q.id));
            let mut apps: Vec<AnsweredApp> = Vec::new();
            for ask in asks {
                let app = AnsweredApp {
                    name: ask.process_name.clone(),
                    path: ask.process_path.clone(),
                };
                if !apps.iter().any(|a| a.name == app.name) {
                    apps.push(app);
                }
            }
            state.answers += 1;
            state.answered = Some(Answered {
                apps,
                site: answer.site.clone(),
                to: answer.to.clone(),
                keep: answer.keep,
                can_undo: !added.is_empty(),
                number: state.answers,
                added,
            });
        });
    }

    /// The message on screen, and what its Undo takes back.
    pub fn answer_shown(&self) -> Option<(u64, AddedRules)> {
        self.with_state(|state| {
            state
                .answered
                .as_ref()
                .map(|answered| (answered.number, answered.added.clone()))
        })
    }

    /// Take the message away, unless a newer one replaced it.
    pub fn drop_answer(&self, number: u64) -> bool {
        self.with_state(|state| {
            let current = state.answered.as_ref().is_some_and(|a| a.number == number);
            if current {
                state.answered = None;
            }
            current
        })
    }

    /// Add an ask. A new ask for the same group replaces the stale one (the
    /// core re-asks with a fresh id after a reload). Returns `true` if changed.
    pub fn push(&self, ask: PendingAsk) -> bool {
        self.with(|items| {
            if items.iter().any(|q| q.id == ask.id) {
                return false;
            }
            if let Some(key) = &ask.group_key {
                if let Some(slot) = items.iter_mut().find(|q| q.group_key.as_ref() == Some(key)) {
                    *slot = ask;
                    return true;
                }
            }
            items.push(ask);
            true
        })
    }

    /// Drop everything (the core restarted, so every pending id is dead).
    pub fn clear(&self) -> bool {
        self.with(|items| {
            let had = !items.is_empty();
            items.clear();
            had
        })
    }

    /// Drop asks whose timeout passed (the core already applied its default).
    pub fn expire(&self, now_ms: u64) -> bool {
        self.with(|items| {
            let before = items.len();
            items.retain(|q| q.expires_at_ms > now_ms);
            items.len() != before
        })
    }

    pub fn snapshot(&self) -> AskState {
        self.with_state(|state| state.clone())
    }

    /// Nothing left to show.
    pub fn is_empty(&self) -> bool {
        self.with_state(|state| state.asks.is_empty() && state.answered.is_none())
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Feed one core notification through the queue. Called by the daemon for
/// every core event, before it is broadcast to the windows.
pub fn on_core_event(
    app: &AppHandle,
    event_id: &str,
    scope: i32,
    code: &str,
    attrs: &HashMap<String, String>,
) {
    let Some(queue) = app.try_state::<AskQueue>() else {
        return;
    };
    let changed = match code {
        // A (re)started core has a new router: no old id can be decided.
        "SERVICE_STARTED" | "SERVICE_STARTING" => queue.clear(),
        _ if code == "CONNECTION_ASK" || scope == 5 => {
            PendingAsk::from_event(event_id, attrs, now_ms()).is_some_and(|ask| queue.push(ask))
        }
        _ => false,
    };
    if changed {
        sync(app);
    }
}

/// The core left the running state: pending asks can't be decided anymore.
pub fn on_core_stopped(app: &AppHandle) {
    if app
        .try_state::<AskQueue>()
        .is_some_and(|queue| queue.clear())
    {
        sync(app);
    }
}

/// Take the "rule added" message away after a while.
pub fn forget_answer_later(app: &AppHandle) {
    let queue = app.state::<AskQueue>();
    let Some((number, _)) = queue.answer_shown() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(ANSWER_SHOWN).await;
        if app.state::<AskQueue>().drop_answer(number) {
            sync(&app);
        }
    });
}

/// Debug builds only: `kill -USR1 <pid>` queues a synthetic ask, so the
/// queue → window → page path can be exercised without a running core.
#[cfg(all(debug_assertions, unix))]
pub fn spawn_debug_trigger(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let Ok(mut usr1) = signal(SignalKind::user_defined1()) else {
            return;
        };
        let mut n = 0u32;
        while usr1.recv().await.is_some() {
            n += 1;
            let attrs = HashMap::from([
                ("process_name".to_string(), format!("Debug {}", n % 3)),
                ("process_path".to_string(), format!("/tmp/debug-{}", n % 3)),
                ("dest_host".to_string(), format!("debug-{n}.example.com")),
                ("dest_port".to_string(), "443".to_string()),
                ("timeout_ms".to_string(), "30000".to_string()),
            ]);
            on_core_event(&app, &format!("debug-ask-{n}"), 5, "CONNECTION_ASK", &attrs);
        }
    });
}

/// Expire timed-out asks once a second.
pub fn spawn_expiry(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if app
                .try_state::<AskQueue>()
                .is_some_and(|queue| queue.expire(now_ms()))
            {
                sync(&app);
            }
        }
    });
}

/// Publish the queue to the page and make the window match it: shown while
/// there is something to decide, hidden (after the leave transition) when not.
pub fn sync(app: &AppHandle) {
    let Some(queue) = app.try_state::<AskQueue>() else {
        return;
    };
    let _ = app.emit(QUEUE_EVENT, queue.snapshot());
    if queue.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(HIDE_DELAY).await;
            if app
                .try_state::<AskQueue>()
                .is_some_and(|queue| queue.is_empty())
            {
                if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
                    let _ = window.hide();
                }
            }
        });
    } else {
        present(app);
    }
}

/// Show the popup without activating the app (creating it if needed).
fn present(app: &AppHandle) {
    let window = match app.get_webview_window(WINDOW_LABEL) {
        Some(window) => window,
        None => match build_window(app) {
            Ok(window) => window,
            Err(error) => {
                crate::clog!("[connection-ask] failed to create window: {error:?}");
                return;
            }
        },
    };
    let _ = app.run_on_main_thread(move || {
        // Already on screen: leave it where the user may have put it, and don't
        // ask for the keyboard again with every change of the queue.
        if window.is_visible().unwrap_or(false) {
            return;
        }
        if let Err(error) = place(&window) {
            crate::clog!("[connection-ask] failed to place window: {error}");
        }
        #[cfg(target_os = "macos")]
        panel::present(&window);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

/// The monitor with the pointer.
fn pointer_monitor(window: &tauri::WebviewWindow) -> tauri::Result<Option<tauri::Monitor>> {
    let pointer = window.cursor_position()?;
    let primary = window.primary_monitor()?;
    // macOS reports the pointer scaled by the main monitor, but looks monitors
    // up in unscaled points.
    let scale = match &primary {
        Some(primary) if cfg!(target_os = "macos") => primary.scale_factor(),
        _ => 1.0,
    };
    let found = window.monitor_from_point(pointer.x / scale, pointer.y / scale)?;
    Ok(found.or(primary))
}

/// Where each system shows its own messages: top right on macOS, bottom right
/// on Windows. Linux desktops place windows themselves; ours starts centered.
fn place(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    if cfg!(target_os = "linux") {
        return window.center();
    }
    let Some(monitor) = pointer_monitor(window)? else {
        return Ok(());
    };
    let size = window
        .outer_size()?
        .to_logical::<f64>(window.scale_factor()?);
    let scale = monitor.scale_factor();
    let corner = corner(monitor.work_area(), scale, size, cfg!(windows));
    if cfg!(target_os = "macos") {
        // A physical position would be read with the scale of the monitor the
        // window was on before, not of the one it goes to.
        window.set_position(corner.to_logical::<f64>(scale))
    } else {
        window.set_position(corner)
    }
}

/// The right corner of `area` for a window of `size`, in the pixels of a
/// monitor with this scale.
fn corner(
    area: &tauri::PhysicalRect<i32, u32>,
    scale: f64,
    size: tauri::LogicalSize<f64>,
    at_bottom: bool,
) -> tauri::PhysicalPosition<i32> {
    let size = size.to_physical::<i32>(scale);
    let below = if at_bottom {
        area.size.height as i32 - size.height
    } else {
        0
    };
    tauri::PhysicalPosition::new(
        area.position.x + area.size.width as i32 - size.width,
        area.position.y + below,
    )
}

/// The page tells how tall its content is. The rest of a transparent window
/// would swallow clicks meant for what is behind it.
pub fn fit(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        if let Err(error) = resize(&window, height) {
            crate::clog!("[connection-ask] failed to resize window: {error}");
        }
    });
}

fn resize(window: &tauri::WebviewWindow, height: f64) -> tauri::Result<()> {
    if !height.is_finite() || height < 1.0 {
        return Ok(());
    }
    let position = window.outer_position()?;
    let before = window.outer_size()?.height as i32;
    let after = (height * window.scale_factor()?).round() as i32;
    if after == before {
        return Ok(());
    }
    window.set_size(tauri::LogicalSize::new(WIDTH, height))?;
    if cfg!(target_os = "linux") {
        return Ok(());
    }
    // It grows up from its bottom edge on Windows, down from its top on macOS.
    let y = position.y + grow_offset(before, after, cfg!(windows));
    window.set_position(tauri::PhysicalPosition::new(position.x, y))
}

fn grow_offset(before: i32, after: i32, from_bottom: bool) -> i32 {
    if from_bottom {
        before - after
    } else {
        0
    }
}

/// Build the hidden popup window.
pub fn build_window(app: &AppHandle) -> Result<tauri::WebviewWindow, crate::error::CommandError> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    crate::clog!("[connection-ask] creating window");
    let window =
        WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::App("connection-ask".into()))
            .title("New connection")
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .center()
            .shadow(false)
            .always_on_top(true)
            .decorations(false)
            .transparent(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            // It shows without the keyboard: the first click must still count.
            .accept_first_mouse(true)
            .build()
            .map_err(|e| crate::error::CommandError::Internal(e.to_string()))?;

    #[cfg(target_os = "macos")]
    {
        let panel = window.clone();
        let _ = app.run_on_main_thread(move || {
            crate::apply_clear_window(&panel);
            panel::convert(&panel);
        });
    }
    Ok(window)
}

/// Create the popup ahead of time when the feature is on (so the first ask
/// shows instantly) and destroy it when it's off (it's a whole WebView).
/// Returns `true` when a window was created.
pub fn set_enabled(app: &AppHandle, enabled: bool) -> Result<bool, crate::error::CommandError> {
    match (app.get_webview_window(WINDOW_LABEL), enabled) {
        (None, true) => build_window(app).map(|_| true),
        (Some(window), false) => {
            if let Some(queue) = app.try_state::<AskQueue>() {
                queue.clear();
                if let Some((number, _)) = queue.answer_shown() {
                    queue.drop_answer(number);
                }
            }
            window
                .destroy()
                .map(|_| false)
                .map_err(|e| crate::error::CommandError::Internal(e.to_string()))
        }
        _ => Ok(false),
    }
}

/// Also used by the Night Report message.
#[cfg(target_os = "macos")]
pub(crate) mod panel {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
    use objc2::{define_class, ClassType, MainThreadOnly};
    use objc2_app_kit::{NSPanel, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask};

    define_class!(
        // A panel that can take keyboard focus (the outbound picker) without
        // becoming the app's main window.
        #[unsafe(super(NSPanel))]
        #[thread_kind = MainThreadOnly]
        #[name = "ZeytunConnectionAskPanel"]
        struct AskPanel;

        impl AskPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                true
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> bool {
                false
            }
        }

        unsafe impl NSObjectProtocol for AskPanel {}
    );

    fn ns_window(window: &tauri::WebviewWindow) -> Option<Retained<NSWindow>> {
        let ptr = window.ns_window().ok()? as *mut NSWindow;
        // SAFETY: Tauri hands out its live NSWindow; retaining keeps it valid.
        unsafe { Retained::retain(ptr) }
    }

    /// Turn the popup's NSWindow into a non-activating panel. Same technique
    /// as tauri-nspanel: swap the object's class to an NSPanel subclass (NSPanel
    /// adds no instance variables to NSWindow), then set the panel style.
    pub fn convert(window: &tauri::WebviewWindow) {
        let Some(ns_window) = ns_window(window) else {
            return;
        };
        // The WebView observes its window through KVO, which hides its records
        // in a secret subclass of the window's class. Swapping the class drops
        // them, and the WebView crashes the app when it stops observing, as when
        // the window closes. Outside the window it observes nothing; put back,
        // it registers again on the panel.
        let content = ns_window.contentView();
        let focused = ns_window.firstResponder();
        ns_window.setContentView(None);
        let class: &AnyClass = AskPanel::class();
        // SAFETY: AskPanel derives from NSPanel, a pure NSWindow subclass
        // without extra ivars, so the existing object is a valid instance.
        unsafe {
            objc2::ffi::object_setClass(Retained::as_ptr(&ns_window) as *mut AnyObject, class);
        }
        ns_window.setContentView(content.as_deref());
        ns_window.makeFirstResponder(focused.as_deref());
        let mut mask = ns_window.styleMask();
        mask.set(NSWindowStyleMask::NonactivatingPanel, true);
        ns_window.setStyleMask(mask);
        ns_window.setHidesOnDeactivate(false);
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        // SAFETY: the object is now an NSPanel (class swapped above).
        let panel: &NSPanel = unsafe { &*(Retained::as_ptr(&ns_window) as *const NSPanel) };
        panel.setFloatingPanel(true);
    }

    /// Bring the panel up without activating Zeytun or taking the keyboard:
    /// someone may be typing in another app. A click on it gives it the keys.
    pub fn present(window: &tauri::WebviewWindow) {
        if let Some(ns_window) = ns_window(window) {
            ns_window.orderFrontRegardless();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn ask(id: &str, group: Option<&str>, expires: u64) -> PendingAsk {
        PendingAsk {
            id: id.into(),
            process_name: "p".into(),
            process_path: "/bin/p".into(),
            process_bundle: None,
            dest_host: "h".into(),
            dest_port: String::new(),
            dest_ip: None,
            group_key: group.map(Into::into),
            timeout_ms: 1000,
            expires_at_ms: expires,
        }
    }

    fn from(id: &str, app: &str, host: &str) -> PendingAsk {
        PendingAsk {
            process_name: app.into(),
            process_path: format!("/bin/{app}"),
            dest_host: host.into(),
            ..ask(id, None, 99)
        }
    }

    fn answer(apps: &[&str], site: Option<&str>) -> Answer {
        Answer {
            apps: apps.iter().map(|app| format!("/bin/{app}")).collect(),
            site: site.map(Into::into),
            to: "direct".into(),
            keep: Keep::Always,
        }
    }

    fn ids(asks: &[PendingAsk]) -> Vec<&str> {
        asks.iter().map(|ask| ask.id.as_str()).collect()
    }

    #[test]
    fn from_event_reads_attrs_and_guards_timeout() {
        let a = PendingAsk::from_event(
            "ev",
            &attrs(&[
                ("id", "x"),
                ("process_name", "Safari"),
                ("dest", "a.com:443"),
                ("dest_host", "a.com"),
                ("timeout_ms", "0"),
            ]),
            1_000,
        )
        .unwrap();
        assert_eq!(a.id, "x");
        assert_eq!(a.dest_host, "a.com");
        assert_eq!(a.dest_ip, None);
        assert_eq!(a.timeout_ms, DEFAULT_TIMEOUT_MS);
        assert_eq!(a.expires_at_ms, 1_000 + DEFAULT_TIMEOUT_MS);
        let empty = PendingAsk::from_event("ev", &attrs(&[]), 0).unwrap();
        assert_eq!(empty.id, "ev");
        assert!(PendingAsk::from_event("", &attrs(&[]), 0).is_none());
    }

    #[test]
    fn from_event_keeps_the_address_next_to_the_name() {
        for (dest, ip) in [
            ("149.154.167.51:443", "149.154.167.51"),
            ("[2001:db8::7]:443", "2001:db8::7"),
        ] {
            let a =
                PendingAsk::from_event("ev", &attrs(&[("dest", dest), ("dest_host", "t.org")]), 0)
                    .unwrap();
            assert_eq!(
                (a.dest_host.as_str(), a.dest_ip.as_deref()),
                ("t.org", Some(ip))
            );
        }
    }

    #[test]
    fn push_dedupes_ids_and_replaces_same_group() {
        let q = AskQueue::default();
        assert!(q.push(ask("1", Some("g"), 10)));
        assert!(!q.push(ask("1", Some("g"), 10)));
        assert!(q.push(ask("2", Some("g"), 20)));
        assert!(q.push(ask("3", None, 30)));
        assert_eq!(ids(&q.snapshot().asks), ["2", "3"]);
    }

    #[test]
    fn expire_and_clear() {
        let q = AskQueue::default();
        q.push(ask("1", None, 10));
        q.push(ask("2", None, 50));
        assert!(q.expire(20));
        assert!(!q.expire(20));
        assert_eq!(ids(&q.snapshot().asks), ["2"]);
        assert!(q.clear());
        assert!(!q.clear());
        assert!(q.is_empty());
    }

    #[test]
    fn an_answer_covers_the_app_or_only_one_site() {
        let q = AskQueue::default();
        for (id, app, host) in [
            ("1", "tg", "a.org"),
            ("2", "tg", "b.org"),
            ("3", "figma", "a.org"),
            ("4", "steam", "c.org"),
        ] {
            q.push(from(id, app, host));
        }
        assert_eq!(ids(&q.matching(&answer(&["tg"], None))), ["1", "2"]);
        assert_eq!(
            ids(&q.matching(&answer(&["tg", "steam"], None))),
            ["1", "2", "4"]
        );
        // The rule for a site counts for every app, so all of them go on.
        assert_eq!(
            ids(&q.matching(&answer(&["tg"], Some("a.org")))),
            ["1", "3"]
        );

        let all = answer(&["tg", "figma"], None);
        assert_eq!(
            all.matches(&q.matching(&all)),
            [
                (RuleType::ProcessPath, "/bin/tg".to_string()),
                (RuleType::ProcessPath, "/bin/figma".to_string())
            ]
        );
    }

    #[test]
    fn the_message_stays_until_undone_or_replaced() {
        let q = AskQueue::default();
        q.push(from("1", "tg", "a.org"));
        q.push(from("2", "steam", "b.org"));
        let first = answer(&["tg"], None);
        q.answered(&first, &q.matching(&first), AddedRules::default());
        assert_eq!(ids(&q.snapshot().asks), ["2"]);
        let second = answer(&["steam"], None);
        q.answered(&second, &q.matching(&second), AddedRules::default());
        // The first message's timer must not take the second one away.
        assert!(!q.drop_answer(1));
        assert_eq!(q.snapshot().answered.unwrap().apps[0].name, "steam");
        assert!(!q.is_empty());
        assert!(q.drop_answer(2));
        assert!(q.is_empty());
        assert!(q.answer_shown().is_none());
    }

    #[test]
    fn the_corner_follows_the_scale_of_the_monitor_it_goes_to() {
        let size = tauri::LogicalSize::new(468.0, 500.0);
        // A 1512 x 982 Retina screen left of the main one, menu bar of 33.
        let retina = tauri::PhysicalRect {
            position: tauri::PhysicalPosition::new(-3024, 66),
            size: tauri::PhysicalSize::new(3024, 1720),
        };
        let top = corner(&retina, 2.0, size, false);
        assert_eq!((top.x, top.y), (-936, 66));
        let points = top.to_logical::<f64>(2.0);
        assert_eq!((points.x, points.y), (-468.0, 33.0));

        let plain = tauri::PhysicalRect {
            position: tauri::PhysicalPosition::new(0, 0),
            size: tauri::PhysicalSize::new(1920, 1040),
        };
        let bottom = corner(&plain, 1.0, size, true);
        assert_eq!((bottom.x, bottom.y), (1452, 540));
    }

    #[test]
    fn the_window_grows_away_from_its_corner() {
        assert_eq!(grow_offset(500, 700, true), -200);
        assert_eq!(grow_offset(700, 500, true), 200);
        assert_eq!(grow_offset(500, 700, false), 0);
    }
}
