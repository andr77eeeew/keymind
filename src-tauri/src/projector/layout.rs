//! Which physical key produces a character. A wrong press is counted against the key that should
//! have been pressed, and the journal holds only the character that key should have produced.

use serde::Serialize;

/// The layout name written by the typing screen.
pub const EN_QWERTY: &str = "en-qwerty";

/// The `event.code` for a single character, or `None` if this layout cannot type it.
pub fn key_for_char(layout: &str, text: &str) -> Option<&'static str> {
    if layout != EN_QWERTY {
        return None;
    }
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    en_qwerty(first)
}

fn en_qwerty(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_lowercase() {
        'a' => "KeyA",
        'b' => "KeyB",
        'c' => "KeyC",
        'd' => "KeyD",
        'e' => "KeyE",
        'f' => "KeyF",
        'g' => "KeyG",
        'h' => "KeyH",
        'i' => "KeyI",
        'j' => "KeyJ",
        'k' => "KeyK",
        'l' => "KeyL",
        'm' => "KeyM",
        'n' => "KeyN",
        'o' => "KeyO",
        'p' => "KeyP",
        'q' => "KeyQ",
        'r' => "KeyR",
        's' => "KeyS",
        't' => "KeyT",
        'u' => "KeyU",
        'v' => "KeyV",
        'w' => "KeyW",
        'x' => "KeyX",
        'y' => "KeyY",
        'z' => "KeyZ",
        '1' | '!' => "Digit1",
        '2' | '@' => "Digit2",
        '3' | '#' => "Digit3",
        '4' | '$' => "Digit4",
        '5' | '%' => "Digit5",
        '6' | '^' => "Digit6",
        '7' | '&' => "Digit7",
        '8' | '*' => "Digit8",
        '9' | '(' => "Digit9",
        '0' | ')' => "Digit0",
        '`' | '~' => "Backquote",
        '-' | '_' => "Minus",
        '=' | '+' => "Equal",
        '[' | '{' => "BracketLeft",
        ']' | '}' => "BracketRight",
        '\\' | '|' => "Backslash",
        ';' | ':' => "Semicolon",
        '\'' | '"' => "Quote",
        ',' | '<' => "Comma",
        '.' | '>' => "Period",
        '/' | '?' => "Slash",
        ' ' => "Space",
        // Line ends and typed indents in code (ADR-0015).
        '\n' => "Enter",
        '\t' => "Tab",
        _ => return None,
    })
}

/// A finger that types letters, named as in `src/stats/keyboard.ts`. Thumbs type only the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Finger {
    #[serde(rename = "lp")]
    LeftPinky,
    #[serde(rename = "lr")]
    LeftRing,
    #[serde(rename = "lm")]
    LeftMiddle,
    #[serde(rename = "li")]
    LeftIndex,
    #[serde(rename = "ri")]
    RightIndex,
    #[serde(rename = "rm")]
    RightMiddle,
    #[serde(rename = "rr")]
    RightRing,
    #[serde(rename = "rp")]
    RightPinky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    Left,
    Right,
}

impl Finger {
    pub fn hand(self) -> Hand {
        match self {
            Self::LeftPinky | Self::LeftRing | Self::LeftMiddle | Self::LeftIndex => Hand::Left,
            Self::RightIndex | Self::RightMiddle | Self::RightRing | Self::RightPinky => {
                Hand::Right
            }
        }
    }
}

/// The finger of a lowercase letter on en-qwerty, or `None` for anything else.
pub fn finger_of_letter(letter: char) -> Option<Finger> {
    Some(match letter {
        'q' | 'a' | 'z' => Finger::LeftPinky,
        'w' | 's' | 'x' => Finger::LeftRing,
        'e' | 'd' | 'c' => Finger::LeftMiddle,
        'r' | 't' | 'f' | 'g' | 'v' | 'b' => Finger::LeftIndex,
        'y' | 'u' | 'h' | 'j' | 'n' | 'm' => Finger::RightIndex,
        'i' | 'k' => Finger::RightMiddle,
        'o' | 'l' => Finger::RightRing,
        'p' => Finger::RightPinky,
        _ => return None,
    })
}

/// The character on the same key without Shift, for a character that needs Shift. `{` gives `[`.
/// Capital letters are left out: they are letters, not symbols.
pub fn unshifted(layout: &str, text: &str) -> Option<&'static str> {
    if layout != EN_QWERTY {
        return None;
    }
    const PAIRS: [(&str, &str); 21] = [
        ("!", "1"),
        ("@", "2"),
        ("#", "3"),
        ("$", "4"),
        ("%", "5"),
        ("^", "6"),
        ("&", "7"),
        ("*", "8"),
        ("(", "9"),
        (")", "0"),
        ("~", "`"),
        ("_", "-"),
        ("+", "="),
        ("{", "["),
        ("}", "]"),
        ("|", "\\"),
        (":", ";"),
        ("\"", "'"),
        ("<", ","),
        (">", "."),
        ("?", "/"),
    ];
    PAIRS
        .iter()
        .find(|(shifted, _)| *shifted == text)
        .map(|(_, plain)| *plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_cases_of_a_letter_use_one_key() {
        assert_eq!(key_for_char(EN_QWERTY, "a"), Some("KeyA"));
        assert_eq!(key_for_char(EN_QWERTY, "A"), Some("KeyA"));
    }

    #[test]
    fn shifted_symbols_use_the_key_they_are_printed_on() {
        assert_eq!(key_for_char(EN_QWERTY, "!"), Some("Digit1"));
        assert_eq!(key_for_char(EN_QWERTY, "\""), Some("Quote"));
        assert_eq!(key_for_char(EN_QWERTY, "?"), Some("Slash"));
    }

    #[test]
    fn every_printable_ascii_character_has_a_key() {
        // Imported and pasted text is cleaned down to exactly this set.
        for code in 0x20u8..0x7f {
            let text = char::from(code).to_string();
            assert!(
                key_for_char(EN_QWERTY, &text).is_some(),
                "no key for {text:?}"
            );
        }
    }

    #[test]
    fn a_shifted_symbol_shares_its_key_with_the_plain_one() {
        for code in 0x21u8..0x7f {
            let text = char::from(code).to_string();
            if let Some(plain) = unshifted(EN_QWERTY, &text) {
                assert_eq!(
                    key_for_char(EN_QWERTY, plain),
                    key_for_char(EN_QWERTY, &text)
                );
                assert_eq!(unshifted(EN_QWERTY, plain), None, "{plain}");
            }
        }
        assert_eq!(unshifted(EN_QWERTY, "{"), Some("["));
        assert_eq!(unshifted(EN_QWERTY, "A"), None);
    }

    /// The keyboard of the statistics is checked against the same file.
    #[test]
    fn every_letter_has_the_finger_that_the_statistics_draw() {
        let shared: std::collections::BTreeMap<String, String> =
            serde_json::from_str(include_str!("../../testdata/fingers.json")).unwrap();
        let mut own: std::collections::BTreeMap<String, String> = Default::default();
        for (name, letters) in &shared {
            for letter in letters.chars() {
                let finger = finger_of_letter(letter).unwrap();
                assert_eq!(serde_json::to_value(finger).unwrap(), name.as_str());
                own.entry(name.clone()).or_default().push(letter);
            }
        }
        assert_eq!(own.values().map(String::len).sum::<usize>(), 26);
        assert_eq!(finger_of_letter('A'), None);
        assert_eq!(finger_of_letter(';'), None);
    }

    #[test]
    fn line_ends_and_tabs_of_code_have_their_keys() {
        assert_eq!(key_for_char(EN_QWERTY, "\n"), Some("Enter"));
        assert_eq!(key_for_char(EN_QWERTY, "\t"), Some("Tab"));
    }

    #[test]
    fn what_a_layout_cannot_type_has_no_key() {
        assert_eq!(key_for_char(EN_QWERTY, "\u{0436}"), None);
        assert_eq!(key_for_char(EN_QWERTY, ""), None);
        assert_eq!(key_for_char(EN_QWERTY, "ab"), None);
        assert_eq!(key_for_char("uk-standard", "a"), None);
    }
}
