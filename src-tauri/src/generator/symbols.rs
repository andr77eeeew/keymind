//! The text of a Symbols session: short pieces that look like code, such as `total += 3` or
//! `{ name: "oak" }`, with the symbol in focus in about two of three. See ADR-0018.
//!
//! The text is never journaled. The seed, the set, the focus, the length and the word list give it
//! again, so the templates and every rule here are part of the text: a change needs care for the
//! sessions already in journals, as for adaptive recipes.

use super::below;
pub use crate::journal::event::SymbolSet;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

/// Words come from this many most frequent ones.
pub const WORD_POOL: usize = 1000;
const WORD_LETTERS: (usize, usize) = (2, 7);
/// Pieces with the symbol in focus.
pub const FOCUS_SHARE: f64 = 2.0 / 3.0;
/// Pieces of a timed session: more than anyone types in two minutes.
pub const TIMED_PIECES: u32 = 400;

/// `W` is a word and `N` a number. Every other character is typed as it is, so templates use no
/// other capital letters.
const TEMPLATES: &[&str] = &[
    // Brackets.
    "W(W)",
    "W()",
    "W[W]",
    "W[]",
    "{ W }",
    "{}",
    "<W>",
    "W<W>",
    "W(W(W))",
    "(W W)",
    "[W W]",
    "{ W W }",
    "W(W)[W]",
    "W[W(W)]",
    "W<W>(W)",
    // Operators.
    "W = W",
    "W += W",
    "W -= W",
    "W *= W",
    "W /= W",
    "W == W",
    "W != W",
    "W < W",
    "W > W",
    "W <= W",
    "W >= W",
    "!W",
    "W && W",
    "W || W",
    "W % W",
    "W ^ W",
    "~W",
    "W -> W",
    "W => W",
    "W++",
    "W--",
    "W + W",
    "W - W",
    "W * W",
    "W / W",
    "W & W",
    "W | W",
    "W |= W",
    "W &= W",
    // Punctuation.
    "W.W",
    "W.W.W",
    "W, W",
    "W, W, W",
    "W;",
    "W: W",
    "'W'",
    "\"W\"",
    "W?",
    "`W`",
    "@W",
    "#W",
    "$W",
    "W_W",
    "W\\W",
    "W::W",
    "W...",
    "W: 'W'",
    "W.W;",
    // Shift.
    "W!",
    "W: \"W\"",
    "W(W)?",
    "{ W: \"W\" }",
    // Digits.
    "W N",
    "N W",
    "W N W",
    "N",
    "N N",
    // Everything together.
    "W[N]",
    "W(N)",
    "W = N;",
    "W += N",
    "W[N] = W;",
    "if (W != N) { W(); }",
    "{ W: N }",
    "W(W, N)",
    "W.W(N);",
    "let W = [N, N];",
    "W < N && W > N",
    "W % N == N",
    "#N",
    "$N",
    "N%",
    "N.N",
    "W -> N",
    "W: N,",
    "W_N",
    "W::W(N)",
    "fn W(W: W) -> W { W }",
];

/// The symbols a template types. A number can bring any digit.
fn template_symbols(template: &str) -> impl Iterator<Item = char> + '_ {
    template
        .chars()
        .filter(|c| c.is_ascii_graphic() && !c.is_ascii_alphabetic())
}

fn has_number(template: &str) -> bool {
    template.contains('N')
}

/// Every symbol of the template is in the set, and a number needs the digits.
fn fits(template: &str, set: SymbolSet) -> bool {
    template_symbols(template).all(|c| set.contains(c))
        && (!has_number(template) || SymbolSet::Digits.symbols().chars().all(|d| set.contains(d)))
}

/// The template types the symbol for sure.
fn trains(template: &str, symbol: char) -> bool {
    if symbol.is_ascii_digit() {
        has_number(template)
    } else {
        template_symbols(template).any(|c| c == symbol)
    }
}

/// The templates a set uses, and those of them with the symbol in focus.
fn templates(set: SymbolSet, focus: char) -> (Vec<&'static str>, Vec<&'static str>) {
    let all: Vec<&str> = TEMPLATES.iter().copied().filter(|t| fits(t, set)).collect();
    let with_focus = all.iter().copied().filter(|t| trains(t, focus)).collect();
    (all, with_focus)
}

/// Short real words, for the names in the pieces.
pub fn word_choice(words: &[String]) -> Vec<&str> {
    words
        .iter()
        .take(WORD_POOL)
        .map(String::as_str)
        .filter(|w| {
            (WORD_LETTERS.0..=WORD_LETTERS.1).contains(&w.len())
                && w.chars().all(|c| c.is_ascii_lowercase())
        })
        .collect()
}

/// A number of one to three digits. With a digit in focus, the number holds it.
fn number(rng: &mut ChaCha8Rng, focus: Option<char>) -> String {
    let length = 1 + below(rng, 3);
    let mut digits: Vec<u8> = (0..length)
        .map(|i| {
            let low = if i == 0 && length > 1 { 1 } else { 0 };
            low + below(rng, 10 - usize::from(low)) as u8
        })
        .collect();
    if let Some(d) = focus.and_then(|c| c.to_digit(10)) {
        let at = below(rng, length);
        // A number does not start with 0, so a 0 goes last.
        let at = if d == 0 && at == 0 && length > 1 {
            length - 1
        } else {
            at
        };
        digits[at] = d as u8;
    }
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}

fn fill(
    template: &str,
    words: &[&str],
    rng: &mut ChaCha8Rng,
    digit_focus: Option<char>,
    out: &mut String,
) {
    for c in template.chars() {
        match c {
            'W' => out.push_str(words[below(rng, words.len())]),
            'N' => out.push_str(&number(rng, digit_focus)),
            other => out.push(other),
        }
    }
}

/// The text of a session: `pieces` pieces joined by spaces. The same arguments always give the same
/// text. An unknown set, or a symbol outside the set, gives pieces of the set without a focus.
pub fn generate(words: &[String], set: SymbolSet, focus: char, pieces: u32, seed: u32) -> String {
    make_pieces(words, set, focus, pieces, seed).join(" ")
}

fn make_pieces(
    words: &[String],
    set: SymbolSet,
    focus: char,
    pieces: u32,
    seed: u32,
) -> Vec<String> {
    let words = word_choice(words);
    let (all, with_focus) = templates(set, focus);
    if words.is_empty() || all.is_empty() || pieces == 0 {
        return Vec::new();
    }
    let total = pieces as usize;
    let focus_slots = if with_focus.is_empty() {
        0
    } else {
        (total as f64 * FOCUS_SHARE).round() as usize
    };
    let mut slots: Vec<bool> = vec![true; focus_slots];
    slots.resize(total, false);
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
    for i in (1..slots.len()).rev() {
        slots.swap(i, below(&mut rng, i + 1));
    }

    let mut out = Vec::with_capacity(total);
    let mut previous = "";
    for &in_focus in &slots {
        let list = if in_focus { &with_focus } else { &all };
        let mut index = below(&mut rng, list.len());
        if list[index] == previous && list.len() > 1 {
            index = (index + 1) % list.len();
        }
        previous = list[index];
        let mut piece = String::with_capacity(12);
        let digit_focus = (in_focus && focus.is_ascii_digit()).then_some(focus);
        fill(previous, &words, &mut rng, digit_focus, &mut piece);
        out.push(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::ContentStore;
    use crate::stats::symbols::is_symbol;
    use std::path::Path;
    use std::sync::Arc;

    fn shipped() -> Arc<Vec<String>> {
        ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"))
            .words()
            .unwrap()
    }

    fn symbols_of(text: &str) -> impl Iterator<Item = char> + '_ {
        text.chars().filter(|c| is_symbol(&c.to_string()))
    }

    #[test]
    fn templates_use_no_capital_but_the_placeholders() {
        for template in TEMPLATES {
            assert!(
                template
                    .chars()
                    .all(|c| !c.is_ascii_uppercase() || c == 'W' || c == 'N'),
                "{template}"
            );
            assert!(template.chars().all(|c| c == ' ' || c.is_ascii_graphic()));
        }
    }

    #[test]
    fn every_symbol_of_every_set_has_a_template() {
        for set in SymbolSet::KNOWN {
            for symbol in set.symbols().chars() {
                let (_, with_focus) = templates(set, symbol);
                assert!(!with_focus.is_empty(), "{set:?} has nothing for {symbol}");
            }
        }
    }

    #[test]
    fn the_sets_are_symbols_and_all_holds_every_other_set() {
        for set in SymbolSet::KNOWN {
            for symbol in set.symbols().chars() {
                assert!(is_symbol(&symbol.to_string()), "{symbol}");
                assert!(SymbolSet::All.contains(symbol), "{symbol}");
            }
        }
        assert_eq!(SymbolSet::All.symbols().chars().count(), 42);
        // Shift is the set of characters typed with Shift on the US layout.
        assert!(!SymbolSet::Shift.contains('['));
        assert!(SymbolSet::Shift.contains('{'));
    }

    #[test]
    fn only_symbols_of_the_set_appear() {
        let words = shipped();
        for set in SymbolSet::KNOWN {
            for focus in set.symbols().chars() {
                let text = generate(&words, set, focus, 60, 7);
                assert!(
                    symbols_of(&text).all(|c| set.contains(c)),
                    "{set:?} {focus}: {text}"
                );
                assert!(
                    text.chars().all(|c| c == ' ' || c.is_ascii_graphic()),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn the_focus_is_in_about_two_pieces_of_three() {
        let words = shipped();
        let pieces = make_pieces(&words, SymbolSet::All, '{', 90, 3);
        assert_eq!(pieces.len(), 90);
        let with_focus = pieces.iter().filter(|p| p.contains('{')).count();
        assert!(with_focus >= 60, "{with_focus}");
        assert!(with_focus < 90, "{with_focus}");
    }

    #[test]
    fn a_piece_never_repeats_its_template_right_away() {
        let words = shipped();
        // Only a few templates fit the digits, so a repeat would be likely without the rule.
        let pieces = make_pieces(&words, SymbolSet::Digits, '3', 200, 5);
        let shape = |p: &str| -> String {
            p.split(' ')
                .map(|part| {
                    if part.chars().all(|c| c.is_ascii_digit()) {
                        "N"
                    } else {
                        "W"
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert!(
            pieces
                .windows(2)
                .all(|pair| shape(&pair[0]) != shape(&pair[1]))
        );
    }

    #[test]
    fn a_digit_in_focus_is_in_the_numbers() {
        let words = shipped();
        let pieces = make_pieces(&words, SymbolSet::Digits, '7', 60, 11);
        let text = pieces.join(" ");
        let with_seven = pieces.iter().filter(|p| p.contains('7')).count();
        assert!(with_seven >= 40, "{with_seven}: {text}");
        // No number starts with 0 unless it is 0.
        for number in text.split(|c: char| !c.is_ascii_digit()) {
            assert!(number.len() <= 1 || !number.starts_with('0'), "{number}");
        }
        let zero = generate(&words, SymbolSet::Digits, '0', 60, 11);
        for number in zero.split(|c: char| !c.is_ascii_digit()) {
            assert!(number.len() <= 1 || !number.starts_with('0'), "{number}");
        }
    }

    #[test]
    fn the_same_arguments_give_the_same_text() {
        let words = shipped();
        let a = generate(&words, SymbolSet::Brackets, '[', 40, 42);
        assert_eq!(a, generate(&words, SymbolSet::Brackets, '[', 40, 42));
        assert_ne!(a, generate(&words, SymbolSet::Brackets, '[', 40, 43));
    }

    #[test]
    fn the_output_of_a_seed_never_changes() {
        // A guard for journals: if this fails, old sessions would give different texts.
        let list: Vec<String> = ["oak", "name", "total", "item", "set"]
            .iter()
            .map(|w| (*w).to_owned())
            .collect();
        assert_eq!(
            generate(&list, SymbolSet::All, '{', 4, 42),
            EXPECTED_SEED_42
        );
    }

    const EXPECTED_SEED_42: &str = "{ set } {} total = 50; { set: \"oak\" }";

    #[test]
    fn nothing_to_train_gives_no_text_or_no_focus() {
        let words = shipped();
        assert_eq!(generate(&words, SymbolSet::Unknown, '{', 10, 1), "");
        assert_eq!(generate(&words, SymbolSet::Digits, '7', 0, 1), "");
        // A focus outside the set still gives pieces of the set.
        let text = generate(&words, SymbolSet::Digits, '{', 10, 1);
        assert!(!text.is_empty() && !text.contains('{'));
        assert_eq!(generate(&[], SymbolSet::All, '{', 10, 1), "");
    }
}
