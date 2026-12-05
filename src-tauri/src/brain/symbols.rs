//! The focus of a Symbols session (ADR-0018): the weakest symbol of the set, by the same student
//! model as the letters. A symbol's time holds the time lost after it, so one that throws the next
//! keys off comes into focus even when it is typed quickly itself. There is no bar to open symbols:
//! every symbol of the set can be chosen from the start.

use serde::Serialize;

use super::heuristic::{Knowledge, Reason, Target};
use super::model::{PRIOR_SAMPLES, Prior, estimate, pooled};
use crate::journal::event::SymbolSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SymbolChoice {
    pub set: SymbolSet,
    pub focus: char,
    pub reason: Reason,
    /// Every symbol of the set in its order, the focus among them, for the screens.
    pub symbols: Vec<Target>,
}

impl SymbolChoice {
    /// The estimate of the focus at the start, for the gain in the summary. Nothing while the model
    /// knows too little, because a change from a guess would mean nothing.
    pub fn before(&self) -> Option<f64> {
        let focus = self.focus.to_string();
        self.symbols
            .iter()
            .find(|t| t.gram == focus)
            .filter(|t| t.estimate.samples >= PRIOR_SAMPLES)
            .map(|t| (t.estimate.ms * 10.0).round() / 10.0)
    }
}

/// The weakest symbol of the set. On a tie the one that comes first in the set wins, so with no
/// data at all the session starts at the first symbol. `None` for a set with no symbols.
pub fn choose_symbol(set: SymbolSet, knowledge: &Knowledge, today: i32) -> Option<SymbolChoice> {
    // A symbol never typed starts from the other symbols: they are slower than letters.
    let prior = if knowledge.symbols.is_empty() {
        Prior::EMPTY
    } else {
        pooled(knowledge.symbols.values(), today)
    };
    let symbols: Vec<Target> = set
        .symbols()
        .chars()
        .map(|c| {
            let trace = knowledge.symbols.get(&c);
            Target::new(c.to_string(), estimate(trace, prior, today), trace)
        })
        .collect();
    let mut weakest: Option<&Target> = None;
    for target in &symbols {
        if weakest.is_none_or(|w| target.estimate.weakness() > w.estimate.weakness()) {
            weakest = Some(target);
        }
    }
    let weakest = weakest?;
    let focus = weakest.gram.chars().next()?;
    let reason = Reason::of(&weakest.estimate);
    Some(SymbolChoice {
        set,
        focus,
        reason,
        symbols,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::model::{Day, Trace, fold};

    fn trace(day: i32, ms: f64, samples: i64, errors: i64) -> Trace {
        let us = (ms * 1000.0) as i64;
        fold(&[Day {
            day,
            presses: samples + errors,
            samples,
            sum_us: us * samples,
            sum_sq_us: us * us * samples,
            errors,
        }])
        .unwrap()
    }

    fn knowing(symbols: &[(char, f64, i64)]) -> Knowledge {
        Knowledge {
            symbols: symbols
                .iter()
                .map(|&(c, ms, errors)| (c, trace(0, ms, 200, errors)))
                .collect(),
            ..Knowledge::default()
        }
    }

    #[test]
    fn with_no_data_the_first_symbol_of_the_set_is_in_focus() {
        let choice = choose_symbol(SymbolSet::Brackets, &Knowledge::default(), 0).unwrap();
        assert_eq!(choice.focus, '(');
        assert_eq!(choice.reason, Reason::New);
        assert_eq!(choice.before(), None);
        assert_eq!(choice.symbols.len(), 8);
    }

    #[test]
    fn a_symbol_never_typed_comes_before_known_ones() {
        // Every bracket but `>` is known and fast: the unknown one is the least certain.
        let known: Vec<(char, f64, i64)> = "()[]{}<".chars().map(|c| (c, 300.0, 0)).collect();
        let choice = choose_symbol(SymbolSet::Brackets, &knowing(&known), 0).unwrap();
        assert_eq!(choice.focus, '>');
        assert_eq!(choice.reason, Reason::New);
    }

    #[test]
    fn the_slowest_symbol_of_the_set_is_in_focus() {
        let all: Vec<(char, f64, i64)> = "()[]{}<>"
            .chars()
            .map(|c| (c, if c == '{' { 700.0 } else { 400.0 }, 0))
            .collect();
        let choice = choose_symbol(SymbolSet::Brackets, &knowing(&all), 0).unwrap();
        assert_eq!(choice.focus, '{');
        assert_eq!(choice.reason, Reason::Slow);
        // Five prior samples at the pooled 437.5 ms pull it a little down.
        assert!((choice.before().unwrap() - 693.6).abs() < 0.1);
    }

    #[test]
    fn errors_can_put_a_fast_symbol_in_focus() {
        let all: Vec<(char, f64, i64)> = "0123456789"
            .chars()
            .map(|c| (c, 300.0, if c == '7' { 60 } else { 0 }))
            .collect();
        let choice = choose_symbol(SymbolSet::Digits, &knowing(&all), 0).unwrap();
        assert_eq!(choice.focus, '7');
        assert_eq!(choice.reason, Reason::Errors);
    }

    #[test]
    fn only_symbols_of_the_set_can_be_chosen() {
        // `{` is the weakest of all, but Digits does not hold it.
        let mut all: Vec<(char, f64, i64)> = "0123456789".chars().map(|c| (c, 300.0, 0)).collect();
        all.push(('{', 900.0, 0));
        all.push(('5', 500.0, 0));
        let choice = choose_symbol(SymbolSet::Digits, &knowing(&all), 0).unwrap();
        assert_eq!(choice.focus, '5');
        assert!(choose_symbol(SymbolSet::Unknown, &knowing(&all), 0).is_none());
    }
}
