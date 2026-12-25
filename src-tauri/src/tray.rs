//! Native tray menu synchronized with the core, including failed operations.

use crate::core::dto::{InboundMode, OutboundMode, RuntimePhase, DEFAULT_SELECTOR_POLICY_TAG};
use crate::core::manager::CoreManager;
use crate::tray_icon::TrafficLabels;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{
    menu::{CheckMenuItem, CheckMenuItemBuilder, Menu, MenuBuilder, MenuItem, MenuItemBuilder},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, Wry,
};

pub const TRAY_ID: &str = "zeytun-tray";
const MI_POWER: &str = "tray-power";
const MI_SERVER: &str = "tray-server";
const MI_SHOW: &str = "tray-show";
const MI_ACTIVITY: &str = "tray-activity";
const MI_MODE_GLOBAL: &str = "tray-mode-global";
const MI_MODE_RULE: &str = "tray-mode-rule";
const MI_MODE_DIRECT: &str = "tray-mode-direct";
const MI_RESTART: &str = "tray-restart";
const MI_QUIT: &str = "tray-quit";
/// Right under "Turn off".
const RESTART_INDEX: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayState {
    mode: OutboundMode,
    system_proxy: bool,
    tun: bool,
    phase: RuntimePhase,
    pending_apply: bool,
    profile_name: String,
    selected_name: String,
}

impl TrayState {
    /// Read a complete snapshot while the caller owns the core guard.
    pub fn from_core(core: &mut CoreManager) -> Self {
        let runtime = core.status();
        let profile = core.profile_get();
        let profile_name = core
            .profile_list()
            .ok()
            .and_then(|profiles| profiles.into_iter().find(|p| p.id == profile.id))
            .map(|p| p.name)
            .unwrap_or_else(|| profile.id.clone());
        let selected = profile
            .policies
            .iter()
            .find(|p| p.tag == DEFAULT_SELECTOR_POLICY_TAG)
            .and_then(|p| p.selected_member_tag.as_deref());
        let selected_name = if profile.outbound_mode == OutboundMode::Direct {
            "Direct".into()
        } else {
            selected
                .map(|tag| {
                    profile
                        .proxies
                        .iter()
                        .find(|p| p.tag == tag)
                        .map(|p| p.title.clone())
                        .or_else(|| {
                            profile
                                .policies
                                .iter()
                                .find(|p| p.tag == tag)
                                .map(|p| p.name.clone())
                        })
                        .unwrap_or_else(|| tag.to_string())
                })
                .unwrap_or_else(|| "Automatic".into())
        };
        Self {
            mode: profile.outbound_mode,
            system_proxy: profile.local_proxy.system_proxy.unwrap_or(false),
            tun: matches!(profile.local_proxy.mode, Some(InboundMode::Tun)),
            phase: runtime.phase,
            pending_apply: runtime.pending_apply,
            profile_name,
            selected_name,
        }
    }

    fn is_running(&self) -> bool {
        self.phase == RuntimePhase::Running
    }
    fn is_transitioning(&self) -> bool {
        matches!(self.phase, RuntimePhase::Starting | RuntimePhase::Stopping)
    }
    fn needs_restart(&self) -> bool {
        self.is_running() && self.pending_apply
    }
    fn status_text(&self, minutes_on: u64) -> String {
        match self.phase {
            RuntimePhase::Idle => "Off".into(),
            RuntimePhase::Starting => "Turning on…".into(),
            RuntimePhase::Stopping => "Turning off…".into(),
            RuntimePhase::Error => "Could not turn on".into(),
            RuntimePhase::Running => {
                let how = if self.tun {
                    "On with TUN"
                } else if self.system_proxy {
                    "On with System Proxy"
                } else {
                    "On, proxy only"
                };
                if minutes_on == 0 {
                    how.into()
                } else {
                    format!("{how}, {}", running_time(minutes_on))
                }
            }
        }
    }
    fn power_text(&self) -> &'static str {
        if self.is_running() || self.phase == RuntimePhase::Stopping {
            "Turn off"
        } else {
            "Turn on"
        }
    }
    fn server_text(&self) -> String {
        format!("Server: {}", self.selected_name)
    }
}

/// The same words the window uses: "2 h 14 min".
fn running_time(minutes: u64) -> String {
    let (days, hours, rest) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    match (days, hours, rest) {
        (0, 0, _) => format!("{rest} min"),
        (0, _, 0) => format!("{hours} h"),
        (0, _, _) => format!("{hours} h {rest} min"),
        (_, 0, _) => format!("{days} d"),
        _ => format!("{days} d {hours} h"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrayModel {
    state: TrayState,
    on_since: Option<Instant>,
    minutes_on: u64,
    traffic: TrafficLabels,
    busy: Option<&'static str>,
    last_error: Option<String>,
}

impl TrayModel {
    fn new(state: TrayState) -> Self {
        let mut model = Self {
            state: state.clone(),
            on_since: None,
            minutes_on: 0,
            traffic: TrafficLabels::from_rates(0, 0),
            busy: None,
            last_error: None,
        };
        model.set_state(state);
        model
    }

    fn set_state(&mut self, state: TrayState) {
        if !state.is_running() {
            self.on_since = None;
            self.minutes_on = 0;
        } else if self.on_since.is_none() {
            self.on_since = Some(Instant::now());
        }
        self.state = state;
    }

    /// True when the shown time changed.
    fn count_minutes(&mut self, now: Instant) -> bool {
        let minutes = self
            .on_since
            .map_or(0, |since| now.duration_since(since).as_secs() / 60);
        std::mem::replace(&mut self.minutes_on, minutes) != minutes
    }

    fn status_text(&self) -> String {
        match (self.busy, &self.last_error) {
            (Some(busy), _) => format!("{busy}…"),
            (None, Some(_)) => "That did not work. Open Zeytun to see why".into(),
            (None, None) => self.state.status_text(self.minutes_on),
        }
    }

    fn complete_action(&mut self, state: TrayState, error: Option<String>) {
        self.set_state(state);
        self.busy = None;
        self.last_error = error;
    }

    fn tooltip(&self) -> String {
        let mut lines = vec![
            "Zeytun".to_string(),
            self.traffic.tooltip.clone(),
            self.state.status_text(self.minutes_on),
            self.state.server_text(),
            format!("Profile: {}", self.state.profile_name),
        ];
        if self.state.needs_restart() {
            lines.push("Restart to use your changes".into());
        }
        if let Some(busy) = self.busy {
            lines.push(format!("{busy}…"));
        }
        if let Some(error) = &self.last_error {
            lines.push(format!("Did not work: {error}"));
        }
        let tooltip = lines.join("\n");
        // Windows reserves 128 UTF-16 code units including the terminator.
        // Keep rates near the start so long profile/proxy names cannot hide them.
        #[cfg(target_os = "windows")]
        if tooltip.encode_utf16().count() > 127 {
            let mut length = 0;
            let mut short = tooltip
                .chars()
                .take_while(|c| {
                    length += c.len_utf16();
                    length <= 126
                })
                .collect::<String>();
            short.push('…');
            return short;
        }
        tooltip
    }
}

struct TrayMenu {
    menu: Menu<Wry>,
    checks: HashMap<&'static str, CheckMenuItem<Wry>>,
    status: MenuItem<Wry>,
    power: MenuItem<Wry>,
    server: MenuItem<Wry>,
    restart: MenuItem<Wry>,
    model: Mutex<TrayModel>,
}

pub fn build_tray(app: &AppHandle, initial: &TrayState) -> tauri::Result<()> {
    let model = TrayModel::new(initial.clone());
    let status = MenuItemBuilder::with_id("tray-status", model.status_text())
        .enabled(false)
        .build(app)?;
    let power = MenuItemBuilder::with_id(MI_POWER, initial.power_text()).build(app)?;
    let server = MenuItemBuilder::with_id(MI_SERVER, initial.server_text()).build(app)?;
    let mode = |id: &str, title: &str, mode: OutboundMode| {
        CheckMenuItemBuilder::with_id(id, title)
            .checked(initial.mode == mode)
            .build(app)
    };
    let mode_rule = mode(MI_MODE_RULE, "By rules", OutboundMode::Rule)?;
    let mode_global = mode(MI_MODE_GLOBAL, "All traffic", OutboundMode::Global)?;
    let mode_direct = mode(MI_MODE_DIRECT, "Direct", OutboundMode::Direct)?;
    let show = MenuItemBuilder::with_id(MI_SHOW, "Open Zeytun").build(app)?;
    let activity = MenuItemBuilder::with_id(MI_ACTIVITY, "Activity").build(app)?;
    let restart = MenuItemBuilder::with_id(MI_RESTART, "Restart to use your changes").build(app)?;
    #[cfg(target_os = "macos")]
    let quit = MenuItemBuilder::with_id(MI_QUIT, "Quit").accelerator("Cmd+Q");
    #[cfg(target_os = "windows")]
    let quit = MenuItemBuilder::with_id(MI_QUIT, "Exit");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let quit = MenuItemBuilder::with_id(MI_QUIT, "Quit");
    let quit = quit.build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&status)
        .item(&power)
        .separator()
        .item(&server)
        .separator()
        .item(&mode_rule)
        .item(&mode_global)
        .item(&mode_direct)
        .separator()
        .item(&show)
        .item(&activity)
        .separator()
        .item(&quit)
        .build()?;
    if initial.needs_restart() {
        menu.insert(&restart, RESTART_INDEX)?;
    }
    let checks = HashMap::from([
        (MI_MODE_GLOBAL, mode_global),
        (MI_MODE_RULE, mode_rule),
        (MI_MODE_DIRECT, mode_direct),
    ]);
    let tooltip = model.tooltip();
    app.manage(TrayMenu {
        menu: menu.clone(),
        checks,
        status,
        power,
        server,
        restart,
        model: Mutex::new(model),
    });
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(crate::tray_icon::initial_icon(app)?)
        .tooltip(tooltip)
        .menu(&menu)
        .on_menu_event(handle_menu_event)
        .build(app)?;
    crate::tray_icon::initialize(app)?;
    schedule_refresh(app);
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Show the window at one of its pages.
fn open_page(app: &AppHandle, page: &str) {
    show_main(app);
    let _ = app.emit("tray-open", page);
}

fn handle_menu_event(app: &AppHandle, event: tauri::menu::MenuEvent) {
    match event.id().as_ref() {
        MI_SHOW => show_main(app),
        // The window owns turning on and off: it knows when the system will ask
        // for a password, and shows what went wrong.
        MI_POWER => {
            let _ = app.emit("tray-power", ());
        }
        MI_SERVER => open_page(app, "/"),
        MI_ACTIVITY => open_page(app, "/activity"),
        MI_MODE_GLOBAL => run_action(app, TrayAction::Mode(OutboundMode::Global)),
        MI_MODE_RULE => run_action(app, TrayAction::Mode(OutboundMode::Rule)),
        MI_MODE_DIRECT => run_action(app, TrayAction::Mode(OutboundMode::Direct)),
        MI_RESTART => run_action(app, TrayAction::Restart),
        MI_QUIT => app.exit(0),
        _ => {}
    }
}

#[derive(Clone, Copy)]
enum TrayAction {
    Mode(OutboundMode),
    Restart,
}

impl TrayAction {
    fn title(self) -> &'static str {
        match self {
            Self::Mode(_) => "Changing",
            Self::Restart => "Restarting",
        }
    }
    fn apply(self, core: &mut CoreManager) -> Result<(), crate::error::CommandError> {
        match self {
            Self::Mode(mode) => core.set_mode(mode),
            Self::Restart => {
                let state = TrayState::from_core(core);
                if state.needs_restart() {
                    core.restart()?;
                    select_global_root(core);
                }
                Ok(())
            }
        }
    }
}

/// Match the regular Start command after the controller becomes ready. The
/// built-in GLOBAL group must route through the active profile's root policy.
fn select_global_root(core: &CoreManager) {
    if core.profile_get().outbound_mode != OutboundMode::Global {
        return;
    }
    if let Some(api) = core.clash_api_client() {
        for _ in 0..crate::core::constants::CLASH_API_SELECT_RETRY_COUNT {
            if api
                .select_proxy("GLOBAL", DEFAULT_SELECTOR_POLICY_TAG)
                .is_ok()
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(
                crate::core::constants::CLASH_API_SELECT_RETRY_DELAY_MS,
            ));
        }
        crate::clog!("[Tray] could not restore GLOBAL root-policy selection after start");
    }
}

fn run_action(app: &AppHandle, action: TrayAction) {
    let Some(app_state) = app.try_state::<crate::AppState>() else {
        return;
    };
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let Ok(mut model) = menu.model.lock() else {
        return;
    };
    if model.busy.is_some() || model.state.is_transitioning() {
        drop(model);
        // Undo any native checkbox flip from an ignored extra click.
        schedule_refresh(app);
        return;
    }
    model.busy = Some(action.title());
    model.last_error = None;
    drop(model);
    schedule_refresh(app);
    let core = app_state.core_arc();
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = core.blocking_lock();
        let result = action.apply(&mut guard);
        // Capture even on failure: TUN may have rolled back while native checks
        // still show the attempted value; runtime state may have changed too.
        let snapshot = TrayState::from_core(&mut guard);
        if let Some(menu) = app.try_state::<TrayMenu>() {
            if let Ok(mut model) = menu.model.lock() {
                model.complete_action(snapshot, result.as_ref().err().map(ToString::to_string));
            }
        }
        drop(guard);
        schedule_refresh(&app);
        let _ = app.emit("profile-updated", ());
        if let Err(error) = result {
            let message = error.to_string();
            if let Some(events) = app.try_state::<std::sync::Arc<crate::core::events::EventBus>>() {
                events.error("Tray action failed", &message);
            }
            let _ = app.emit("core-notification", serde_json::json!({
                "id": uuid::Uuid::new_v4().to_string(),
                "ts_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default(),
                "scope": 7, "code": "TRAY_ACTION_FAILED", "severity": 2,
                "title": "Zeytun could not do that", "message": message, "attrs": {}
            }));
        }
    });
}

/// Main-thread jobs read the latest model rather than a captured stale snapshot.
fn schedule_refresh(app: &AppHandle) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || apply_model(&handle)) {
        crate::clog!("[Tray] could not schedule update: {error}");
    }
}

fn apply_model(app: &AppHandle) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let Ok(model) = menu.model.lock().map(|model| model.clone()) else {
        return;
    };
    let enabled = model.busy.is_none() && !model.state.is_transitioning();
    let result = (|| -> tauri::Result<()> {
        menu.status.set_text(model.status_text())?;
        menu.power.set_text(model.state.power_text())?;
        menu.power.set_enabled(enabled)?;
        menu.server.set_text(model.state.server_text())?;
        for (id, checked) in [
            (MI_MODE_GLOBAL, model.state.mode == OutboundMode::Global),
            (MI_MODE_RULE, model.state.mode == OutboundMode::Rule),
            (MI_MODE_DIRECT, model.state.mode == OutboundMode::Direct),
        ] {
            if let Some(check) = menu.checks.get(id) {
                check.set_checked(checked)?;
                check.set_enabled(enabled)?;
            }
        }
        let restart_present = menu.menu.get(MI_RESTART).is_some();
        if model.state.needs_restart() && !restart_present {
            menu.menu.insert(&menu.restart, RESTART_INDEX)?;
        } else if !model.state.needs_restart() && restart_present {
            menu.menu.remove(&menu.restart)?;
        }
        menu.restart.set_enabled(enabled)?;
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            tray.set_tooltip(Some(model.tooltip()))?;
        }
        crate::tray_icon::update_traffic(&model.traffic);
        Ok(())
    })();
    if let Err(error) = result {
        crate::clog!("[Tray] could not update menu: {error}");
    }
}

pub fn sync_tray_ui(app: &AppHandle, state: TrayState) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let changed = if let Ok(mut model) = menu.model.lock() {
        if model.state == state {
            false
        } else {
            model.set_state(state);
            true
        }
    } else {
        false
    };
    if changed {
        schedule_refresh(app);
    }
}

/// Called once per traffic tick, including while the main window is hidden.
/// A busy backend is skipped; the next tick catches pending revisions and exits.
pub fn set_traffic_title(app: &AppHandle, up_bps: i64, down_bps: i64) {
    if let Some(state) = app.try_state::<crate::AppState>() {
        let core = state.core_arc();
        if let Ok(mut guard) = core.try_lock() {
            sync_tray_ui(app, TrayState::from_core(&mut guard));
        };
    }
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };
    let traffic = TrafficLabels::from_rates(up_bps, down_bps);
    let changed = if let Ok(mut model) = menu.model.lock() {
        let minute = model.count_minutes(Instant::now());
        let rates = model.traffic != traffic;
        model.traffic = traffic;
        minute || rates
    } else {
        false
    };
    if changed {
        schedule_refresh(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn state(phase: RuntimePhase, tun: bool, system_proxy: bool) -> TrayState {
        TrayState {
            mode: OutboundMode::Rule,
            system_proxy,
            tun,
            phase,
            pending_apply: false,
            profile_name: "Default".into(),
            selected_name: "Frankfurt 02".into(),
        }
    }

    #[test]
    fn says_how_and_for_how_long_it_is_on() {
        let on = state(RuntimePhase::Running, true, true);
        assert_eq!(on.status_text(0), "On with TUN");
        assert_eq!(on.status_text(134), "On with TUN, 2 h 14 min");
        assert_eq!(on.power_text(), "Turn off");
        let proxy = state(RuntimePhase::Running, false, true);
        assert_eq!(proxy.status_text(60), "On with System Proxy, 1 h");
        let plain = state(RuntimePhase::Running, false, false);
        assert_eq!(plain.status_text(3), "On, proxy only, 3 min");
        let off = state(RuntimePhase::Idle, true, false);
        assert_eq!(off.status_text(0), "Off");
        assert_eq!(off.power_text(), "Turn on");
        assert_eq!(running_time(2 * 1440 + 185), "2 d 3 h");
    }

    #[test]
    fn counts_minutes_only_while_on() {
        let mut model = TrayModel::new(state(RuntimePhase::Running, true, false));
        let since = model.on_since.unwrap();
        assert!(!model.count_minutes(since + Duration::from_secs(59)));
        assert!(model.count_minutes(since + Duration::from_secs(61)));
        assert!(!model.count_minutes(since + Duration::from_secs(62)));
        // A restart that never left "running" keeps counting.
        model.complete_action(state(RuntimePhase::Running, true, false), None);
        assert_eq!(model.on_since, Some(since));
        model.set_state(state(RuntimePhase::Idle, true, false));
        assert_eq!((model.on_since, model.minutes_on), (None, 0));
    }

    #[test]
    fn a_failed_action_shows_until_the_next_one() {
        let mut model = TrayModel::new(state(RuntimePhase::Running, true, false));
        model.complete_action(state(RuntimePhase::Running, true, false), Some("no".into()));
        assert!(model.status_text().starts_with("That did not work"));
        model.complete_action(state(RuntimePhase::Running, true, false), None);
        assert_eq!(model.status_text(), "On with TUN");
    }
}
