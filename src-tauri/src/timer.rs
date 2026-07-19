use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{image::Image, AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

// Blink cycle, eyes open -> closed -> open (frames 0-4 of the sprite sheet).
static TRAY_FRAME_OPEN: &[u8] = include_bytes!("../icons/tray/frame0.png");
static TRAY_FRAME_HALF: &[u8] = include_bytes!("../icons/tray/frame1.png");
static TRAY_FRAME_CLOSED: &[u8] = include_bytes!("../icons/tray/frame2.png");
static TRAY_ICON_PAUSED: &[u8] = include_bytes!("../icons/tray/paused.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportedPhase {
    Idle,
    Focus,
    ShortBreak,
    LongBreak,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub focus_min: u64,
    pub short_break_min: u64,
    pub long_break_min: u64,
    pub sessions_before_long_break: u32,
    pub notify_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            focus_min: 25,
            short_break_min: 5,
            long_break_min: 15,
            sessions_before_long_break: 4,
            notify_enabled: true,
        }
    }
}

pub struct Timer {
    idle: bool,
    running: bool,
    phase: SessionPhase,
    remaining: u64,
    total: u64,
    completed_focus_sessions: u32,
    config: Config,
}

impl Timer {
    fn new() -> Self {
        let config = Config::default();
        Self {
            idle: true,
            running: false,
            phase: SessionPhase::Focus,
            remaining: 0,
            total: 0,
            completed_focus_sessions: 0,
            config,
        }
    }

    fn phase_total_secs(&self, phase: SessionPhase) -> u64 {
        let mins = match phase {
            SessionPhase::Focus => self.config.focus_min,
            SessionPhase::ShortBreak => self.config.short_break_min,
            SessionPhase::LongBreak => self.config.long_break_min,
        };
        mins * 60
    }

    fn reported_phase(&self) -> ReportedPhase {
        if self.idle {
            return ReportedPhase::Idle;
        }
        if !self.running {
            return ReportedPhase::Paused;
        }
        match self.phase {
            SessionPhase::Focus => ReportedPhase::Focus,
            SessionPhase::ShortBreak => ReportedPhase::ShortBreak,
            SessionPhase::LongBreak => ReportedPhase::LongBreak,
        }
    }

    /// Advances from the current phase to the next one, per §4: focus/break
    /// alternate, every Nth completed focus routes to a long break instead.
    fn next_phase(&mut self) -> SessionPhase {
        match self.phase {
            SessionPhase::Focus => {
                self.completed_focus_sessions += 1;
                if self.completed_focus_sessions % self.config.sessions_before_long_break == 0 {
                    SessionPhase::LongBreak
                } else {
                    SessionPhase::ShortBreak
                }
            }
            SessionPhase::ShortBreak | SessionPhase::LongBreak => SessionPhase::Focus,
        }
    }

    fn enter_phase(&mut self, phase: SessionPhase) {
        self.phase = phase;
        self.total = self.phase_total_secs(phase);
        self.remaining = self.total;
    }
}

pub struct TimerState(pub Mutex<Timer>);

impl TimerState {
    pub fn new() -> Self {
        Self(Mutex::new(Timer::new()))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TickPayload {
    pub phase: ReportedPhase,
    pub remaining: u64,
    pub total: u64,
    pub cycle: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseChangePayload {
    pub from: ReportedPhase,
    pub to: ReportedPhase,
}

fn tick_payload(timer: &Timer) -> TickPayload {
    TickPayload {
        phase: timer.reported_phase(),
        remaining: timer.remaining,
        total: timer.total,
        cycle: timer.completed_focus_sessions,
    }
}

pub fn start(state: &TimerState) -> TickPayload {
    let mut timer = state.0.lock().unwrap();
    if timer.idle {
        timer.idle = false;
        timer.enter_phase(SessionPhase::Focus);
    }
    timer.running = true;
    tick_payload(&timer)
}

pub fn pause(state: &TimerState) -> TickPayload {
    let mut timer = state.0.lock().unwrap();
    timer.running = false;
    tick_payload(&timer)
}

pub fn reset(state: &TimerState) -> TickPayload {
    let mut timer = state.0.lock().unwrap();
    let config = timer.config.clone();
    *timer = Timer::new();
    timer.config = config;
    tick_payload(&timer)
}

/// Jumps straight to the next phase; a no-op while idle (nothing to skip yet).
pub fn skip(app: &AppHandle, state: &TimerState) -> TickPayload {
    let mut timer = state.0.lock().unwrap();
    if timer.idle {
        return tick_payload(&timer);
    }
    let from = timer.reported_phase();
    let next = timer.next_phase();
    timer.enter_phase(next);
    let to = timer.reported_phase();
    let payload = tick_payload(&timer);
    let notify = timer.config.notify_enabled;
    drop(timer);
    let _ = app.emit("phase-change", PhaseChangePayload { from, to });
    if notify {
        notify_phase_change(app, to);
    }
    update_tray(app, &payload);
    payload
}

pub fn get_state(state: &TimerState) -> TickPayload {
    let timer = state.0.lock().unwrap();
    tick_payload(&timer)
}

pub fn set_config(state: &TimerState, config: Config) {
    let mut timer = state.0.lock().unwrap();
    timer.config = config;
    // A running/paused phase keeps its remaining time; only future phases use
    // the new durations, so nothing else needs to change here.
}

/// Updates the tray icon tint + tooltip (and macOS menu-bar title) with
/// `MM:SS` — the tray is the one place the actual countdown number lives (§7).
pub fn update_tray(app: &AppHandle, payload: &TickPayload) {
    let mins = payload.remaining / 60;
    let secs = payload.remaining % 60;
    let text = match payload.phase {
        ReportedPhase::Idle => "Kero — idle".to_string(),
        ReportedPhase::Focus => format!("Kero — Focus {mins:02}:{secs:02}"),
        ReportedPhase::ShortBreak => format!("Kero — Short break {mins:02}:{secs:02}"),
        ReportedPhase::LongBreak => format!("Kero — Long break {mins:02}:{secs:02}"),
        ReportedPhase::Paused => format!("Kero — Paused {mins:02}:{secs:02}"),
    };
    let icon_bytes = match payload.phase {
        ReportedPhase::Paused => TRAY_ICON_PAUSED,
        ReportedPhase::Idle => TRAY_FRAME_OPEN,
        // ponytail: blink cadence is a fixed every-5s pattern off `remaining`
        // rather than randomized, since it's driven by the existing 1s
        // ticker with no separate animation clock. Add jitter (e.g. from a
        // per-session random offset) if the fixed rhythm reads as too mechanical.
        ReportedPhase::Focus | ReportedPhase::ShortBreak | ReportedPhase::LongBreak => {
            match payload.remaining % 5 {
                0 => TRAY_FRAME_CLOSED,
                1 => TRAY_FRAME_HALF,
                _ => TRAY_FRAME_OPEN,
            }
        }
    };
    if let Some(tray) = app.tray_by_id("frog") {
        let _ = tray.set_tooltip(Some(text.as_str()));
        if let Ok(icon) = Image::from_bytes(icon_bytes) {
            let _ = tray.set_icon(Some(icon));
        }
        #[cfg(target_os = "macos")]
        let _ = tray.set_title(Some(format!("{mins:02}:{secs:02}")));
    }

    let start_pause_label = match payload.phase {
        ReportedPhase::Idle => "Start",
        ReportedPhase::Paused => "Resume",
        ReportedPhase::Focus | ReportedPhase::ShortBreak | ReportedPhase::LongBreak => "Pause",
    };
    if let Some(item) = app.try_state::<tauri::menu::MenuItem<tauri::Wry>>() {
        let _ = item.set_text(start_pause_label);
    }
}

fn notify_phase_change(app: &AppHandle, to: ReportedPhase) {
    let body = match to {
        ReportedPhase::Focus => "Focus time. Let's go.",
        ReportedPhase::ShortBreak => "Short break. Stretch a little.",
        ReportedPhase::LongBreak => "Long break. Take it easy.",
        ReportedPhase::Idle | ReportedPhase::Paused => return,
    };
    let _ = app
        .notification()
        .builder()
        .title("Kero")
        .body(body)
        .show();
}

/// Ticks the shared timer once per second for the app's lifetime, advancing
/// phases on expiry and broadcasting `tick` / `phase-change` to every window.
pub fn spawn_ticker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            let state = app.state::<TimerState>();
            let mut timer = state.0.lock().unwrap();
            if !timer.running || timer.idle {
                continue;
            }
            if timer.remaining > 0 {
                timer.remaining -= 1;
            }
            if timer.remaining == 0 {
                let from = timer.reported_phase();
                let next = timer.next_phase();
                timer.enter_phase(next);
                let to = timer.reported_phase();
                let notify = timer.config.notify_enabled;
                let payload = tick_payload(&timer);
                drop(timer);
                let _ = app.emit("phase-change", PhaseChangePayload { from, to });
                if notify {
                    notify_phase_change(&app, to);
                }
                update_tray(&app, &payload);
                let _ = app.emit("tick", payload);
            } else {
                let payload = tick_payload(&timer);
                drop(timer);
                update_tray(&app, &payload);
                let _ = app.emit("tick", payload);
            }
        }
    });
}
