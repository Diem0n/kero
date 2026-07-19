use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

use crate::timer::{self, Config, TickPayload, TimerState};

#[tauri::command]
pub fn start(app: AppHandle, state: State<TimerState>) -> TickPayload {
    let payload = timer::start(&state);
    timer::update_tray(&app, &payload);
    let _ = app.emit("tick", payload.clone());
    payload
}

#[tauri::command]
pub fn pause(app: AppHandle, state: State<TimerState>) -> TickPayload {
    let payload = timer::pause(&state);
    timer::update_tray(&app, &payload);
    let _ = app.emit("tick", payload.clone());
    payload
}

#[tauri::command]
pub fn reset(app: AppHandle, state: State<TimerState>) -> TickPayload {
    let payload = timer::reset(&state);
    timer::update_tray(&app, &payload);
    let _ = app.emit("tick", payload.clone());
    payload
}

#[tauri::command]
pub fn skip(app: AppHandle, state: State<TimerState>) -> TickPayload {
    timer::skip(&app, &state)
}

/// The settings form's shape, mirrored 1:1 with `settings.json` (§8/§9).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub focus_min: u64,
    pub short_break_min: u64,
    pub long_break_min: u64,
    pub sessions_before_long_break: u32,
    pub notify_enabled: bool,
    pub autostart: bool,
}

/// Applies a settings form submission to the live app: pushes durations into
/// the running timer and syncs autostart. Called both on every settings
/// change and once at startup after the persisted store is loaded.
#[tauri::command]
pub fn apply_settings(app: AppHandle, state: State<TimerState>, settings: Settings) {
    timer::set_config(
        &state,
        Config {
            focus_min: settings.focus_min,
            short_break_min: settings.short_break_min,
            long_break_min: settings.long_break_min,
            sessions_before_long_break: settings.sessions_before_long_break,
            notify_enabled: settings.notify_enabled,
        },
    );

    let autolaunch = app.autolaunch();
    let _ = if settings.autostart {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
}
