// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // A second copy of this binary that only restores the OS proxy if the
    // app dies without cleaning up. Must run before any Tauri setup.
    if zeytun_lib::proxy_watchdog::run_from_args() {
        return;
    }
    #[cfg(feature = "ci-smoke")]
    if std::env::args_os().any(|argument| argument == "--ci-smoke-test") {
        zeytun_lib::ci_smoke::run();
        return;
    }
    zeytun_lib::crash_dump::install();
    zeytun_lib::run()
}
