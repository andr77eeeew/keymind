//! Brings the reminders to the screen (ADR-0024): reads the day, asks `rules::reminders` and shows
//! the notification. The clock of the shell calls `look` once a minute.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use time::{Date, Duration};

use super::{WINDOW, local, notify, tray};
use crate::brain::LAYOUT;
use crate::brain::heuristic::{Choice, choose};
use crate::brain::model::PRIOR_SAMPLES;
use crate::commands::{self, AppState};
use crate::projector::model::knowledge;
use crate::projector::progress::{daily_practice, first_starts};
use crate::rules::calendar::{self, day_id};
use crate::rules::reminders::{
    HABIT_ENOUGH, Moment, Plan, Standing, Words, may_show, usual_start, words,
};
use crate::rules::streak::streak;
use crate::settings::{ClockTime, LetterPolicy, ReminderWhen, Settings};

/// Shows the reminder of today when its time has come. While the statistics cannot be read, it
/// waits for the next look.
pub fn look(app: &AppHandle, awake: Duration) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Ok(settings) = state.settings.lock().map(|settings| *settings) else {
        return;
    };
    let now = calendar::now();
    let today = now.date();
    let computer = local::load(&state.paths.this_computer);
    if !settings.reminders || computer.is_reminded(today) || computer.is_hushed(today) {
        return;
    }
    let Ok(usual) = usual(&state, &settings, today) else {
        return;
    };
    let moment = Moment {
        now: ClockTime::of(now.time()),
        awake,
        window_active: app
            .get_webview_window(WINDOW)
            .is_some_and(|window| window.is_focused().unwrap_or(false)),
    };
    if !may_show(Plan::new(&settings, usual), moment) {
        return;
    }
    let Some(standing) = standing(&state, &settings, today) else {
        return;
    };
    let Some(words) = words(&settings, &standing) else {
        return;
    };
    // Remembered first: if the file cannot be written, the reminder would come every minute.
    let day = day_id(today);
    if local::update(&state.paths.this_computer, |computer| {
        computer.reminded = Some(day);
    })
    .is_ok()
    {
        notify::show(app, &words, super::start_short_session);
    }
}

/// The usual start, read only when the settings ask for it.
fn usual(state: &AppState, settings: &Settings, today: Date) -> Result<Option<ClockTime>, ()> {
    if settings.reminder_when != ReminderWhen::Smart {
        return Ok(None);
    }
    state
        .projector
        .read(|connection| first_starts(connection, today))
        .map(usual_start)
        .map_err(|_| ())
}

fn standing(state: &AppState, settings: &Settings, today: Date) -> Option<Standing> {
    let (practice, knowledge) = state
        .projector
        .read(|connection| Ok((daily_practice(connection)?, knowledge(connection, LAYOUT)?)))
        .ok()?;
    // Without the word list there is no choice to name, and the plain text still works.
    let weak = state.content.letter_order().ok().and_then(|order| {
        let gradual = settings.letters == LetterPolicy::Gradual;
        weak_spot(&choose(&order, &knowledge, today.to_julian_day(), gradual))
    });
    Some(Standing {
        today_ms: practice.get(&today).copied().unwrap_or(0.0),
        streak: streak(&practice, today, settings.streak_freeze),
        weak,
    })
}

/// A transition says more than a letter. Only what has been measured is named, because a guess is
/// no weak spot.
fn weak_spot(choice: &Choice) -> Option<String> {
    let known = |pair: bool| {
        choice
            .targets
            .iter()
            .find(|target| {
                (target.gram.chars().count() > 1) == pair
                    && target.estimate.samples >= PRIOR_SAMPLES
            })
            .map(|target| target.gram.clone())
    };
    known(true).or_else(|| known(false))
}

/// What Settings says beside the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReminderState {
    /// The usual start of a practice day. Nothing before there are enough days.
    pub usual: Option<ClockTime>,
    pub days_needed: usize,
    /// The minute the reminder comes at the earliest, or nothing when quiet hours cover the rest of
    /// the day.
    pub earliest: Option<ClockTime>,
}

pub fn state(state: &AppState) -> Result<ReminderState, commands::CommandError> {
    let settings = *state
        .settings
        .lock()
        .map_err(|_| commands::CommandError::SettingsLocked)?;
    let usual = usual_start(
        state
            .projector
            .read(|connection| first_starts(connection, calendar::today()))?,
    );
    Ok(ReminderState {
        usual,
        days_needed: HABIT_ENOUGH,
        earliest: Plan::new(&settings, usual).earliest(),
    })
}

/// The check in the tray. It changes the setting, so an open window hears of it.
pub fn toggle(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(on) = state.settings.lock().map(|settings| settings.reminders)
        && let Ok(settings) = commands::change_setting(app, &state, "reminders", &(!on).into())
    {
        let _ = app.emit("settings-changed", settings);
    } else {
        // Windows has moved the mark already, so it is put back.
        tray::redraw(app);
    }
}

/// No reminder until midnight, on this computer. A second click takes it back.
pub fn toggle_quiet_day(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        let today = calendar::today();
        let _ = local::update(&state.paths.this_computer, |computer| {
            computer.quiet_day = (!computer.is_hushed(today)).then(|| day_id(today));
        });
    }
    tray::redraw(app);
}

/// Says once that closing the window did not end the app.
pub fn tell_still_running(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let mut first = false;
    let saved = local::update(&state.paths.this_computer, |computer| {
        first = !computer.tray_explained;
        computer.tray_explained = true;
    });
    if first && saved.is_ok() {
        let words = Words {
            title: "Keymind is still running".to_owned(),
            body: "It waits in the tray. Quit is in the menu of its icon.".to_owned(),
        };
        notify::show(app, &words, super::open_window);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::brain::heuristic::Knowledge;
    use crate::brain::model::Trace;

    fn trace(samples: f64, ms: f64) -> Trace {
        Trace {
            half_life: 3.0,
            last_day: 0,
            samples,
            sum_ms: samples * ms,
            sum_sq_ms: samples * ms * ms,
            presses: samples,
            errors: 0.0,
            mastered: false,
            total_samples: samples as i64,
        }
    }

    #[test]
    fn only_a_measured_spot_is_named_and_a_transition_first() {
        let order: Vec<char> = ('a'..='z').collect();
        let nothing = choose(&order, &Knowledge::default(), 0, false);
        assert_eq!(weak_spot(&nothing), None);

        let mut keys: HashMap<char, Trace> =
            order.iter().map(|c| (*c, trace(200.0, 150.0))).collect();
        keys.insert('a', trace(200.0, 600.0));
        let mut knowledge = Knowledge {
            keys,
            ..Knowledge::default()
        };
        let letter = choose(&order, &knowledge, 0, false);
        assert_eq!(weak_spot(&letter).as_deref(), Some("a"));

        knowledge.pairs.insert(('e', 'a'), trace(60.0, 900.0));
        let pair = choose(&order, &knowledge, 0, false);
        assert_eq!(weak_spot(&pair).as_deref(), Some("ea"));
    }
}
