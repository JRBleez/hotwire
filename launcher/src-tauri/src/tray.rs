//! Hotwire: the launcher in the system tray while the game runs (Settings: "Minimize to the
//! system tray", on by default). Clicking the tray icon brings the launcher back; when the game
//! ends it comes back by itself and the tray icon goes.

use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const ID: &str = "hotwire";

/// Hides the launcher's window and shows Hotwire's icon in the system tray.
pub fn hide_to_tray(app: &AppHandle) {
    if app.tray_by_id(ID).is_none() {
        let mut tray = TrayIconBuilder::with_id(ID)
            .tooltip("Hotwire: the game is running (click to show)")
            .on_tray_icon_event(|tray, event| {
                let open = matches!(
                    event,
                    TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                        | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
                );
                if open {
                    show(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        if tray.build(app).is_err() {
            // No tray (rare): fall back to the taskbar.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.minimize();
            }
            return;
        }
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

/// The launcher was minimized: while Hotwire waits in the tray (the game is running with
/// "Minimize to the system tray" on), it goes back to the tray instead of the taskbar.
pub fn minimized(app: &AppHandle) {
    if app.tray_by_id(ID).is_none() {
        return;
    }
    if let Some(window) = app.get_webview_window("main") {
        // Hidden while minimized; clicking the tray icon shows and restores it.
        let _ = window.hide();
    }
}

/// Brings the launcher back to the front (from the tray or the taskbar) and drops the tray icon.
pub fn bring_back(app: &AppHandle) {
    show(app);
    let _ = app.remove_tray_by_id(ID);
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
