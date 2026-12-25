//! The "Good morning" message: a small window that shows without bringing the
//! app to the front. It exists only while it is on screen.

use tauri::{AppHandle, Emitter, Manager};

use crate::core::night_report::NightState;

pub const WINDOW_LABEL: &str = "night-report";
/// The list of nights changed.
const CHANGED_EVENT: &str = "night-reports-changed";
/// The main window should open this report.
const OPEN_EVENT: &str = "open-night-report";

const WIDTH: f64 = 460.0;
const HEIGHT: f64 = 344.0;

fn set_shown(app: &AppHandle, id: Option<i64>) {
    *app.state::<NightState>()
        .shown
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = id;
}

pub fn shown(app: &AppHandle) -> Option<i64> {
    *app.state::<NightState>()
        .shown
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn changed(app: &AppHandle) {
    let _ = app.emit(CHANGED_EVENT, ());
}

/// Prepares the message. The page calls [`present`] once it has something to
/// show, so an empty window never flashes.
pub fn show(app: &AppHandle, id: i64) {
    set_shown(app, Some(id));
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        // An older message is still there: it reads the new report.
        let _ = window.eval("location.reload()");
        return;
    }
    if let Err(error) = build(app) {
        crate::clog!("[night-report] failed to create window: {error}");
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    let mut builder =
        WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::App("night-report".into()))
            .title("Night Report")
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .always_on_top(true)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            // It shows without the keyboard: the first click must still count.
            .accept_first_mouse(true);
    if let Some(monitor) = app.primary_monitor()? {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let right = (area.position.x as f64 + area.size.width as f64) / scale;
        builder = builder.position(right - WIDTH - 4.0, area.position.y as f64 / scale + 4.0);
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let panel = window.clone();
        app.run_on_main_thread(move || {
            crate::apply_clear_window(&panel);
            crate::connection_ask::panel::convert(&panel);
        })?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Ok(())
}

/// The page is ready.
pub fn present(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || crate::connection_ask::panel::present(&window));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window.show();
    }
}

pub fn close(app: &AppHandle, open_report: bool) {
    let id = shown(app);
    set_shown(app, None);
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        let _ = window.destroy();
    }
    if let (true, Some(id)) = (open_report, id) {
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.unminimize();
            let _ = main.show();
            let _ = main.set_focus();
        }
        let _ = app.emit_to("main", OPEN_EVENT, id);
    }
}
