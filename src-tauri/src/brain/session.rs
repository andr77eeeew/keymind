//! An adaptive session from start to text: the heuristic's choice, the number of words, the
//! recipe and the text. Plain logic, so a test can replay a journal line exactly.

use serde::Serialize;

use super::heuristic::{Choice, Knowledge, ML_RECIPE_VERSION, RECIPE_VERSION};
use super::symbols::{SymbolChoice, choose_symbol};
use crate::generator::adaptive::AdaptiveLength;
use crate::generator::markov::Chain;
use crate::generator::{adaptive, symbols};
use crate::journal::event::{Recipe, SymbolSet, TextSource};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdaptiveSession {
    pub text: String,
    pub source: TextSource,
    pub choice: Choice,
}

/// Builds the adaptive session of a choice.
pub fn next_session(
    choice: Choice,
    words: &[String],
    chain: &Chain,
    seed: u32,
    length: AdaptiveLength,
) -> AdaptiveSession {
    let candidates = adaptive::choice(words, chain, &choice.letters.open, seed);
    let count = adaptive::word_count(&candidates, choice.chars_per_minute, length);
    let recipe = choice.recipe(count);
    let text = adaptive::compose(
        &candidates,
        &choice.focus,
        &recipe.review,
        choice.shares,
        count,
        seed,
    );
    AdaptiveSession {
        text,
        source: TextSource::Adaptive {
            seed,
            recipe: Box::new(recipe),
        },
        choice,
    }
}

/// How long a Symbols session is: a number of pieces, or a time limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Pieces(u32),
    Seconds(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SymbolsSession {
    pub text: String,
    pub source: TextSource,
    pub choice: SymbolChoice,
}

/// Builds the next Symbols session (ADR-0018). `None` for a set with no symbols.
pub fn next_symbols(
    set: SymbolSet,
    length: Length,
    knowledge: &Knowledge,
    today: i32,
    words: &[String],
    seed: u32,
) -> Option<SymbolsSession> {
    let choice = choose_symbol(set, knowledge, today)?;
    let (count, seconds) = match length {
        Length::Pieces(n) => (Some(n), None),
        Length::Seconds(s) => (None, Some(s)),
    };
    let pieces = count.unwrap_or(symbols::TIMED_PIECES);
    let text = symbols::generate(words, set, choice.focus, pieces, seed);
    Some(SymbolsSession {
        text,
        source: TextSource::Symbols {
            seed,
            set,
            focus: choice.focus.to_string(),
            before: choice.before(),
            count,
            seconds,
        },
        choice,
    })
}

/// The text of a journaled Symbols session, for checks.
pub fn replay_symbols(source: &TextSource, words: &[String]) -> Option<String> {
    let TextSource::Symbols {
        seed,
        set,
        focus,
        count,
        ..
    } = source
    else {
        return None;
    };
    let focus = focus.chars().next()?;
    let pieces = count.unwrap_or(symbols::TIMED_PIECES);
    Some(symbols::generate(words, *set, focus, pieces, *seed))
}

/// The text of a journaled recipe, for checks and for a summary that needs the text again. `None`
/// for a version that this app does not know.
pub fn replay(recipe: &Recipe, seed: u32, words: &[String], chain: &Chain) -> Option<String> {
    let shares = match recipe.v {
        RECIPE_VERSION => adaptive::USUAL_SHARES,
        ML_RECIPE_VERSION => recipe.shares?,
        _ => return None,
    };
    let letters: Vec<char> = recipe.letters.chars().collect();
    let focus = if recipe.focus.is_empty() {
        "e"
    } else {
        &recipe.focus
    };
    Some(adaptive::text(
        words,
        chain,
        &letters,
        focus,
        &recipe.review,
        shares,
        recipe.words,
        seed,
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::decide::Pick;
    use super::super::gram::Gram;
    use super::super::heuristic::choose;
    use super::*;
    use crate::generator::ContentStore;
    use crate::journal::event::Shares;
    use std::path::Path;

    #[test]
    fn a_journaled_recipe_gives_the_same_text_again() {
        let store = ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"));
        let (words, chain, order) = (
            store.words().unwrap(),
            store.chain().unwrap(),
            store.letter_order().unwrap(),
        );
        let usual = AdaptiveLength::Usual;
        let nothing = Knowledge::default();
        let choice = choose(&order, &nothing, 0, true);
        let session = next_session(choice, &words, &chain, 99, usual);
        // Through the journal and back, as the UI writes it.
        let line = serde_json::to_string(&session.source).unwrap();
        let TextSource::Adaptive { seed, recipe } = serde_json::from_str(&line).unwrap() else {
            panic!("not adaptive: {line}");
        };
        assert_eq!(replay(&recipe, seed, &words, &chain).unwrap(), session.text);
        assert_eq!(recipe.letters, "etaoin");
        assert_eq!(recipe.focus, "e");
        // A beginner at 100 characters a minute gets the shortest length that fits three minutes.
        assert_eq!(session.text.split(' ').count(), recipe.words as usize);
        assert!(recipe.words >= adaptive::MIN_WORDS);
        let newer = Recipe { v: 3, ..*recipe };
        assert_eq!(replay(&newer, seed, &words, &chain), None);
    }

    #[test]
    fn a_recipe_of_the_decision_model_gives_the_same_text_again() {
        let store = ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"));
        let (words, chain, order) = (
            store.words().unwrap(),
            store.chain().unwrap(),
            store.letter_order().unwrap(),
        );
        let knowledge = Knowledge::default();
        let pick = Pick {
            target: Gram::Pair(('t', 'h')),
            shares: Shares {
                focus: 0.8,
                review: 0.1,
            },
            why: BTreeMap::from([("common".to_owned(), 0.0123)]),
        };
        let choice = choose(&order, &knowledge, 0, false).retarget(pick, &knowledge, 0);
        let session = next_session(choice, &words, &chain, 7, AdaptiveLength::Usual);
        let line = serde_json::to_string(&session.source).unwrap();
        let TextSource::Adaptive { seed, recipe } = serde_json::from_str(&line).unwrap() else {
            panic!("not adaptive: {line}");
        };
        assert_eq!(recipe.why["common"], 0.0123);
        assert_eq!(replay(&recipe, seed, &words, &chain).unwrap(), session.text);
        let with_focus = session.text.split(' ').filter(|w| w.contains("th")).count();
        assert!(with_focus * 10 >= recipe.words as usize * 8);
    }

    #[test]
    fn a_journaled_symbols_session_gives_the_same_text_again() {
        let store = ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"));
        let words = store.words().unwrap();
        for length in [Length::Pieces(25), Length::Seconds(60)] {
            let session = next_symbols(
                SymbolSet::Brackets,
                length,
                &Knowledge::default(),
                0,
                &words,
                5,
            )
            .unwrap();
            let line = serde_json::to_string(&session.source).unwrap();
            let source: TextSource = serde_json::from_str(&line).unwrap();
            assert_eq!(replay_symbols(&source, &words).unwrap(), session.text);
            assert!(session.text.contains('('), "{}", session.text);
        }
        let timed = next_symbols(
            SymbolSet::All,
            Length::Seconds(30),
            &Knowledge::default(),
            0,
            &words,
            5,
        )
        .unwrap();
        assert!(line_has(&timed.source, "\"seconds\":30"));
        assert!(!line_has(&timed.source, "count"));
        assert!(!line_has(&timed.source, "before"));
    }

    fn line_has(source: &TextSource, part: &str) -> bool {
        serde_json::to_string(source).unwrap().contains(part)
    }
}
