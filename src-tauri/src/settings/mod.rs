//! User settings. The journal holds the truth as `settings_changed` events, and `settings.json` is
//! only a cache of the result that can be rebuilt from them at any time.

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, Time};

use crate::journal::event::SettingsChanged;
use crate::journal::{Event, EventBody, JournalError, read_dir};

/// What a wrong key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnError {
    #[default]
    Continue,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackspacePolicy {
    #[default]
    Allowed,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    /// Follows Windows. The UI resolves it, since the webview is what knows the current scheme.
    #[default]
    System,
}

/// The airbrushed figure behind the screens (ADR-0021). The typing screen never moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperFigure {
    /// Moves slowly and leans to the pointer.
    #[default]
    Live,
    /// Drawn once, which saves power.
    Still,
}

/// The figure behind the text of a session (ADR-0022).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypingFigure {
    /// The one that stands for the mode.
    #[default]
    Mode,
    Sphere,
    Halo,
    Petals,
    Fan,
    Rings,
    Glow,
    Ribbons,
    Dunes,
    Stripes,
    Curtains,
}

/// The colour of that figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypingColour {
    /// The one the figure usually has.
    #[default]
    Figure,
    Amber,
    Blue,
    Lilac,
    Coral,
    Teal,
}

/// How letters open in the adaptive mode (ADR-0010).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetterPolicy {
    /// By frequency, as the open ones are learned.
    #[default]
    Gradual,
    /// Every letter from the start.
    All,
}

/// Who types the indent of a code line (ADR-0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeIndents {
    /// The cursor moves past it after Enter, as in an editor.
    #[default]
    Auto,
    Typed,
}

/// What a typed indent is made of. It changes nothing while indents are automatic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeIndentWith {
    #[default]
    Spaces,
    Tabs,
}

/// How the time of a reminder is chosen (ADR-0024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderWhen {
    #[default]
    Fixed,
    /// The usual start of the last practice days.
    Smart,
}

/// A time of day to the minute, written "08:30".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ClockTime(u16);

impl ClockTime {
    const fn new(hour: u16, minute: u16) -> Self {
        Self(hour * 60 + minute)
    }

    pub fn of(time: Time) -> Self {
        Self::new(u16::from(time.hour()), u16::from(time.minute()))
    }

    /// Halfway from one to the other.
    pub fn between(a: Self, b: Self) -> Self {
        Self((a.0 + b.0) / 2)
    }
}

impl fmt::Display for ClockTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl From<ClockTime> for String {
    fn from(time: ClockTime) -> Self {
        time.to_string()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("not a time of day")]
pub struct NotATime;

impl FromStr for ClockTime {
    type Err = NotATime;

    fn from_str(text: &str) -> Result<Self, NotATime> {
        let two = |part: &str| {
            (part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse::<u16>().ok())
                .flatten()
        };
        match text.split_once(':').map(|(h, m)| (two(h), two(m))) {
            Some((Some(hour @ 0..=23), Some(minute @ 0..=59))) => Ok(Self::new(hour, minute)),
            _ => Err(NotATime),
        }
    }
}

impl TryFrom<String> for ClockTime {
    type Error = NotATime;

    fn try_from(text: String) -> Result<Self, NotATime> {
        text.parse()
    }
}

/// Missing keys take their default, so old caches and journals keep working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on_error: OnError,
    pub backspace: BackspacePolicy,
    pub theme: Theme,
    pub paper_figure: PaperFigure,
    /// The figure shows an import, a rebuild, an error or a reward (ADR-0022). The words that say the
    /// same do not depend on it.
    pub reactions: bool,
    pub typing_figure: TypingFigure,
    pub typing_colour: TypingColour,
    /// WPM, accuracy and elapsed time on the typing screen. A time limit always shows.
    pub live_figures: bool,
    /// The first-launch step is done. It needs its own flag, because choosing the value that is
    /// already set writes no event, so the theme alone cannot tell.
    pub theme_chosen: bool,
    pub letters: LetterPolicy,
    /// The decision model may choose adaptive sessions once its check passed (ADR-0031).
    pub ml_brain: bool,
    /// It takes turns with the heuristic, so their results can be compared.
    pub compare_brains: bool,
    /// The first-launch test is done, taken or skipped. A test that was typed also leaves a
    /// session, but a skipped one leaves only this.
    pub test_done: bool,
    /// XP, levels and rewards. Off is the clean mode: nothing of them shows and nothing is granted,
    /// while XP still counts in the background (ADR-0013).
    pub gamification: bool,
    /// Rewards move in and out. Off, they appear and leave without motion.
    pub reward_animations: bool,
    /// The streak shows. Off, it is still counted, so turning it back on shows the true number.
    pub streaks: bool,
    /// A freeze saves a missed day. Off, the streak is counted without freezes over all history.
    pub streak_freeze: bool,
    /// Weekly events (ADR-0020). Off, no session earns their extra XP and no task of theirs is
    /// granted; XP already earned stays.
    pub events: bool,
    /// The daily goal, in minutes of practice.
    pub goal_minutes: u32,
    /// The weekly goal, in sessions.
    pub goal_sessions: u32,
    pub code_indents: CodeIndents,
    pub code_indent_with: CodeIndentWith,
    /// Typing an opening bracket also places its closing one. Off by default, unlike the other
    /// policies: closing brackets are what the code mode is there to train (ADR-0015).
    pub code_brackets: bool,
    /// Line ends, indent dots and darker symbols on the typing screen.
    pub code_symbols: bool,
    /// Closing the window keeps the app in the tray (ADR-0023). Off, it ends the app.
    pub tray: bool,
    /// Windows starts the app, in the tray and without a window.
    pub autostart: bool,
    /// One notification on a day without enough practice (ADR-0024).
    pub reminders: bool,
    pub reminder_when: ReminderWhen,
    /// The fixed time, which also stands in while there is no habit to follow.
    pub reminder_time: ClockTime,
    /// Hours without reminders. They may run past midnight.
    pub quiet_hours: bool,
    pub quiet_from: ClockTime,
    pub quiet_to: ClockTime,
    /// One tip after a session (ADR-0025). The clean mode keeps it: it is no reward.
    pub tips: bool,
}

/// The goals the editor allows, so a typo cannot set a goal of a million minutes.
pub const GOAL_MINUTES: std::ops::RangeInclusive<u32> = 1..=600;
pub const GOAL_SESSIONS: std::ops::RangeInclusive<u32> = 1..=100;

impl Default for Settings {
    fn default() -> Self {
        Self {
            on_error: OnError::default(),
            backspace: BackspacePolicy::default(),
            theme: Theme::default(),
            paper_figure: PaperFigure::default(),
            reactions: true,
            typing_figure: TypingFigure::default(),
            typing_colour: TypingColour::default(),
            live_figures: true,
            theme_chosen: false,
            letters: LetterPolicy::default(),
            ml_brain: true,
            compare_brains: true,
            test_done: false,
            gamification: true,
            reward_animations: true,
            streaks: true,
            streak_freeze: true,
            events: true,
            goal_minutes: 15,
            goal_sessions: 5,
            code_indents: CodeIndents::default(),
            code_indent_with: CodeIndentWith::default(),
            code_brackets: false,
            code_symbols: true,
            tray: true,
            autostart: true,
            reminders: true,
            reminder_when: ReminderWhen::default(),
            reminder_time: ClockTime::new(12, 0),
            quiet_hours: true,
            quiet_from: ClockTime::new(22, 0),
            quiet_to: ClockTime::new(8, 0),
            tips: true,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("unknown setting or value: {key} = {value}")]
    Invalid { key: String, value: Value },
    #[error(transparent)]
    Journal(#[from] JournalError),
    #[error("could not encode the settings: {0}")]
    Encode(#[from] serde_json::Error),
    #[error("could not format the current time: {0}")]
    Clock(#[from] time::error::Format),
}

impl Settings {
    /// Returns these settings with one key changed, or `None` if the key or value is not valid.
    pub fn with(&self, key: &str, value: &Value) -> Option<Self> {
        let Ok(Value::Object(mut map)) = serde_json::to_value(self) else {
            return None;
        };
        if !map.contains_key(key) {
            return None;
        }
        map.insert(key.to_owned(), value.clone());
        let next: Self = serde_json::from_value(Value::Object(map)).ok()?;
        next.valid().then_some(next)
    }

    fn valid(&self) -> bool {
        GOAL_MINUTES.contains(&self.goal_minutes) && GOAL_SESSIONS.contains(&self.goal_sessions)
    }

    /// Replays changes in time order, so the latest one wins on every key. Changes this version
    /// does not understand are skipped.
    pub fn from_changes(mut changes: Vec<SettingsChanged>) -> Self {
        changes.sort_by_key(|change| moment_us(&change.ts));
        changes.iter().fold(Self::default(), |settings, change| {
            settings.with(&change.key, &change.new).unwrap_or(settings)
        })
    }

    fn value_of(&self, key: &str) -> Value {
        match serde_json::to_value(self) {
            Ok(Value::Object(map)) => map.get(key).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }
}

/// Settings about the computer and not about the user, so the ones of other computers do not count
/// (ADR-0026).
const OF_THIS_COMPUTER: [&str; 3] = ["autostart", "tray", "paper_figure"];

/// The last change of a setting on one device, as the projector keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    pub key: String,
    pub device: String,
    pub ts_us: i64,
    pub value: Value,
}

/// When settings were changed here since the start. The projector may not have read such a change
/// yet, and an older value from the journals must not take it back.
#[derive(Debug, Default)]
pub struct Recent(Mutex<HashMap<String, i64>>);

impl Recent {
    pub fn record(&self, key: &str, now: OffsetDateTime) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), micros(now));
    }

    fn is_older(&self, change: &Latest) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&change.key)
            .is_some_and(|own| change.ts_us < *own)
    }
}

fn micros(moment: OffsetDateTime) -> i64 {
    i64::try_from(moment.unix_timestamp_nanos().div_euclid(1000)).unwrap_or(i64::MAX)
}

/// The moment of an RFC 3339 text. Times are compared as moments, because the text of an earlier one
/// can sort later.
pub fn moment_us(ts: &str) -> Option<i64> {
    OffsetDateTime::parse(ts, &Rfc3339).ok().map(micros)
}

/// The settings after the journals of all devices, the latest change of each winning. A setting that
/// nobody changed stays as it is.
pub fn follow(
    current: &Settings,
    mut changes: Vec<Latest>,
    own_device: &str,
    recent: &Recent,
) -> Settings {
    changes.retain(|change| {
        (change.device == own_device || !OF_THIS_COMPUTER.contains(&change.key.as_str()))
            && !recent.is_older(change)
    });
    changes.sort_by(|a, b| (a.ts_us, &a.device).cmp(&(b.ts_us, &b.device)));
    changes.iter().fold(*current, |settings, change| {
        settings
            .with(&change.key, &change.value)
            .unwrap_or(settings)
    })
}

/// Names of the settings that differ.
pub fn changed_keys(before: &Settings, after: &Settings) -> Vec<String> {
    match (serde_json::to_value(before), serde_json::to_value(after)) {
        (Ok(Value::Object(before)), Ok(Value::Object(after))) => after
            .into_iter()
            .filter(|(key, value)| before.get(key) != Some(value))
            .map(|(key, _)| key)
            .collect(),
        _ => Vec::new(),
    }
}

/// Builds the event for a change. `None` means the value is already set, so nothing has to be
/// journaled.
pub fn change_event(
    current: &Settings,
    key: &str,
    value: &Value,
    now: OffsetDateTime,
) -> Result<Option<(Settings, Event)>, SettingsError> {
    let invalid = || SettingsError::Invalid {
        key: key.to_owned(),
        value: value.clone(),
    };
    let next = current.with(key, value).ok_or_else(invalid)?;
    if next == *current {
        return Ok(None);
    }
    let event = Event::new(EventBody::SettingsChanged(SettingsChanged {
        ts: now.format(&Rfc3339)?,
        key: key.to_owned(),
        old: current.value_of(key),
        new: value.clone(),
    }));
    Ok(Some((next, event)))
}

/// The first-launch steps still to show. None for someone who already has sessions here or from
/// another computer. If the journal cannot be read there are none, because no step is a reason to
/// stand in the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct FirstRun {
    pub theme: bool,
    pub test: bool,
}

pub fn first_run(settings: &Settings, journal_root: &Path) -> FirstRun {
    if !matches!(any_session(journal_root), Ok(false)) {
        return FirstRun::default();
    }
    FirstRun {
        theme: !settings.theme_chosen,
        test: !settings.test_done,
    }
}

/// Stops at the first session, and a journal without sessions holds only a few settings events, so
/// this stays short at any journal size.
fn any_session(journal_root: &Path) -> std::io::Result<bool> {
    let devices = match fs::read_dir(journal_root) {
        Ok(devices) => devices,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    for device in devices {
        let device = device?.path();
        if !device.is_dir() {
            continue;
        }
        for file in fs::read_dir(&device)? {
            let file = file?.path();
            if file.extension().is_some_and(|ext| ext == "jsonl") {
                for line in BufReader::new(fs::File::open(&file)?).split(b'\n') {
                    if contains(&line?, b"\"session_started\"") {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

fn contains(line: &[u8], needle: &[u8]) -> bool {
    line.windows(needle.len()).any(|part| part == needle)
}

/// Reads the cache, and rebuilds it from the journal when it is missing or damaged.
pub fn load(cache: &Path, journal_dir: &Path) -> Result<Settings, SettingsError> {
    if let Some(settings) = fs::read(cache)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    {
        return Ok(settings);
    }
    let mut changes = Vec::new();
    read_dir(journal_dir, &mut |event| {
        if let EventBody::SettingsChanged(change) = event.body {
            changes.push(change);
        }
    })?;
    let settings = Settings::from_changes(changes);
    // The cache only saves time, so a failure to write it changes nothing.
    let _ = save_cache(cache, &settings);
    Ok(settings)
}

/// Writes through a temporary file, so a crash cannot leave half a cache.
pub fn save_cache(cache: &Path, settings: &Settings) -> std::io::Result<()> {
    let mut temporary = PathBuf::from(cache);
    temporary.set_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(&temporary, cache)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use time::macros::{date, datetime};

    use super::*;
    use crate::journal::JournalWriter;

    fn change(ts: &str, key: &str, new: Value) -> SettingsChanged {
        SettingsChanged {
            ts: ts.to_owned(),
            key: key.to_owned(),
            old: Value::Null,
            new,
        }
    }

    fn latest(key: &str, device: &str, ts: &str, value: Value) -> Latest {
        Latest {
            key: key.to_owned(),
            device: device.to_owned(),
            ts_us: moment_us(ts).unwrap(),
            value,
        }
    }

    #[test]
    fn the_latest_change_of_any_computer_wins() {
        let changes = vec![
            // Later as a moment, although its text sorts first.
            latest("theme", "b", "2026-12-31T09:00:00-05:00", json!("dark")),
            latest("theme", "a", "2026-12-31T12:00:00Z", json!("light")),
            latest("goal_minutes", "b", "2026-12-30T12:00:00Z", json!(30)),
        ];
        let settings = follow(&Settings::default(), changes, "a", &Recent::default());
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.goal_minutes, 30);
        assert_eq!(
            changed_keys(&Settings::default(), &settings),
            ["goal_minutes", "theme"]
        );
    }

    #[test]
    fn settings_of_a_computer_stay_with_it() {
        let changes = |device: &str| {
            vec![
                latest("autostart", device, "2026-12-31T12:00:00Z", json!(false)),
                latest("tray", device, "2026-12-31T12:00:00Z", json!(false)),
                latest(
                    "paper_figure",
                    device,
                    "2026-12-31T12:00:00Z",
                    json!("still"),
                ),
            ]
        };
        let current = Settings::default();
        assert_eq!(
            follow(&current, changes("b"), "a", &Recent::default()),
            current
        );
        let own = follow(&current, changes("a"), "a", &Recent::default());
        assert!(!own.autostart && !own.tray);
        assert_eq!(own.paper_figure, PaperFigure::Still);
        for key in OF_THIS_COMPUTER {
            assert_ne!(current.value_of(key), Value::Null, "{key} is a setting");
        }
    }

    #[test]
    fn a_change_the_projector_has_not_read_is_not_taken_back() {
        let recent = Recent::default();
        recent.record("tips", datetime!(2026-12-31 12:00 UTC));
        let current = Settings {
            tips: false,
            ..Settings::default()
        };
        let older = latest("tips", "a", "2026-12-31T11:59:00Z", json!(true));
        assert!(!follow(&current, vec![older], "a", &recent).tips);
        let newer = latest("tips", "b", "2026-12-31T12:01:00Z", json!(true));
        assert!(follow(&current, vec![newer], "a", &recent).tips);
    }

    #[test]
    fn a_value_from_a_later_version_leaves_the_one_before() {
        let changes = vec![
            latest("theme", "a", "2026-12-31T11:00:00Z", json!("dark")),
            latest("theme", "b", "2026-12-31T12:00:00Z", json!("sepia")),
            latest("scent", "b", "2026-12-31T12:00:00Z", json!("lemon")),
        ];
        let settings = follow(&Settings::default(), changes, "a", &Recent::default());
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn the_defaults_are_the_policies_from_the_spec() {
        let settings = Settings::default();
        assert_eq!(settings.on_error, OnError::Continue);
        assert_eq!(settings.backspace, BackspacePolicy::Allowed);
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.paper_figure, PaperFigure::Live);
        assert!(settings.reactions);
        assert_eq!(settings.typing_figure, TypingFigure::Mode);
        assert_eq!(settings.typing_colour, TypingColour::Figure);
        assert!(settings.live_figures);
        assert!(!settings.theme_chosen);
        assert_eq!(settings.letters, LetterPolicy::Gradual);
        assert!(settings.gamification);
        assert!(settings.reward_animations);
        assert!(settings.streaks);
        assert!(settings.streak_freeze);
        assert!(settings.events);
        assert_eq!((settings.goal_minutes, settings.goal_sessions), (15, 5));
        assert_eq!(settings.code_indents, CodeIndents::Auto);
        assert_eq!(settings.code_indent_with, CodeIndentWith::Spaces);
        assert!(!settings.code_brackets, "the one policy off by default");
        assert!(settings.code_symbols);
        assert!(settings.tray);
        assert!(settings.autostart);
        assert!(settings.reminders);
        assert_eq!(settings.reminder_when, ReminderWhen::Fixed);
        assert_eq!(settings.reminder_time.to_string(), "12:00");
        assert!(settings.quiet_hours);
        assert_eq!(settings.value_of("quiet_from"), json!("22:00"));
        assert_eq!(settings.value_of("quiet_to"), json!("08:00"));
        assert!(settings.tips);
        assert!(settings.ml_brain && settings.compare_brains);
    }

    #[test]
    fn a_time_of_day_is_written_and_read_the_same_way() {
        let settings = Settings::default();
        let evening = settings.with("reminder_time", &json!("19:05")).unwrap();
        assert_eq!(evening.value_of("reminder_time"), json!("19:05"));
        for wrong in ["24:00", "12:60", "9:00", "12:00:00", "+1:00", "", "noon"] {
            assert!(
                settings.with("reminder_time", &json!(wrong)).is_none(),
                "{wrong}"
            );
        }
        assert!(settings.with("reminder_time", &json!(720)).is_none());
    }

    #[test]
    fn a_goal_out_of_range_is_rejected() {
        let settings = Settings::default();
        assert_eq!(
            settings
                .with("goal_minutes", &json!(30))
                .unwrap()
                .goal_minutes,
            30
        );
        assert!(settings.with("goal_minutes", &json!(0)).is_none());
        assert!(settings.with("goal_minutes", &json!(601)).is_none());
        assert!(settings.with("goal_sessions", &json!(-1)).is_none());
        assert!(settings.with("goal_sessions", &json!(2.5)).is_none());
    }

    #[test]
    fn the_code_policies_take_their_own_values_only() {
        let settings = Settings::default();
        let typed = settings.with("code_indents", &json!("typed")).unwrap();
        assert_eq!(typed.code_indents, CodeIndents::Typed);
        let tabs = typed.with("code_indent_with", &json!("tabs")).unwrap();
        assert_eq!(tabs.code_indent_with, CodeIndentWith::Tabs);
        assert!(tabs.with("code_indent_with", &json!("both")).is_none());
        assert!(tabs.with("code_brackets", &json!("on")).is_none());
    }

    #[test]
    fn the_figure_is_live_or_still() {
        let settings = Settings::default();
        let still = settings.with("paper_figure", &json!("still")).unwrap();
        assert_eq!(still.paper_figure, PaperFigure::Still);
        assert!(still.with("paper_figure", &json!("off")).is_none());
    }

    #[test]
    fn the_typing_figure_and_its_colour_are_chosen_apart() {
        let settings = Settings::default();
        let dunes = settings.with("typing_figure", &json!("dunes")).unwrap();
        assert_eq!(dunes.typing_figure, TypingFigure::Dunes);
        assert_eq!(dunes.typing_colour, TypingColour::Figure);
        let teal = dunes.with("typing_colour", &json!("teal")).unwrap();
        assert_eq!(teal.typing_colour, TypingColour::Teal);
        assert!(teal.with("typing_figure", &json!("teal")).is_none());
        assert!(teal.with("typing_colour", &json!("mode")).is_none());
    }

    #[test]
    fn with_changes_one_key_and_rejects_nonsense() {
        let settings = Settings::default();
        assert_eq!(
            settings.with("on_error", &json!("stop")).unwrap().on_error,
            OnError::Stop
        );
        assert!(settings.with("on_error", &json!("maybe")).is_none());
        assert!(settings.with("no_such_key", &json!("stop")).is_none());
    }

    #[test]
    fn the_latest_change_wins_regardless_of_file_order() {
        let settings = Settings::from_changes(vec![
            change("2026-11-04T10:00:00Z", "theme", json!("light")),
            change("2026-11-04T09:00:00Z", "theme", json!("dark")),
            change("2026-11-04T09:30:00Z", "on_error", json!("stop")),
        ]);
        assert_eq!(settings.theme, Theme::Light);
        assert_eq!(settings.on_error, OnError::Stop);
    }

    #[test]
    fn a_change_from_a_newer_version_is_skipped() {
        let settings = Settings::from_changes(vec![
            change("2026-11-04T09:00:00Z", "theme", json!("dark")),
            change("2026-11-04T10:00:00Z", "theme", json!("solarized")),
            change("2026-11-04T10:00:00Z", "sparkles", json!(true)),
        ]);
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn the_system_theme_is_a_valid_value() {
        let settings = Settings::default().with("theme", &json!("system")).unwrap();
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.value_of("theme"), json!("system"));
    }

    #[test]
    fn a_change_event_records_old_and_new_and_a_noop_records_nothing() {
        let now = datetime!(2026-11-04 12:00 UTC);
        let (next, event) = change_event(&Settings::default(), "theme", &json!("dark"), now)
            .unwrap()
            .unwrap();
        assert_eq!(next.theme, Theme::Dark);
        let EventBody::SettingsChanged(body) = event.body else {
            panic!("wrong event type");
        };
        assert_eq!(body.old, json!("system"));
        assert_eq!(body.new, json!("dark"));
        assert_eq!(body.ts, "2026-11-04T12:00:00Z");

        assert!(
            change_event(&Settings::default(), "theme", &json!("system"), now)
                .unwrap()
                .is_none()
        );
        assert!(change_event(&Settings::default(), "theme", &json!(3), now).is_err());
    }

    #[test]
    fn without_a_cache_the_settings_are_rebuilt_from_the_journal() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("journal");
        let cache = dir.path().join("settings.json");
        let now = datetime!(2026-11-04 12:00 UTC);
        let (_, event) = change_event(&Settings::default(), "on_error", &json!("stop"), now)
            .unwrap()
            .unwrap();
        JournalWriter::new(&journal)
            .append(date!(2026 - 11 - 04), &[event])
            .unwrap();

        let rebuilt = load(&cache, &journal).unwrap();
        assert_eq!(rebuilt.on_error, OnError::Stop);
        assert!(cache.exists(), "the rebuild writes the cache");

        // A damaged cache takes the same way back.
        fs::write(&cache, b"{broken").unwrap();
        assert_eq!(load(&cache, &journal).unwrap().on_error, OnError::Stop);
    }

    #[test]
    fn each_step_is_asked_for_until_answered_and_only_without_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("journal");
        let settings = Settings::default();
        let both = FirstRun {
            theme: true,
            test: true,
        };
        assert_eq!(first_run(&settings, &root), both, "no journal yet");

        let device = root.join("device-a");
        fs::create_dir_all(&device).unwrap();
        fs::write(
            device.join("2026-11-05.jsonl"),
            "{\"type\":\"settings_changed\"}\n",
        )
        .unwrap();
        assert_eq!(first_run(&settings, &root), both, "only settings so far");

        let themed = Settings {
            theme_chosen: true,
            ..settings
        };
        assert_eq!(
            first_run(&themed, &root),
            FirstRun {
                theme: false,
                test: true
            },
            "closed before the test"
        );
        let skipped = Settings {
            test_done: true,
            ..themed
        };
        assert_eq!(first_run(&skipped, &root), FirstRun::default());

        let other = root.join("device-b");
        fs::create_dir_all(&other).unwrap();
        fs::write(
            other.join("2026-11-05.jsonl"),
            "{\"type\":\"session_started\"}\n",
        )
        .unwrap();
        assert_eq!(
            first_run(&settings, &root),
            FirstRun::default(),
            "another computer counts"
        );
    }

    #[test]
    fn a_missing_key_in_the_cache_takes_its_default() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("settings.json");
        fs::write(&cache, br#"{"theme":"dark"}"#).unwrap();
        let settings = load(&cache, &dir.path().join("journal")).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.on_error, OnError::Continue);
    }
}
