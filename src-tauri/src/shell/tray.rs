//! The tray icon and its menu. Windows draws both, so this only decides what they say
//! (`design/paper/screens/tray.html`).

use std::thread;

use rusqlite::Connection;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use time::Date;

use super::{Shell, local, reminders};
use crate::commands::AppState;
use crate::projector::ProjectorError;
use crate::projector::progress::daily_practice;
use crate::rules::calendar;
use crate::rules::streak::{Streak, streak};
use crate::settings::Settings;

const TRAY: &str = "main";
const MS_PER_MINUTE: f64 = 60_000.0;

const SHORT: &str = "short-session";
const OPEN: &str = "open";
const REMINDERS: &str = "reminders";
const QUIET_DAY: &str = "quiet-day";
const QUIT: &str = "quit";

/// One row of the menu, from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Item {
        id: &'static str,
        text: &'static str,
    },
    Check {
        id: &'static str,
        text: &'static str,
        on: bool,
        enabled: bool,
    },
    /// Read-only, so it is greyed.
    Note(String),
    Line,
}

/// What the two checks show.
#[derive(Debug, Clone, Copy, Default)]
struct Checks {
    reminders: bool,
    quiet_day: bool,
}

/// The menu for the notes known now. Without any, their group is left out.
fn rows(notes: Vec<String>, checks: Checks) -> Vec<Row> {
    let mut rows = vec![
        Row::Item {
            id: SHORT,
            text: "Start short session",
        },
        Row::Item {
            id: OPEN,
            text: "Open Keymind",
        },
        Row::Line,
    ];
    if !notes.is_empty() {
        rows.extend(notes.into_iter().map(Row::Note));
        rows.push(Row::Line);
    }
    rows.extend([
        Row::Check {
            id: REMINDERS,
            text: "Reminders",
            on: checks.reminders,
            enabled: true,
        },
        // Without reminders there is nothing to keep quiet.
        Row::Check {
            id: QUIET_DAY,
            text: "Quiet until tomorrow",
            on: checks.quiet_day && checks.reminders,
            enabled: checks.reminders,
        },
        Row::Line,
        Row::Item {
            id: QUIT,
            text: "Quit",
        },
    ]);
    rows
}

/// "Today: 12 of 20 min" and "Streak: 23 days, today counts". The clean mode has neither.
fn notes(settings: &Settings, today_ms: f64, streak: Streak) -> Vec<String> {
    if !settings.gamification {
        return Vec::new();
    }
    let minutes = (today_ms / MS_PER_MINUTE).floor() as u32;
    let goal = settings.goal_minutes;
    let mut notes = vec![if minutes >= goal {
        format!("Today: {minutes} min, goal met")
    } else {
        format!("Today: {minutes} of {goal} min")
    }];
    if settings.streaks {
        notes.push(match (streak.days, streak.today) {
            (0, _) => "No streak yet".to_owned(),
            (1, true) => "Streak: 1 day, today counts".to_owned(),
            (1, false) => "Streak: 1 day, not today yet".to_owned(),
            (days, true) => format!("Streak: {days} days, today counts"),
            (days, false) => format!("Streak: {days} days, not today yet"),
        });
    }
    notes
}

pub fn build(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let first = rows(Vec::new(), checks(app));
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .menu(&menu(app, &first)?)
        .tooltip("Keymind")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHORT => super::start_short_session(app),
            OPEN => super::open_window(app),
            // Both write to the disk and draw the menu, which must not wait on this thread.
            REMINDERS => in_background(app, reminders::toggle),
            QUIET_DAY => in_background(app, reminders::toggle_quiet_day),
            QUIT => super::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                super::open_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?.set_visible(visible)
}

fn in_background(app: &AppHandle, work: fn(&AppHandle)) {
    let app = app.clone();
    thread::spawn(move || work(&app));
}

fn checks(app: &AppHandle) -> Checks {
    let Some(state) = app.try_state::<AppState>() else {
        return Checks::default();
    };
    Checks {
        reminders: state.settings.lock().is_ok_and(|found| found.reminders),
        quiet_day: local::load(&state.paths.this_computer).is_hushed(calendar::today()),
    }
}

fn menu(app: &AppHandle, rows: &[Row]) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for row in rows {
        match row {
            Row::Item { id, text } => {
                menu.append(&MenuItem::with_id(app, *id, text, true, None::<&str>)?)?;
            }
            Row::Check {
                id,
                text,
                on,
                enabled,
            } => {
                menu.append(&CheckMenuItem::with_id(
                    app,
                    *id,
                    text,
                    *enabled,
                    *on,
                    None::<&str>,
                )?)?;
            }
            Row::Note(text) => {
                menu.append(&MenuItem::new(app, text, false, None::<&str>)?)?;
            }
            Row::Line => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

pub fn exists(app: &AppHandle) -> bool {
    app.tray_by_id(TRAY).is_some()
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_visible(visible);
    }
}

/// Reads the numbers and draws them. False when the statistics could not be read.
pub fn read_status(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    let Ok(settings) = state.settings.lock().map(|settings| *settings) else {
        return false;
    };
    state
        .projector
        .read(|connection| status(connection, &settings, calendar::today()))
        .map(|notes| draw(app, notes))
        .is_ok()
}

/// The same from the projector thread after a pass, on its own connection.
pub fn after_pass(app: &AppHandle, connection: &Connection, settings: &Settings) {
    if let Ok(notes) = status(connection, settings, calendar::today()) {
        draw(app, notes);
    }
}

fn status(
    connection: &Connection,
    settings: &Settings,
    today: Date,
) -> Result<Vec<String>, ProjectorError> {
    let practice = daily_practice(connection)?;
    let today_ms = practice.get(&today).copied().unwrap_or(0.0);
    let streak = streak(&practice, today, settings.streak_freeze);
    Ok(notes(settings, today_ms, streak))
}

/// Draws the menu after a click on one of its checks. Windows has already changed the mark of the
/// clicked one, so what was drawn before is no guide.
pub fn redraw(app: &AppHandle) {
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    if let Ok(mut drawn) = shell.rows.lock() {
        drawn.clear();
    }
    let notes = shell.notes.lock().map(|notes| notes.clone());
    draw(app, notes.unwrap_or_default());
}

/// Never called on the main thread: a change of the menu waits for that thread.
fn draw(app: &AppHandle, notes: Vec<String>) {
    // Before the tray exists there is nothing to draw on, and the clock looks again soon.
    let (Some(tray), Some(shell)) = (app.tray_by_id(TRAY), app.try_state::<Shell>()) else {
        return;
    };
    if let Ok(mut kept) = shell.notes.lock() {
        kept.clone_from(&notes);
    }
    let next = rows(notes, checks(app));
    let Ok(mut drawn) = shell.rows.lock() else {
        return;
    };
    if *drawn != next
        && let Ok(menu) = menu(app, &next)
        && tray.set_menu(Some(menu)).is_ok()
    {
        *drawn = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streak_of(days: u32, today: bool) -> Streak {
        Streak {
            days,
            longest: days,
            freezes: 0,
            today,
        }
    }

    #[test]
    fn the_notes_say_the_goal_and_the_streak() {
        let settings = Settings {
            goal_minutes: 20,
            ..Settings::default()
        };
        assert_eq!(
            notes(&settings, 12.9 * MS_PER_MINUTE, streak_of(23, true)),
            ["Today: 12 of 20 min", "Streak: 23 days, today counts"]
        );
        assert_eq!(
            notes(&settings, 20.0 * MS_PER_MINUTE, streak_of(1, false)),
            ["Today: 20 min, goal met", "Streak: 1 day, not today yet"]
        );
        assert_eq!(
            notes(&settings, 0.0, streak_of(0, false)),
            ["Today: 0 of 20 min", "No streak yet"]
        );
    }

    #[test]
    fn the_policies_hide_their_notes() {
        let no_streaks = Settings {
            streaks: false,
            ..Settings::default()
        };
        assert_eq!(
            notes(&no_streaks, 0.0, streak_of(3, false)),
            ["Today: 0 of 15 min"]
        );
        let clean = Settings {
            gamification: false,
            ..Settings::default()
        };
        assert!(notes(&clean, 0.0, streak_of(3, false)).is_empty());
    }

    #[test]
    fn a_menu_without_notes_has_no_empty_group() {
        let checks = Checks::default();
        let menu = rows(Vec::new(), checks);
        assert_eq!(menu.iter().filter(|row| **row == Row::Line).count(), 2);
        let with = rows(vec!["Today: 0 of 15 min".to_owned()], checks);
        assert_eq!(with.iter().filter(|row| **row == Row::Line).count(), 3);
        assert!(matches!(with.last(), Some(Row::Item { id: QUIT, .. })));
    }

    #[test]
    fn a_quiet_day_means_nothing_without_reminders() {
        let quiet = |reminders| {
            rows(
                Vec::new(),
                Checks {
                    reminders,
                    quiet_day: true,
                },
            )
            .into_iter()
            .find_map(|row| match row {
                Row::Check {
                    id: QUIET_DAY,
                    on,
                    enabled,
                    ..
                } => Some((on, enabled)),
                _ => None,
            })
        };
        assert_eq!(quiet(true), Some((true, true)));
        assert_eq!(quiet(false), Some((false, false)));
    }
}
