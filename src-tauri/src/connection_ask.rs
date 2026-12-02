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

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

pub const WINDOW_LABEL: &str = "connection-ask";
/// Emitted with the whole queue (newest state) after every change.
pub const QUEUE_EVENT: &str = "connection-ask-queue";

const DEFAULT_TIMEOUT_MS: u64 = 60_000;
/// Keep the window up this long after the queue empties so the card's leave
/// transition can play (matches `HIDE_MS` in the dialog).
const HIDE_DELAY: Duration = Duration::from_millis(200);

/// One held connection, as the dialog renders it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PendingAsk {
    pub id: String,
    pub process_name: String,
    pub process_path: String,
    pub process_bundle: Option<String>,
    pub dest_host: String,
    pub dest_port: String,
    pub group_by: String,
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
            group_by: get("group_by").unwrap_or_else(|| "process".into()),
            group_key: get("group_key"),
            timeout_ms,
            expires_at_ms: now_ms + timeout_ms,
        })
    }
}

/// Pending asks, oldest first (the dialog shows the first one).
#[derive(Debug, Default)]
pub struct AskQueue {
    items: Mutex<Vec<PendingAsk>>,
}

impl AskQueue {
    fn with<R>(&self, f: impl FnOnce(&mut Vec<PendingAsk>) -> R) -> R {
        let mut items = self
            .items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut items)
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

    pub fn remove(&self, id: &str) -> bool {
        self.with(|items| {
            let before = items.len();
            items.retain(|q| q.id != id);
            items.len() != before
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

    pub fn snapshot(&self) -> Vec<PendingAsk> {
        self.with(|items| items.clone())
    }

    pub fn is_empty(&self) -> bool {
        self.with(|items| items.is_empty())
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

/// The user (or a stale id) resolved this ask.
pub fn resolve(app: &AppHandle, id: &str) {
    if app
        .try_state::<AskQueue>()
        .is_some_and(|queue| queue.remove(id))
    {
        sync(app);
    }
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
                ("process_name".to_string(), "Debug Ask".to_string()),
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
    let items = queue.snapshot();
    let _ = app.emit(QUEUE_EVENT, &items);
    if items.is_empty() {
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
    #[cfg(target_os = "macos")]
    {
        let panel = window.clone();
        let _ = app.run_on_main_thread(move || panel::present(&panel));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Build the hidden popup window.
pub fn build_window(app: &AppHandle) -> Result<tauri::WebviewWindow, crate::error::CommandError> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    crate::clog!("[connection-ask] creating window");
    let window =
        WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::App("connection-ask".into()))
            .title("Connection Request")
            .inner_size(680.0, 650.0)
            .min_inner_size(680.0, 650.0)
            .max_inner_size(680.0, 650.0)
            .resizable(false)
            .always_on_top(true)
            .decorations(false)
            .transparent(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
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
            }
            window
                .destroy()
                .map(|_| false)
                .map_err(|e| crate::error::CommandError::Internal(e.to_string()))
        }
        _ => Ok(false),
    }
}

#[cfg(target_os = "macos")]
mod panel {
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
        let class: &AnyClass = AskPanel::class();
        // SAFETY: AskPanel derives from NSPanel, a pure NSWindow subclass
        // without extra ivars, so the existing object is a valid instance.
        unsafe {
            objc2::ffi::object_setClass(Retained::as_ptr(&ns_window) as *mut AnyObject, class);
        }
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

    /// Bring the panel up and give it key status without activating Zeytun.
    pub fn present(window: &tauri::WebviewWindow) {
        if let Some(ns_window) = ns_window(window) {
            ns_window.orderFrontRegardless();
            ns_window.makeKeyWindow();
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
            process_path: String::new(),
            process_bundle: None,
            dest_host: "h".into(),
            dest_port: String::new(),
            group_by: "process".into(),
            group_key: group.map(Into::into),
            timeout_ms: 1000,
            expires_at_ms: expires,
        }
    }

    #[test]
    fn from_event_reads_attrs_and_guards_timeout() {
        let a = PendingAsk::from_event(
            "ev",
            &attrs(&[
                ("id", "x"),
                ("process_name", "Safari"),
                ("dest", "a.com"),
                ("timeout_ms", "0"),
            ]),
            1_000,
        )
        .unwrap();
        assert_eq!(a.id, "x");
        assert_eq!(a.dest_host, "a.com");
        assert_eq!(a.timeout_ms, DEFAULT_TIMEOUT_MS);
        assert_eq!(a.expires_at_ms, 1_000 + DEFAULT_TIMEOUT_MS);
        assert_eq!(
            PendingAsk::from_event("ev", &attrs(&[]), 0).unwrap().id,
            "ev"
        );
        assert!(PendingAsk::from_event("", &attrs(&[]), 0).is_none());
    }

    #[test]
    fn push_dedupes_ids_and_replaces_same_group() {
        let q = AskQueue::default();
        assert!(q.push(ask("1", Some("g"), 10)));
        assert!(!q.push(ask("1", Some("g"), 10)));
        assert!(q.push(ask("2", Some("g"), 20)));
        assert!(q.push(ask("3", None, 30)));
        let ids: Vec<_> = q.snapshot().into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["2", "3"]);
    }

    #[test]
    fn remove_expire_and_clear() {
        let q = AskQueue::default();
        q.push(ask("1", None, 10));
        q.push(ask("2", None, 50));
        assert!(q.expire(20));
        assert!(!q.expire(20));
        assert!(!q.remove("1"));
        assert!(q.remove("2"));
        assert!(q.is_empty());
        q.push(ask("3", None, 99));
        assert!(q.clear());
        assert!(!q.clear());
    }
}
