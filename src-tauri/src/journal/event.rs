//! Journal event schema, version 1. See ADR-0003.
//!
//! Readers ignore unknown fields and unknown event types, so a journal written by a newer
//! version still loads in an older one, and the other way round.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SCHEMA_VERSION: u32 = 1;

/// One line of a journal file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub v: u32,
    #[serde(flatten)]
    pub body: EventBody,
}

impl Event {
    pub fn new(body: EventBody) -> Self {
        Self {
            v: SCHEMA_VERSION,
            body,
        }
    }

    /// The identity used to drop a repeated line, for events that belong to a session.
    pub fn session_key(&self) -> Option<(&str, u64)> {
        match &self.body {
            EventBody::SessionStarted(e) => Some((&e.sid, e.seq)),
            EventBody::Keystroke(e) => Some((&e.sid, e.seq)),
            EventBody::SessionPaused(e) | EventBody::SessionResumed(e) => Some((&e.sid, e.seq)),
            EventBody::SessionEnded(e) => Some((&e.sid, e.seq)),
            EventBody::SettingsChanged(_) | EventBody::RewardGranted(_) | EventBody::Unknown => {
                None
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventBody {
    SessionStarted(SessionStarted),
    Keystroke(Keystroke),
    SessionPaused(SessionMark),
    SessionResumed(SessionMark),
    SessionEnded(SessionEnded),
    SettingsChanged(SettingsChanged),
    RewardGranted(RewardGranted),
    /// A type this version does not know. Read and skipped, never written.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionStarted {
    pub sid: String,
    pub seq: u64,
    /// Local wall-clock time with its offset, so streaks can use the local date later.
    pub ts: String,
    pub mode: String,
    pub layout: String,
    pub source: TextSource,
    /// Snapshot of the settings. Kept as plain JSON so that later changes to the settings
    /// type can never make an old line unreadable.
    pub settings: Value,
    pub app: String,
    /// The challenge this session ran under, with its rule as it was then. See ADR-0014.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<Box<ChallengeRun>>,
    /// The session this one raced, its ghost. See ADR-0014.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghost: Option<String>,
    /// The weekly event this session earns extra XP under. The core writes it, so turning events off
    /// or changing their file never changes XP already earned. See ADR-0020.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Box<EventMark>>,
}

/// A weekly event as a session ran under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventMark {
    pub id: String,
    /// How many times the XP of the session counts.
    pub xp: u32,
}

/// A challenge as a session ran it. The rule is copied in full, so a later change of
/// `content/rules/challenges.toml` cannot change an old result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChallengeRun {
    pub id: String,
    #[serde(flatten)]
    pub rule: ChallengeRule,
}

/// The four kinds of challenge. The code knows the kinds, the rule file gives the numbers. A kind
/// from a later version reads as `Unknown` and has no result here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChallengeRule {
    /// A passage, and the first error fails it.
    NoErrors,
    /// Words without end, and the first error ends the run.
    SuddenDeath {
        /// The most frequent words to draw from.
        pool: u32,
    },
    /// A passage, and what is typed stays hidden until the end.
    Blind,
    /// Words without end. The target climbs by `step` WPM every `every` seconds from `start`,
    /// and the run ends when the speed over the last `window` seconds falls below it.
    SpeedLadder {
        pool: u32,
        start: u32,
        step: u32,
        every: u32,
        window: u32,
    },
    #[serde(other)]
    Unknown,
}

/// Where the text of a session came from, enough to repeat it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TextSource {
    Words {
        seed: u32,
        pool: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seconds: Option<u32>,
    },
    Passage {
        id: String,
        /// The difficulty asked for, which Home repeats. Missing means any, as in older journals.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        difficulty: Option<u8>,
    },
    Paste {
        chars: u64,
    },
    Import {
        id: String,
        offset: u64,
    },
    Zen,
    /// A text the brain built. The seed, the recipe and the content version give the text again.
    Adaptive {
        seed: u32,
        recipe: Box<Recipe>,
    },
    /// A built-in code snippet (ADR-0015). `id` starts with its language, such as
    /// `rust/rolling-mean`. `lang` is the language asked for, which Home repeats, and missing means
    /// any. Which characters were placed by themselves follows from `settings` in the same event.
    Code {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
    },
    /// A part of a file in one of the user's folders (ADR-0016). `id` is the folder as this device
    /// knows it. The path and the file name stay out of the journal. `typed` is the language of the
    /// file, `lang` the one asked for, as in `Code`.
    CodeFolder {
        id: String,
        typed: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
    },
    /// The starting test: passages in this order, under a time limit.
    Test {
        passages: Vec<String>,
        seconds: u32,
    },
    /// Pieces that look like code, with the symbol the brain chose in focus (ADR-0018). The seed,
    /// the set, the focus, the length and the word list give the text again. `before` is the brain's
    /// estimate of the focus at the start, in ms, missing when it knew too little.
    Symbols {
        seed: u32,
        set: SymbolSet,
        focus: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seconds: Option<u32>,
    },
    /// A kind from a later version. The session still counts, but its text cannot be told or
    /// started again. A new kind raises `SCHEMA_VERSION`, so a database that stored it as unknown is
    /// rebuilt once the app learns it.
    #[serde(other)]
    Unknown,
}

/// Which symbols a session trains. The order inside a set is the order of the screens, and a tie
/// for the focus goes to the symbol that comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolSet {
    All,
    Brackets,
    Operators,
    Punctuation,
    Digits,
    /// Everything typed with Shift.
    Shift,
    /// A set from a later version. It trains nothing here.
    #[serde(other)]
    Unknown,
}

impl SymbolSet {
    pub const KNOWN: [SymbolSet; 6] = [
        SymbolSet::All,
        SymbolSet::Brackets,
        SymbolSet::Operators,
        SymbolSet::Punctuation,
        SymbolSet::Digits,
        SymbolSet::Shift,
    ];

    pub fn symbols(self) -> &'static str {
        match self {
            SymbolSet::All => concat!("()[]{}<>", "+-*/=!&|%^~", ".,;:'\"?`@#$_\\", "0123456789"),
            SymbolSet::Brackets => "()[]{}<>",
            SymbolSet::Operators => "+-*/=<>!&|%^~",
            SymbolSet::Punctuation => ".,;:'\"?`@#$_\\",
            SymbolSet::Digits => "0123456789",
            SymbolSet::Shift => "!@#$%^&*()_+{}|:\"<>?~",
            SymbolSet::Unknown => "",
        }
    }

    pub fn contains(self, symbol: char) -> bool {
        self.symbols().contains(symbol)
    }
}

/// What the brain chose for an adaptive session. Every field has a default, so a recipe written by
/// a later version, with fields this one does not know, still reads. See ADR-0010.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    /// The rules of the generator. A later version keeps the old rules for old recipes.
    pub v: u32,
    /// `heuristic`, or `ml` for the decision model (ADR-0031).
    pub brain: String,
    /// Chance decided between the two, so the session counts in their comparison.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub compare: bool,
    /// The open letters, most frequent first.
    pub letters: String,
    /// The key in focus, as a letter. Two letters for a transition, from version 2 on.
    pub focus: String,
    /// How the words are shared out, from version 2 on. Version 1 always takes the same shares.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shares: Option<Shares>,
    /// Letters and transitions due for review.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub review: Vec<String>,
    pub words: u32,
    /// What the summary follows: the focus key first, then transitions into it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
    /// The model's estimates at the start, in milliseconds, for the target gain. A target with too
    /// few samples to know has none, because a change from a guess would mean nothing.
    pub before: BTreeMap<String, f64>,
    /// What spoke for the choice of the decision model, as shares of the time of its target.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub why: BTreeMap<String, f64>,
}

/// The parts of an adaptive session with words for the focus and for the review, from 0 to 1. The
/// rest is any open letters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shares {
    pub focus: f64,
    pub review: f64,
}

impl Shares {
    /// With nothing due the review goes to the general words.
    pub fn with_review(self, due: bool) -> Shares {
        Shares {
            review: if due { self.review } else { 0.0 },
            ..self
        }
    }
}

impl Recipe {
    /// The targets. Recipes of the first days of stage 3 had no list, and named them through
    /// `before`.
    pub fn target_grams(&self) -> Vec<String> {
        if !self.targets.is_empty() {
            return self.targets.clone();
        }
        let mut grams = Vec::new();
        if !self.focus.is_empty() {
            grams.push(self.focus.clone());
        }
        for gram in self.before.keys() {
            if !grams.contains(gram) {
                grams.push(gram.clone());
            }
        }
        grams
    }
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            v: 1,
            brain: String::new(),
            compare: false,
            letters: String::new(),
            focus: String::new(),
            shares: None,
            review: Vec::new(),
            words: 0,
            targets: Vec::new(),
            before: BTreeMap::new(),
            why: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyKind {
    Char,
    Backspace,
    Modifier,
}

/// Why a press did not count as typing. Such a press is kept as data but moves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ignored {
    /// A non-English layout was active.
    Layout,
    /// A policy blocked it, such as Backspace when corrections are off.
    Policy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keystroke {
    pub sid: String,
    pub seq: u64,
    /// Milliseconds since the first press of the session, from `event.timeStamp`.
    pub t: f64,
    pub kind: KeyKind,
    /// `event.code`, the physical key.
    pub code: String,
    /// The typed character. Absent for Backspace and modifiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The character the text asked for. Absent in Zen, where nothing is expected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correct: Option<bool>,
    /// Position in the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<u64>,
    /// Physical modifier keys held during the press.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignored: Option<Ignored>,
}

/// A pause or a resume. `t` uses the same clock as keystrokes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionMark {
    pub sid: String,
    pub seq: u64,
    pub t: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEnded {
    pub sid: String,
    pub seq: u64,
    pub t: f64,
    /// `completed` or `aborted`.
    pub reason: String,
    /// Milliseconds of active typing, without pauses.
    pub duration: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsChanged {
    /// UTC time in RFC 3339, so the latest change wins when journals are replayed.
    pub ts: String,
    pub key: String,
    pub old: Value,
    pub new: Value,
}

/// What a reward is. A kind from a later version reads as `Unknown` and is kept as a record only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RewardKind {
    Level,
    Achievement,
    Quest,
    #[serde(other)]
    Unknown,
}

/// A reward the rules engine gave, written once so that a later change of the rules can neither
/// take it back nor give it again. Two devices may write the same id, and the earliest line wins.
/// See ADR-0013.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RewardGranted {
    /// UTC time in RFC 3339, the moment it was earned.
    pub ts: String,
    /// `level-5`, or the id of an achievement or a quest in `content/rules/`.
    pub id: String,
    pub kind: RewardKind,
    /// The XP that came with it. Levels and achievements bring none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<u32>,
}
