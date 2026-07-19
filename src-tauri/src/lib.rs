mod commands;
mod timer;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Manager,
};
use tauri_plugin_store::StoreExt;
use timer::{ReportedPhase, TimerState};

/// Reads `settings.json` (creating it with defaults if absent) and applies it
/// to the running app — durations, notifications, autostart (§9).
fn load_and_apply_settings(
    app: &tauri::AppHandle,
) -> Result<(), Box<dyn std::error::Error>> {
    let store = app.store("settings.json")?;
    let settings = commands::Settings {
        focus_min: store.get("focusMin").and_then(|v| v.as_u64()).unwrap_or(25),
        short_break_min: store.get("shortBreakMin").and_then(|v| v.as_u64()).unwrap_or(5),
        long_break_min: store.get("longBreakMin").and_then(|v| v.as_u64()).unwrap_or(15),
        sessions_before_long_break: store
            .get("sessionsBeforeLongBreak")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .unwrap_or(4),
        notify_enabled: store.get("notifyEnabled").and_then(|v| v.as_bool()).unwrap_or(true),
        autostart: store.get("autostart").and_then(|v| v.as_bool()).unwrap_or(false),
    };
    commands::apply_settings(app.clone(), app.state(), settings);
    Ok(())
}

fn show_settings(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(TimerState::new())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let start_pause = MenuItem::with_id(app, "start_pause", "Start", true, None::<&str>)?;
            let skip = MenuItem::with_id(app, "skip", "Skip", true, None::<&str>)?;
            let reset = MenuItem::with_id(app, "reset", "Reset", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &start_pause,
                    &skip,
                    &reset,
                    &PredefinedMenuItem::separator(app)?,
                    &settings,
                    &PredefinedMenuItem::separator(app)?,
                    &quit,
                ],
            )?;

            let idle_icon = tauri::image::Image::from_bytes(include_bytes!(
                "../icons/tray/frame0.png"
            ))?;
            TrayIconBuilder::with_id("frog")
                .icon(idle_icon)
                .tooltip("Kero — idle")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "start_pause" => {
                        let state = app.state::<TimerState>();
                        let current = timer::get_state(&state);
                        if matches!(
                            current.phase,
                            ReportedPhase::Idle | ReportedPhase::Paused
                        ) {
                            commands::start(app.clone(), app.state());
                        } else {
                            commands::pause(app.clone(), app.state());
                        }
                    }
                    "skip" => {
                        commands::skip(app.clone(), app.state());
                    }
                    "reset" => {
                        commands::reset(app.clone(), app.state());
                    }
                    "settings" => show_settings(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            // Managed so `timer::update_tray` can keep its label in sync
            // with the real state ("Start" / "Pause" / "Resume") — it's
            // created with a static "Start" label above and never touched
            // again otherwise.
            app.manage(start_pause);

            timer::spawn_ticker(app.handle().clone());
            load_and_apply_settings(app.handle())?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // Hide instead of destroying: the settings window is meant to be
            // reopened, and the app itself only quits via the tray menu.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![commands::apply_settings])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
