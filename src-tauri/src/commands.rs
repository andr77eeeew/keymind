//! Thin Tauri commands. They translate between the UI bridge and pure logic and hold no logic of
//! their own. Anything that touches the disk runs on a blocking thread, so a slow disk can never
//! hold up the UI.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Serialize, Serializer};
use serde_json::Value;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};
use time::OffsetDateTime;

use crate::archive::{self, ArchiveError, Imported};
use crate::brain::check::Check;
use crate::brain::compare::{Comparison, LOOK_EVERY, LOOKS, Week};
use crate::brain::gram::Language;
use crate::brain::heuristic::{Choice, Knowledge};
use crate::brain::model::{PRIOR_SAMPLES, day_number};
use crate::brain::next::{BrainPolicies, Model, next_choice};
use crate::brain::session::{AdaptiveSession, Length, SymbolsSession, next_session, next_symbols};
use crate::brain::trainer::Trainer;
use crate::brain::{BAR_ERRORS, BAR_MS};
use crate::generator::adaptive::AdaptiveLength;
use crate::generator::starting::{self, StartingTest};
use crate::generator::{self, ContentError, ContentStore, Passage, Snippet, adaptive};
use crate::ghost::{self, Step};
use crate::imports::code::{CodeFolders, FolderError, FolderView, LangCount, OwnSnippet};
use crate::imports::{ImportError, ImportedText, Library, Normalized, normalize_text};
use crate::journal::event::{SymbolSet, TextSource};
use crate::journal::{Event, EventBody, JournalError, JournalService, ServiceError};
use crate::projector::challenges::{self, ChallengeView, Race, RecentGhost, SessionChallenge};
use crate::projector::history::{self, Sides};
use crate::projector::progress::{self, Policies, Progress};
use crate::projector::queries::{self, KeyRow, LastSetup, SessionRow, SessionXp, StatsOverview};
use crate::projector::tips;
use crate::projector::{ProjectorError, ProjectorService, ProjectorStatus};
use crate::rules::achievements::{AchievementBoard, reward_id};
use crate::rules::calendar;
use crate::rules::events::{EventBoard, mark_starts};
use crate::rules::experiments::Experiment;
use crate::rules::levels::Level;
use crate::rules::store::RuleStore;
use crate::rules::tips::Tip;
use crate::settings::{self, FirstRun, LetterPolicy, Recent, Settings, SettingsError};
use crate::shell::autostart::{self, AutostartState};
use crate::shell::reminders::{self, ReminderState};
use crate::shell::{self, LaunchAction, Shell};
use crate::stats::SessionSummary;
use crate::storage::AppPaths;
use crate::sync::{SyncError, SyncService, SyncState, SyncWith};

/// Everything the commands share.
pub struct AppState {
    pub paths: AppPaths,
    pub journal: JournalService,
    pub projector: ProjectorService,
    pub content: std::sync::Arc<ContentStore>,
    pub rules: std::sync::Arc<RuleStore>,
    pub settings: std::sync::Arc<Mutex<Settings>>,
    pub recent: std::sync::Arc<Recent>,
    pub sync: SyncService,
    pub trainer: Trainer,
}

/// Every command error reaches the UI as a plain sentence.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error(transparent)]
    Journal(#[from] ServiceError),
    #[error(transparent)]
    Content(#[from] ContentError),
    #[error(transparent)]
    Import(#[from] ImportError),
    #[error(transparent)]
    Folder(#[from] FolderError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Archive(#[from] ArchiveError),
    #[error(transparent)]
    Projector(#[from] ProjectorError),
    #[error(transparent)]
    Read(#[from] JournalError),
    #[error("the built-in content has no passage of that difficulty")]
    NoPassage,
    #[error("the built-in content has no code in that language")]
    NoSnippet,
    #[error("this version does not know that set of symbols")]
    NoSymbols,
    #[error("the settings are unavailable because an earlier change failed")]
    SettingsLocked,
    #[error("not a local date: {0}")]
    BadDate(String),
    #[error("the file could not be read: {0}")]
    BadRequest(&'static str),
    #[error("a background task failed: {0}")]
    Task(#[from] tauri::Error),
}

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

async fn blocking<T, F>(work: F) -> Result<T, CommandError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, CommandError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work).await?
}

/// Basic facts about the running core, also used by the UI as an IPC health check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
}

fn current_app_info() -> AppInfo {
    AppInfo {
        name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    current_app_info()
}

/// How often a running session lets the projector catch up, so a reward earned while typing shows
/// on the typing screen (ADR-0013).
const LIVE_CATCH_UP_EVERY: Duration = Duration::from_secs(30);

#[tauri::command]
pub async fn append_events(
    state: State<'_, AppState>,
    events: Vec<Event>,
) -> Result<(), CommandError> {
    let journal = state.journal.clone();
    let projector = state.projector.clone();
    let sync = state.sync.clone();
    let trainer = state.trainer.clone();
    let rules = state.rules.clone();
    let (rewards, weekly) = state.settings.lock().map_or((false, false), |settings| {
        (
            settings.gamification,
            settings.gamification && settings.events,
        )
    });
    blocking(move || {
        let mut events = events;
        // Only the batch that starts a session needs the event of the week, never one with keys alone.
        if starts_a_session(&events) {
            let file = weekly.then(|| rules.events().ok()).flatten();
            mark_starts(&mut events, file.as_deref());
        }
        let ended = ends_a_session(&events);
        if !ended {
            sync.typing();
            trainer.typing();
        }
        journal.append(events)?;
        if ended {
            projector.request_catch_up();
            sync.session_ended();
            trainer.session_ended();
        } else if rewards {
            // Rarely, and on the projector thread: the typing screen never waits for it.
            projector.request_live_catch_up(LIVE_CATCH_UP_EVERY);
        }
        Ok(())
    })
    .await
}

fn starts_a_session(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event.body, EventBody::SessionStarted(_)))
}

fn ends_a_session(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event.body, EventBody::SessionEnded(_)))
}

#[tauri::command]
pub async fn session_summary(
    state: State<'_, AppState>,
    sid: String,
) -> Result<Option<SessionSummary>, CommandError> {
    let journal = state.journal.clone();
    blocking(move || Ok(journal.take_summary(sid)?)).await
}

#[tauri::command]
pub fn stats_status(state: State<'_, AppState>) -> Result<ProjectorStatus, CommandError> {
    Ok(state.projector.status()?)
}

/// `from_date` is the local `YYYY-MM-DD` the period starts on, or nothing for all time.
#[tauri::command]
pub async fn stats_overview(
    state: State<'_, AppState>,
    from_date: Option<String>,
) -> Result<StatsOverview, CommandError> {
    let projector = state.projector.clone();
    blocking(move || {
        Ok(projector.read(|connection| queries::overview(connection, from_date.as_deref()))?)
    })
    .await
}

/// One saved session, which the tables open as a summary.
#[tauri::command]
pub async fn stats_session(
    state: State<'_, AppState>,
    sid: String,
) -> Result<Option<SessionRow>, CommandError> {
    let projector = state.projector.clone();
    blocking(move || Ok(projector.read(|connection| queries::session(connection, &sid))?)).await
}

/// The level and the XP towards the next one.
#[tauri::command]
pub async fn progress_level(state: State<'_, AppState>) -> Result<Level, CommandError> {
    let projector = state.projector.clone();
    blocking(move || Ok(projector.read(queries::level)?)).await
}

/// Level, streak, goals and quests, for Home, the summary and the Progress screen.
#[tauri::command]
pub async fn progress_overview(state: State<'_, AppState>) -> Result<Progress, CommandError> {
    let settings = *state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?;
    let policies = Policies {
        streak_freeze: settings.streak_freeze,
        goal_minutes: settings.goal_minutes,
        goal_sessions: settings.goal_sessions,
    };
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let quests = rules.quests();
        let today = calendar::today();
        Ok(projector.read(|connection| {
            progress::progress(connection, quests.as_deref(), today, policies)
        })?)
    })
    .await
}

/// The Achievements tab. `board` is `None` when the rule file has an error, which `error` names.
#[derive(Debug, Serialize)]
pub struct Achievements {
    pub board: Option<AchievementBoard>,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn achievements(state: State<'_, AppState>) -> Result<Achievements, CommandError> {
    let settings = *state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?;
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let file = match rules.achievements() {
            Ok(file) => file,
            Err(error) => {
                return Ok(Achievements {
                    board: None,
                    error: Some(error.0),
                });
            }
        };
        let today = calendar::today();
        // Without the file of events, only the earned achievements of events are missing here.
        let events = rules.events().ok();
        let board = projector.read(|connection| {
            progress::achievement_board(
                connection,
                &file,
                events.as_deref(),
                today,
                settings.streaks,
                settings.streak_freeze,
            )
        })?;
        Ok(Achievements {
            board: Some(board),
            error: None,
        })
    })
    .await
}

/// The Events tab and the event on Home. `board` is `None` when the rule file has an error, which
/// `error` names.
#[derive(Debug, Serialize)]
pub struct WeeklyEvents {
    pub board: Option<EventBoard>,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn weekly_events(state: State<'_, AppState>) -> Result<WeeklyEvents, CommandError> {
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let file = match rules.events() {
            Ok(file) => file,
            Err(error) => {
                return Ok(WeeklyEvents {
                    board: None,
                    error: Some(error.0),
                });
            }
        };
        let today = calendar::today();
        let board = projector.read(|connection| progress::event_board(connection, &file, today))?;
        Ok(WeeklyEvents {
            board: Some(board),
            error: None,
        })
    })
    .await
}

/// An achievement a session earned, for its summary.
#[derive(Debug, Serialize)]
pub struct Earned {
    pub id: String,
    pub title: String,
    pub tier: u8,
}

#[derive(Debug, Serialize)]
pub struct SummaryXp {
    #[serde(flatten)]
    pub xp: SessionXp,
    /// The achievements of `xp.achievements` that the rule file still names.
    pub earned: Vec<Earned>,
    /// The title of `xp.event`, while the rule file still names it.
    pub event_title: Option<String>,
}

/// The tip for the summary of the session that has just ended, or nothing when the data shows
/// nothing worth telling or tips are off.
#[tauri::command]
pub async fn session_tip(state: State<'_, AppState>) -> Result<Option<Tip>, CommandError> {
    let on = state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?
        .tips;
    if !on {
        return Ok(None);
    }
    let projector = state.projector.clone();
    blocking(move || {
        Ok(projector.read(|connection| tips::session_tip(connection, calendar::today()))?)
    })
    .await
}

/// The XP of one session, for its summary. `None` until the projector reaches it.
#[tauri::command]
pub async fn session_xp(
    state: State<'_, AppState>,
    sid: String,
) -> Result<Option<SummaryXp>, CommandError> {
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let Some(xp) = projector.read(|connection| queries::session_xp(connection, &sid))? else {
            return Ok(None);
        };
        // A file with an error only leaves its own achievements out.
        let (file, events) = (rules.achievements().ok(), rules.events().ok());
        let named = |id: &String| {
            let own = file
                .iter()
                .flat_map(|file| &file.achievement)
                .find(|rule| reward_id(rule) == *id)
                .map(|rule| (&rule.title, rule.tier));
            let of_event = || {
                events
                    .iter()
                    .flat_map(|file| &file.event)
                    .find(|rule| rule.achievement_id() == *id)
                    .map(|rule| (&rule.title, rule.tier))
            };
            let (title, tier) = own.or_else(of_event)?;
            Some(Earned {
                id: id.clone(),
                title: title.clone(),
                tier,
            })
        };
        let earned = xp.achievements.iter().filter_map(named).collect();
        let event_title = xp.event.as_ref().and_then(|id| {
            let rule = events.as_ref()?.event.iter().find(|rule| rule.id == *id)?;
            Some(rule.title.clone())
        });
        Ok(Some(SummaryXp {
            xp,
            earned,
            event_title,
        }))
    })
    .await
}

/// How many texts the Challenges tab lists under "Ghost".
const RECENT_GHOSTS: u32 = 5;

/// A text with a ghost, with the passage it came from when it is one.
#[derive(Debug, Serialize)]
pub struct GhostItem {
    #[serde(flatten)]
    pub ghost: RecentGhost,
    pub passage_source: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Challenges {
    /// `None` when the rule file has an error. The ghosts work without it.
    pub board: Option<Vec<ChallengeView>>,
    pub ghosts: Vec<GhostItem>,
    pub error: Option<String>,
}

/// The passage of a journaled source, for its title.
fn passage_of(source: &serde_json::Value, passages: Option<&[Passage]>) -> Option<String> {
    let id = source.get("id")?.as_str()?;
    if source.get("kind")?.as_str()? != "passage" {
        return None;
    }
    let passage = passages?.iter().find(|passage| passage.id == id)?;
    Some(passage.source.clone())
}

/// The Challenges tab.
#[tauri::command]
pub async fn challenges(state: State<'_, AppState>) -> Result<Challenges, CommandError> {
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    let content = state.content.clone();
    blocking(move || {
        let (board, error) = match rules.challenges() {
            Ok(file) => (
                Some(projector.read(|connection| challenges::challenge_board(connection, &file))?),
                None,
            ),
            Err(error) => (None, Some(error.0)),
        };
        let passages = content.passages().ok();
        let ghosts = projector
            .read(|connection| challenges::recent_ghosts(connection, RECENT_GHOSTS))?
            .into_iter()
            .map(|ghost| GhostItem {
                passage_source: passage_of(
                    &ghost.ghost.source,
                    passages.as_deref().map(Vec::as_slice),
                ),
                ghost,
            })
            .collect();
        Ok(Challenges {
            board,
            ghosts,
            error,
        })
    })
    .await
}

/// A challenge session with the title it has in the rule file today.
#[derive(Debug, Serialize)]
pub struct ChallengeOfSession {
    #[serde(flatten)]
    pub challenge: SessionChallenge,
    pub title: Option<String>,
}

/// What a summary shows beyond the numbers: the challenge result, the race, and the ghost its text
/// can be raced against.
#[derive(Debug, Serialize)]
pub struct SessionPlay {
    pub challenge: Option<ChallengeOfSession>,
    pub race: Option<Race>,
    /// The session a new race on this text would run against.
    pub ghost: Option<String>,
}

#[tauri::command]
pub async fn session_play(
    state: State<'_, AppState>,
    sid: String,
) -> Result<SessionPlay, CommandError> {
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let (challenge, race, ghost) = projector.read(|connection| {
            Ok((
                challenges::session_challenge(connection, &sid)?,
                challenges::race(connection, &sid)?,
                challenges::ghost_for(connection, &sid)?,
            ))
        })?;
        let challenge = challenge.map(|challenge| ChallengeOfSession {
            title: rules
                .challenges()
                .ok()
                .and_then(|file| file.get(&challenge.id).map(|def| def.title.clone())),
            challenge,
        });
        Ok(SessionPlay {
            challenge,
            race,
            ghost: ghost.map(|ghost| ghost.sid),
        })
    })
    .await
}

/// The ghost's run, for its marker.
#[derive(Debug, Serialize)]
pub struct GhostRun {
    pub sid: String,
    pub ts: String,
    pub wpm: f64,
    pub duration_ms: f64,
    pub trace: Vec<Step>,
}

/// Everything a race needs: the text built again and the ghost's way through it.
#[derive(Debug, Serialize)]
pub struct GhostRace {
    pub mode: String,
    pub source: serde_json::Value,
    pub text: String,
    pub passage_source: Option<String>,
    pub ghost: GhostRun,
}

/// A race on the text of session `sid`, against the best run on it. `None` when the text cannot
/// be built again as it was, such as after the word list changed.
#[tauri::command]
pub async fn ghost_race(
    state: State<'_, AppState>,
    sid: String,
) -> Result<Option<GhostRace>, CommandError> {
    let projector = state.projector.clone();
    let content = state.content.clone();
    let journal_root = state.paths.journal_root.clone();
    blocking(move || {
        let Some(best) = projector.read(|connection| challenges::ghost_for(connection, &sid))?
        else {
            return Ok(None);
        };
        let Ok(source) = serde_json::from_value::<TextSource>(best.source.clone()) else {
            return Ok(None);
        };
        let (words, chain, passages) = (content.words()?, content.chain()?, content.passages()?);
        let Some(rebuilt) = ghost::rebuild(&source, &words, &chain, &passages) else {
            return Ok(None);
        };
        let events = ghost::read_session(&journal_root.join(&best.device), &best.date, &best.sid)?;
        let text: Vec<char> = rebuilt.text.chars().collect();
        let trace = ghost::trace(&events);
        if trace.is_empty() || !ghost::text_matches(&text, &events) {
            return Ok(None);
        }
        Ok(Some(GhostRace {
            mode: best.mode,
            source: best.source,
            text: rebuilt.text,
            passage_source: rebuilt.passage.map(|passage| passage.source),
            ghost: GhostRun {
                sid: best.sid,
                ts: best.ts,
                wpm: best.wpm,
                duration_ms: best.duration_ms,
                trace,
            },
        }))
    })
    .await
}

/// The keys of a starting test on their own, for its result screen.
#[tauri::command]
pub async fn session_keys(
    state: State<'_, AppState>,
    sid: String,
) -> Result<Vec<KeyRow>, CommandError> {
    let projector = state.projector.clone();
    blocking(move || Ok(projector.read(|connection| queries::session_keys(connection, &sid))?))
        .await
}

#[tauri::command]
pub async fn last_setups(state: State<'_, AppState>) -> Result<Vec<LastSetup>, CommandError> {
    let projector = state.projector.clone();
    let device = state.paths.device.id();
    blocking(move || Ok(projector.read(|connection| queries::last_setups(connection, &device))?))
        .await
}

/// Returns at once. The UI follows the rebuild through `stats-status` events.
#[tauri::command]
pub fn rebuild_stats(state: State<'_, AppState>) {
    state.projector.request_rebuild();
}

/// The first-launch steps that come before Home.
#[tauri::command]
pub async fn first_run(state: State<'_, AppState>) -> Result<FirstRun, CommandError> {
    let settings = *state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?;
    let root = state.paths.journal_root.clone();
    blocking(move || Ok(settings::first_run(&settings, &root))).await
}

#[tauri::command]
pub async fn generate_words(
    state: State<'_, AppState>,
    pool: u32,
    count: u32,
    seed: u32,
) -> Result<String, CommandError> {
    let content = state.content.clone();
    blocking(move || {
        let words = content.words()?;
        Ok(generator::generate_words(
            &words,
            pool as usize,
            count as usize,
            seed,
        ))
    })
    .await
}

/// What the brain knows, or nothing while the statistics are not readable. Typing must never
/// wait for them, and letters never close, because every recipe adds its letters back.
fn knowledge_or_nothing(projector: &ProjectorService) -> (Knowledge, bool) {
    match projector
        .read(|connection| crate::projector::model::knowledge(connection, crate::brain::LAYOUT))
    {
        Ok(knowledge) => (knowledge, true),
        Err(_) => (Knowledge::default(), false),
    }
}

/// What the choice of the next session needs from the running app.
struct BrainSource {
    policies: BrainPolicies,
    model: Option<Arc<Model>>,
    projector: ProjectorService,
}

fn brain_source(state: &State<'_, AppState>) -> Result<BrainSource, CommandError> {
    let settings = *state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?;
    Ok(BrainSource {
        policies: BrainPolicies {
            ml: settings.ml_brain,
            compare: settings.compare_brains,
            gradual: settings.letters == LetterPolicy::Gradual,
        },
        model: state.trainer.learned(),
        projector: state.projector.clone(),
    })
}

/// The choice for a session and for the screens that announce it. Without its statistics the brain
/// starts from nothing, and that is for the heuristic.
fn choose_next(
    source: &BrainSource,
    order: &[char],
    words: &[String],
    knowledge: &Knowledge,
    informed: bool,
    day: i32,
) -> Choice {
    let standing = informed
        .then(|| {
            let read = |connection: &_| history::standing(connection, crate::brain::LAYOUT);
            source.projector.read(read).ok()
        })
        .flatten();
    next_choice(
        order,
        knowledge,
        source.model.as_deref().filter(|_| standing.is_some()),
        &Language::new(&words[..words.len().min(adaptive::POOL)]),
        &standing.unwrap_or_default(),
        source.policies,
        day,
    )
}

/// The next adaptive session, with its recipe for the journal.
#[derive(Serialize)]
pub struct AdaptivePlan {
    #[serde(flatten)]
    pub session: AdaptiveSession,
    /// False when the statistics could not be read and the brain started from nothing.
    pub informed: bool,
}

/// `today` is the local `YYYY-MM-DD`, which the UI knows. `short` is the session of the tray and of
/// a reminder, which lasts five minutes (ADR-0023).
#[tauri::command]
pub async fn next_adaptive(
    state: State<'_, AppState>,
    seed: u32,
    today: String,
    short: bool,
) -> Result<AdaptivePlan, CommandError> {
    let day = day_number(&today).ok_or(CommandError::BadDate(today))?;
    let source = brain_source(&state)?;
    let content = state.content.clone();
    let projector = state.projector.clone();
    blocking(move || {
        let (knowledge, informed) = knowledge_or_nothing(&projector);
        let (order, words, chain) = (content.letter_order()?, content.words()?, content.chain()?);
        let length = if short {
            AdaptiveLength::FiveMinutes
        } else {
            AdaptiveLength::Usual
        };
        let choice = choose_next(&source, &order, &words, &knowledge, informed, day);
        let session = next_session(choice, &words, &chain, seed, length);
        Ok(AdaptivePlan { session, informed })
    })
    .await
}

/// The next Symbols session, with its source for the journal (ADR-0018).
#[derive(Serialize)]
pub struct SymbolsPlan {
    #[serde(flatten)]
    pub session: SymbolsSession,
    /// False when the statistics could not be read and the brain started from nothing.
    pub informed: bool,
}

/// `count` pieces, or `seconds` when it is set. `today` is the local `YYYY-MM-DD`.
#[tauri::command]
pub async fn next_symbols_session(
    state: State<'_, AppState>,
    set: SymbolSet,
    count: u32,
    seconds: Option<u32>,
    seed: u32,
    today: String,
) -> Result<SymbolsPlan, CommandError> {
    let day = day_number(&today).ok_or(CommandError::BadDate(today))?;
    let length = seconds.map_or(Length::Pieces(count), Length::Seconds);
    let content = state.content.clone();
    let projector = state.projector.clone();
    blocking(move || {
        let (knowledge, informed) = knowledge_or_nothing(&projector);
        let words = content.words()?;
        let session = next_symbols(set, length, &knowledge, day, &words, seed)
            .ok_or(CommandError::NoSymbols)?;
        Ok(SymbolsPlan { session, informed })
    })
    .await
}

/// Parts of a session, from 0 to 1. Review is 0 when nothing is due, and its share goes to the
/// general words.
#[derive(Serialize)]
pub struct Shares {
    pub focus: f64,
    pub review: f64,
    pub general: f64,
}

/// The bar a key has to keep within, so the screen does not repeat the numbers.
#[derive(Serialize)]
pub struct Bar {
    pub ms: f64,
    pub errors: f64,
    pub samples: f64,
}

/// What the next adaptive session would work on, without its text, for Home and the Brain screen.
#[derive(Serialize)]
pub struct BrainView {
    #[serde(flatten)]
    pub choice: Choice,
    pub shares: Shares,
    pub minutes: f64,
    pub bar: Bar,
    /// False when the statistics could not be read and the brain started from nothing.
    pub informed: bool,
    /// True once any letter has data.
    pub known: bool,
}

#[tauri::command]
pub async fn brain_next(
    state: State<'_, AppState>,
    today: String,
) -> Result<BrainView, CommandError> {
    let day = day_number(&today).ok_or(CommandError::BadDate(today))?;
    let source = brain_source(&state)?;
    let content = state.content.clone();
    let projector = state.projector.clone();
    blocking(move || {
        let (knowledge, informed) = knowledge_or_nothing(&projector);
        let (order, words) = (content.letter_order()?, content.words()?);
        let choice = choose_next(&source, &order, &words, &knowledge, informed, day);
        let shares = choice.shares;
        Ok(BrainView {
            shares: Shares {
                focus: shares.focus,
                review: shares.review,
                general: 1.0 - shares.focus - shares.review,
            },
            minutes: adaptive::MINUTES,
            bar: Bar {
                ms: BAR_MS,
                errors: BAR_ERRORS,
                samples: PRIOR_SAMPLES,
            },
            informed,
            known: !knowledge.keys.is_empty(),
            choice,
        })
    })
    .await
}

/// ML against the heuristic, and the experiments behind the brain.
#[derive(Serialize)]
pub struct BrainReport {
    /// `None` until the first training of this run is over, and so are the results.
    check: Option<Check>,
    comparison: Option<Comparison>,
    weeks: Vec<Week>,
    waiting: usize,
    sides: Sides,
    /// Sessions a side between two looks, and how many looks there are.
    look_every: usize,
    looks: usize,
    /// Newest first. `None` when the file could not be read.
    experiments: Option<Vec<Experiment>>,
}

#[tauri::command]
pub async fn brain_report(state: State<'_, AppState>) -> Result<BrainReport, CommandError> {
    let model = state.trainer.learned();
    let projector = state.projector.clone();
    let rules = state.rules.clone();
    blocking(move || {
        let read = |connection: &_| history::compared_sides(connection, crate::brain::LAYOUT);
        let sides = projector.read(read)?;
        let model = model.as_deref();
        Ok(BrainReport {
            check: model.map(|model| model.check),
            comparison: model.map(|model| model.comparison),
            weeks: model.map(|model| model.weeks.clone()).unwrap_or_default(),
            waiting: model.map_or(0, |model| model.waiting),
            sides,
            look_every: LOOK_EVERY,
            looks: LOOKS,
            experiments: rules
                .experiments()
                .ok()
                .map(|file| file.experiment.iter().rev().cloned().collect()),
        })
    })
    .await
}

#[tauri::command]
pub async fn pick_passage(
    state: State<'_, AppState>,
    difficulty: Option<u8>,
    seed: u32,
) -> Result<Passage, CommandError> {
    let content = state.content.clone();
    blocking(move || {
        let passages = content.passages()?;
        generator::pick_passage(&passages, difficulty, seed)
            .cloned()
            .ok_or(CommandError::NoPassage)
    })
    .await
}

/// A built-in code snippet. `avoid` is the id of the one typed last.
#[tauri::command]
pub async fn pick_snippet(
    state: State<'_, AppState>,
    lang: Option<String>,
    avoid: Option<String>,
    seed: u32,
) -> Result<Snippet, CommandError> {
    let content = state.content.clone();
    blocking(move || {
        let snippets = content.snippets()?;
        generator::pick_snippet(&snippets, lang.as_deref(), avoid.as_deref(), seed)
            .cloned()
            .ok_or(CommandError::NoSnippet)
    })
    .await
}

#[tauri::command]
pub async fn list_code_folders(
    state: State<'_, AppState>,
) -> Result<Vec<FolderView>, CommandError> {
    let folders = CodeFolders::new(&state.paths.code_folders);
    blocking(move || Ok(folders.list()?)).await
}

/// Asks for a folder with the system dialog and adds it, or returns nothing when the user closed the
/// dialog. The core opens it, and the page never sends a path, so a page cannot read files that the
/// user did not choose (ADR-0016).
#[tauri::command]
pub async fn add_code_folder(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<FolderView>, CommandError> {
    let folders = CodeFolders::new(&state.paths.code_folders);
    blocking(move || {
        let chosen = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Choose a folder with code")
            .blocking_pick_folder();
        match chosen.map(FilePath::into_path) {
            None => Ok(None),
            Some(Ok(path)) => Ok(Some(folders.add(&path)?)),
            Some(Err(_)) => Err(CommandError::BadRequest("the choice is not a folder")),
        }
    })
    .await
}

#[tauri::command]
pub async fn remove_code_folder(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    let folders = CodeFolders::new(&state.paths.code_folders);
    blocking(move || Ok(folders.remove(&id)?)).await
}

/// The languages of a folder. It walks through the whole folder, so the screen asks for it later
/// than for the list.
#[tauri::command]
pub async fn code_folder_languages(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<LangCount>, CommandError> {
    let folders = CodeFolders::new(&state.paths.code_folders);
    blocking(move || Ok(folders.languages(&id)?)).await
}

/// A fragment of the user's code. `avoid` is the text typed last.
#[tauri::command]
pub async fn pick_own_snippet(
    state: State<'_, AppState>,
    id: String,
    lang: Option<String>,
    avoid: Option<String>,
    seed: u32,
) -> Result<OwnSnippet, CommandError> {
    let folders = CodeFolders::new(&state.paths.code_folders);
    blocking(move || Ok(folders.pick(&id, lang.as_deref(), avoid.as_deref(), seed)?)).await
}

/// The text of the starting test, and the passages it is made of for the journal.
#[derive(Serialize)]
pub struct TestText {
    pub text: String,
    pub passages: Vec<String>,
}

#[tauri::command]
pub async fn starting_test(
    state: State<'_, AppState>,
    seed: u32,
) -> Result<TestText, CommandError> {
    let content = state.content.clone();
    blocking(move || {
        let passages = content.passages()?;
        let StartingTest { ids, text } =
            starting::starting_test(&passages, seed).ok_or(CommandError::NoPassage)?;
        Ok(TestText {
            text,
            passages: ids,
        })
    })
    .await
}

/// A pasted text goes through the same cleaning as an imported one.
#[derive(Serialize)]
pub struct CleanText {
    pub text: String,
    pub removed: usize,
}

#[tauri::command(async)]
pub fn clean_text(text: String) -> CleanText {
    let Normalized { text, removed } = normalize_text(&text);
    CleanText { text, removed }
}

#[tauri::command]
pub async fn import_file(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<ImportedText, CommandError> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(CommandError::BadRequest("the body is not raw bytes"));
    };
    // The UI encodes the name, because a header can only carry ASCII.
    let file_name = request
        .headers()
        .get("x-file-name")
        .and_then(|value| value.to_str().ok())
        .map(decode_header)
        .ok_or(CommandError::BadRequest("the file name is missing"))?;
    let bytes = bytes.clone();
    let directory = state.paths.imports.clone();
    blocking(move || Ok(Library::new(directory).add(&file_name, &bytes)?)).await
}

/// Decodes the UI's `encodeURIComponent`.
fn decode_header(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = value
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tauri::command]
pub async fn list_imports(state: State<'_, AppState>) -> Result<Vec<ImportedText>, CommandError> {
    let directory = state.paths.imports.clone();
    blocking(move || Ok(Library::new(directory).list()?)).await
}

#[tauri::command]
pub async fn load_import(state: State<'_, AppState>, id: String) -> Result<String, CommandError> {
    let directory = state.paths.imports.clone();
    blocking(move || Ok(Library::new(directory).load(&id)?)).await
}

#[tauri::command]
pub async fn save_import_offset(
    state: State<'_, AppState>,
    id: String,
    offset: u64,
) -> Result<(), CommandError> {
    let directory = state.paths.imports.clone();
    blocking(move || Ok(Library::new(directory).set_offset(&id, offset)?)).await
}

#[tauri::command]
pub async fn delete_import(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    let directory = state.paths.imports.clone();
    blocking(move || Ok(Library::new(directory).remove(&id)?)).await
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, CommandError> {
    state
        .settings
        .lock()
        .map(|settings| *settings)
        .map_err(|_| CommandError::SettingsLocked)
}

/// Journals the change first. If that fails, the setting stays as it was.
#[tauri::command]
pub async fn set_setting(
    app: AppHandle,
    key: String,
    value: Value,
) -> Result<Settings, CommandError> {
    blocking(move || change_setting(&app, &app.state::<AppState>(), &key, &value)).await
}

/// The same for the tray, which has no window to ask through. It writes to the disk, so it never runs
/// on the main thread.
pub(crate) fn change_setting(
    app: &AppHandle,
    state: &AppState,
    key: &str,
    value: &Value,
) -> Result<Settings, CommandError> {
    let mut current = state
        .settings
        .lock()
        .map_err(|_| CommandError::SettingsLocked)?;
    let now = OffsetDateTime::now_utc();
    let Some((next, event)) = settings::change_event(&current, key, value, now)? else {
        return Ok(*current);
    };
    state.journal.append(vec![event])?;
    state.recent.record(key, now);
    *current = next;
    drop(current);
    // The cache only saves time at the next start, so a failure here changes nothing.
    let _ = settings::save_cache(&state.paths.settings_cache, &next);
    // Rewards earned in the clean mode are granted now, dated today.
    if key == "gamification" && next.gamification {
        state.projector.request_catch_up();
    }
    shell::setting_changed(app, key);
    Ok(next)
}

#[tauri::command]
pub fn sync_state(state: State<'_, AppState>) -> SyncState {
    state.sync.state()
}

/// Lets the user pick the folder that journals go to. `None` when they close the dialog. The page
/// never sends a path, as with folders of code.
#[tauri::command]
pub async fn choose_sync_folder(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<SyncState>, CommandError> {
    let sync = state.sync.clone();
    blocking(move || {
        let chosen = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Choose a folder that your cloud keeps in sync")
            .blocking_pick_folder();
        match chosen.map(FilePath::into_path) {
            None => Ok(None),
            Some(Ok(path)) => Ok(Some(sync.choose(&path)?)),
            Some(Err(_)) => Err(CommandError::BadRequest("the choice is not a folder")),
        }
    })
    .await
}

/// Syncs with a Git repository. Takes as long as the user needs to sign in.
#[tauri::command]
pub async fn connect_sync_repository(
    state: State<'_, AppState>,
    address: String,
) -> Result<SyncState, CommandError> {
    let sync = state.sync.clone();
    blocking(move || Ok(sync.connect(&address)?)).await
}

/// Turns sync off, or on with the folder or the repository it had.
#[tauri::command]
pub async fn set_sync(
    state: State<'_, AppState>,
    with: Option<SyncWith>,
) -> Result<SyncState, CommandError> {
    let sync = state.sync.clone();
    blocking(move || Ok(sync.turn(with)?)).await
}

/// Returns at once. The UI follows the work through `sync-state` events.
#[tauri::command]
pub fn sync_now(state: State<'_, AppState>) {
    state.sync.request();
}

/// Writes everything into one ZIP, where the user says. Returns its path, or nothing when they close
/// the dialog. The page never sends a path, as with folders.
#[tauri::command]
pub async fn export_archive(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    let paths = state.paths.clone();
    blocking(move || {
        let chosen = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Export everything")
            .set_file_name(format!(
                "Keymind {}.zip",
                calendar::day_id(calendar::today())
            ))
            .add_filter("ZIP", &["zip"])
            .blocking_save_file();
        match chosen.map(FilePath::into_path) {
            None => Ok(None),
            Some(Ok(path)) => {
                archive::export(&paths.journal_root, &Library::new(&paths.imports), &path)?;
                Ok(Some(path.display().to_string()))
            }
            Some(Err(_)) => Err(CommandError::BadRequest("the choice is not a file")),
        }
    })
    .await
}

/// Adds what a ZIP has and this computer does not, and tells how much that was once the statistics
/// have it.
#[tauri::command]
pub async fn import_archive(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<Imported>, CommandError> {
    let (paths, sync) = (state.paths.clone(), state.sync.clone());
    blocking(move || {
        let chosen = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Import a ZIP that Keymind exported")
            .add_filter("ZIP", &["zip"])
            .blocking_pick_file();
        match chosen.map(FilePath::into_path) {
            None => Ok(None),
            Some(Ok(path)) => Ok(Some(archive::import(
                &path,
                &paths.root,
                &sync,
                &Library::new(&paths.imports),
            )?)),
            Some(Err(_)) => Err(CommandError::BadRequest("the choice is not a file")),
        }
    })
    .await
}

/// What the tray asked for, once. The window asks when it is ready and when it hears
/// `launch-action`.
#[tauri::command]
pub fn take_launch_action(shell: State<'_, Shell>) -> Option<LaunchAction> {
    shell.take_action()
}

/// Whether Windows really starts the app, which the setting alone cannot tell.
#[tauri::command]
pub async fn autostart_state(app: AppHandle) -> Result<AutostartState, CommandError> {
    blocking(move || Ok(autostart::state(&app))).await
}

/// When the reminder comes, for the notes in Settings.
#[tauri::command]
pub async fn reminder_state(app: AppHandle) -> Result<ReminderState, CommandError> {
    blocking(move || reminders::state(&app.state::<AppState>())).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_the_package_metadata() {
        let info = current_app_info();

        assert_eq!(info.name, "keymind");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn only_a_batch_with_a_session_end_starts_the_projector() {
        let line = |json: &str| serde_json::from_str::<Event>(json).unwrap();
        let press = line(
            r#"{"v":1,"type":"keystroke","sid":"s","seq":1,"t":0.0,"kind":"char","code":"KeyA"}"#,
        );
        let end = line(
            r#"{"v":1,"type":"session_ended","sid":"s","seq":2,"t":0.0,"reason":"aborted","duration":0.0}"#,
        );
        assert!(!ends_a_session(std::slice::from_ref(&press)));
        assert!(ends_a_session(&[press, end]));
    }

    #[test]
    fn a_header_file_name_decodes_back() {
        assert_eq!(
            decode_header("%D0%BA%D0%BD%D0%B8%D0%B3%D0%B0%20one.epub"),
            "\u{043A}\u{043D}\u{0438}\u{0433}\u{0430} one.epub"
        );
        assert_eq!(decode_header("plain.txt"), "plain.txt");
        assert_eq!(decode_header("100%.txt"), "100%.txt");
    }
}
