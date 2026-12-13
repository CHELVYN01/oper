//! Desktop only: tray icon, closing the window keeps Oper running, start at login.
//!
//! Oper can only receive while it runs, so the window's ✕ hides it instead of quitting.
//! Ways back to the window: the tray menu, the tray icon, opening Oper again (single instance),
//! and the Dock on macOS. Ways to quit: the tray menu, Ctrl+Q / ⌘Q, or "Quit Oper" in the app.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, Window, WindowEvent};
use tauri_plugin_notification::NotificationExt;

/// Passed by the login item: start in the tray without showing the window.
pub const HIDDEN_ARG: &str = "--hidden";

/// The "still running" notice is shown once per run.
static NOTICE_SHOWN: AtomicBool = AtomicBool::new(false);

/// `true` when this launch should stay in the tray (started at login).
pub fn start_hidden(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == HIDDEN_ARG)
}

/// Bring the main window to the front.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Create the tray icon with its menu (Open / Quit).
pub fn setup<R: Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Oper", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Oper", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Oper")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        // Linux trays only open the menu; Windows/macOS also get a left click.
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// The window's ✕ hides it; Oper keeps receiving in the background.
pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
        if !NOTICE_SHOWN.swap(true, Ordering::Relaxed) {
            let _ = window
                .app_handle()
                .notification()
                .builder()
                .title("Oper is still running")
                .body(NOTICE_BODY)
                .show();
        }
    }
}

#[cfg(target_os = "macos")]
const NOTICE_BODY: &str =
    "It keeps receiving files in the background. Click Oper in the Dock to open it, ⌘Q to quit.";
#[cfg(not(target_os = "macos"))]
const NOTICE_BODY: &str = "It keeps receiving files in the background. Open Oper again to bring it back, or quit it from the tray.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_only_with_the_flag() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(start_hidden(args(&["oper", "--hidden"])));
        assert!(!start_hidden(args(&["oper"])));
        assert!(!start_hidden(args(&["oper", "--hidden-not"])));
    }
}
