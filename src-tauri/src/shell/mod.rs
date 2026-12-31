//! The app around its window (ADR-0023): the tray, a window that is made when it is needed and gone
//! when it is closed, what the tray asks the window to do, starting with Windows, and
//! the reminders (ADR-0024).

pub mod autostart;
pub mod local;
mod notify;
pub mod reminders;
pub mod tray;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewWindow, WebviewWindowBuilder};
use time::{Date, OffsetDateTime};

use crate::commands::AppState;
use crate::rules::calendar;
use crate::rules::reminders::Awake;

/// The label of the only window, as in `tauri.conf.json`.
const WINDOW: &str = "main";
/// Windows starts the app with this, so it goes to the tray and opens no window.
pub const TRAY_ARG: &str = "--tray";
/// The window gets this long to end a running session before Quit stops waiting. It gives up on
/// its own after two seconds (`src/typing/active.ts`).
const QUIT_WAIT: Duration = Duration::from_secs(4);
const TICK: Duration = Duration::from_secs(60);

/// What the tray asks the window to do. The window takes it when it is ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchAction {
    ShortSession,
}

/// The size the window had when it was closed, so the next one opens like it. It is kept in memory
/// only: a new start of the app opens as `tauri.conf.json` says.
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// `None` when the window was maximized from the start.
    size: Option<LogicalSize<f64>>,
    maximized: bool,
}

#[derive(Default)]
pub struct Shell {
    action: Mutex<Option<LaunchAction>>,
    shape: Mutex<Option<Shape>>,
    /// The rows of the tray menu as they are drawn now.
    rows: Mutex<Vec<tray::Row>>,
    /// The two status lines, kept for a redraw that has nothing new to say about them.
    notes: Mutex<Vec<String>>,
    quitting: AtomicBool,
}

impl Shell {
    /// Gives the pending action once.
    pub fn take_action(&self) -> Option<LaunchAction> {
        self.action.lock().ok()?.take()
    }
}

/// An automated run or a test with its own data folder. It must not meet the copy the user has
/// open, and must not change what Windows starts (CLAUDE.md, `KEYMIND_DATA_DIR`).
pub fn is_isolated() -> bool {
    std::env::var_os("KEYMIND_DATA_DIR").is_some()
}

/// Builds the window, hidden. The page shows it once it has loaded. On Windows this must not run
/// inside an event handler, where it would wait for itself.
pub fn build_window(app: &AppHandle) -> tauri::Result<()> {
    let config = app.config();
    let Some(window) = config.app.windows.iter().find(|w| w.label == WINDOW) else {
        return Err(tauri::Error::WindowNotFound);
    };
    let shape = app
        .try_state::<Shell>()
        .and_then(|shell| shell.shape.lock().ok().and_then(|shape| *shape));
    let mut builder = WebviewWindowBuilder::from_config(app, window)?;
    if let Some(shape) = shape {
        builder = builder.maximized(shape.maximized);
        if let Some(size) = shape.size {
            builder = builder.inner_size(size.width, size.height);
        }
    }
    builder.build()?;
    Ok(())
}

/// Brings the window to the front, and makes it first when it was closed.
pub fn open_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let app = app.clone();
    // A second click before the window exists fails on the label, which is as it should be.
    thread::spawn(move || {
        let _ = build_window(&app);
    });
}

/// Opens the window and lets it start a session. An open window hears it at once, a new one asks
/// for it when it is ready.
pub fn start_short_session(app: &AppHandle) {
    if let Some(shell) = app.try_state::<Shell>()
        && let Ok(mut action) = shell.action.lock()
    {
        *action = Some(LaunchAction::ShortSession);
    }
    open_window(app);
    let _ = app.emit("launch-action", ());
}

/// Ends the app. An open window is closed first, which ends and saves a running session.
pub fn quit(app: &AppHandle) {
    if let Some(shell) = app.try_state::<Shell>() {
        shell.quitting.store(true, Ordering::Relaxed);
    }
    let closing = app
        .get_webview_window(WINDOW)
        .is_some_and(|window| window.close().is_ok());
    if !closing {
        app.exit(0);
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(QUIT_WAIT);
        app.exit(0);
    });
}

/// Whether the app goes on after its window is closed.
pub fn stays_in_tray(app: &AppHandle) -> bool {
    let quitting = app
        .try_state::<Shell>()
        .is_none_or(|shell| shell.quitting.load(Ordering::Relaxed));
    !quitting && tray::exists(app) && tray_wanted(app)
}

fn tray_wanted(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.settings.lock().is_ok_and(|settings| settings.tray))
}

/// Keeps the size of a window that is about to close.
pub fn remember_shape(window: &WebviewWindow) {
    let (Ok(size), Ok(scale), Ok(maximized)) = (
        window.inner_size(),
        window.scale_factor(),
        window.is_maximized(),
    ) else {
        return;
    };
    // A minimized window has no size worth keeping.
    if window.is_minimized().unwrap_or(false) || size.width == 0 {
        return;
    }
    let app = window.app_handle();
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    if let Ok(mut shape) = shell.shape.lock() {
        // The size of a maximized window is the screen, so the one before it is kept.
        let size = match *shape {
            _ if !maximized => Some(size.to_logical(scale)),
            Some(before) => before.size,
            None => None,
        };
        *shape = Some(Shape { size, maximized });
    }
}

/// Follows a changed setting. Runs on a blocking thread, after the setting is saved.
pub fn setting_changed(app: &AppHandle, key: &str) {
    match key {
        "tray" => tray::set_visible(app, tray_wanted(app)),
        "autostart" | "theme_chosen" | "test_done" => autostart::apply(app),
        "gamification" | "streaks" | "streak_freeze" | "goal_minutes" => {
            tray::read_status(app);
        }
        "reminders" => tray::redraw(app),
        _ => {}
    }
}

/// Wakes once a minute for the reminder and for sync, and draws the status lines again when the day
/// has changed. The first look comes at once; while the statistics cannot be read, it looks again a minute later.
pub fn start_clock(app: &AppHandle) -> std::io::Result<()> {
    let app = app.clone();
    thread::Builder::new()
        .name("shell-clock".to_owned())
        .spawn(move || {
            let mut drawn: Option<Date> = None;
            let mut awake = Awake::new(OffsetDateTime::now_utc());
            loop {
                let today = calendar::today();
                if drawn != Some(today) && tray::read_status(&app) {
                    drawn = Some(today);
                }
                reminders::look(&app, awake.look(OffsetDateTime::now_utc()));
                if let Some(state) = app.try_state::<AppState>() {
                    state.sync.tick();
                }
                thread::sleep(TICK);
            }
        })?;
    Ok(())
}
