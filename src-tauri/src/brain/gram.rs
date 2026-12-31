//! What a session can train: a letter or a transition between two, and how common each one is in
//! English.

use std::collections::BTreeMap;
use std::fmt;

use super::student::Pair;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gram {
    Letter(char),
    Pair(Pair),
}

impl Gram {
    /// `None` for anything but one or two letters from `a` to `z`.
    pub fn parse(text: &str) -> Option<Gram> {
        let mut letters = text.chars();
        let found = (letters.next(), letters.next(), letters.next());
        match found {
            _ if !text.chars().all(|c| c.is_ascii_lowercase()) => None,
            (Some(a), None, None) => Some(Gram::Letter(a)),
            (Some(a), Some(b), None) => Some(Gram::Pair((a, b))),
            _ => None,
        }
    }

    /// The key that is pressed.
    pub fn key(self) -> char {
        match self {
            Gram::Letter(key) | Gram::Pair((_, key)) => key,
        }
    }

    /// Whether typing `pair` trains it.
    pub fn covers(self, pair: Pair) -> bool {
        match self {
            Gram::Letter(key) => pair.1 == key,
            Gram::Pair(own) => pair == own,
        }
    }
}

impl fmt::Display for Gram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gram::Letter(a) => write!(f, "{a}"),
            Gram::Pair((a, b)) => write!(f, "{a}{b}"),
        }
    }
}

/// How often letters and transitions come up. The word list has an order and no counts, so a word
/// weighs by its rank, the usual shape of word frequencies.
#[derive(Debug, Clone, Default)]
pub struct Language {
    shares: BTreeMap<Gram, f64>,
    words: Vec<String>,
}

impl Language {
    /// `words` are the ones that sessions are made of, most frequent first.
    pub fn new(words: &[String]) -> Self {
        let mut shares: BTreeMap<Gram, f64> = BTreeMap::new();
        let (mut letters, mut pairs) = (0.0, 0.0);
        for (rank, word) in words.iter().enumerate() {
            let weight = 1.0 / (rank as f64 + 3.0);
            for gram in grams(word) {
                *shares.entry(gram).or_default() += weight;
                match gram {
                    Gram::Letter(_) => letters += weight,
                    Gram::Pair(_) => pairs += weight,
                }
            }
        }
        for (gram, share) in &mut shares {
            *share /= match gram {
                Gram::Letter(_) => letters,
                Gram::Pair(_) => pairs,
            };
        }
        Self {
            shares,
            words: words.to_vec(),
        }
    }

    /// The share of all letters, or of all transitions, from 0 to 1.
    pub fn share(&self, gram: Gram) -> f64 {
        self.shares.get(&gram).copied().unwrap_or(0.0)
    }

    /// How many words made of `letters` alone have each letter and transition.
    pub fn words_with(&self, letters: &[char]) -> BTreeMap<Gram, usize> {
        let mut counts = BTreeMap::new();
        for word in &self.words {
            if word.chars().all(|c| letters.contains(&c)) {
                let mut found: Vec<Gram> = grams(word).collect();
                found.sort_unstable();
                found.dedup();
                for gram in found {
                    *counts.entry(gram).or_default() += 1;
                }
            }
        }
        counts
    }
}

fn grams(word: &str) -> impl Iterator<Item = Gram> + '_ {
    word.chars()
        .map(Gram::Letter)
        .chain(word.chars().zip(word.chars().skip(1)).map(Gram::Pair))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gram_is_one_or_two_letters() {
        assert_eq!(Gram::parse("e"), Some(Gram::Letter('e')));
        assert_eq!(Gram::parse("th"), Some(Gram::Pair(('t', 'h'))));
        for text in ["", "the", "(", "t ", "E"] {
            assert_eq!(Gram::parse(text), None, "{text}");
        }
        assert_eq!(Gram::Pair(('t', 'h')).to_string(), "th");
        assert!(Gram::Letter('h').covers(('t', 'h')) && Gram::Pair(('t', 'h')).covers(('t', 'h')));
        assert!(!Gram::Pair(('t', 'h')).covers(('s', 'h')));
    }

    #[test]
    fn frequent_words_weigh_more_and_closed_letters_leave_words_out() {
        let words: Vec<String> = ["the", "of", "that", "hoof"].map(str::to_owned).to_vec();
        let language = Language::new(&words);
        assert!(language.share(Gram::Pair(('t', 'h'))) > language.share(Gram::Pair(('o', 'f'))));
        assert_eq!(language.share(Gram::Letter('z')), 0.0);
        let counts = language.words_with(&['t', 'h', 'e', 'a']);
        assert_eq!(counts[&Gram::Pair(('t', 'h'))], 2);
        assert!(!counts.contains_key(&Gram::Letter('o')));
    }
}
