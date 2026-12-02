//! Built-in code snippets (ADR-0015). Each one is a real source file in `content/code/<lang>/`, so
//! an editor can open it and a linter can check it.

use std::fs;
use std::path::Path;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use serde::Serialize;

use super::below;
use super::content::{ContentError, read};

/// What a tab at the start of a line is worth. A language that indents with tabs, such as Go, has
/// no width of its own.
pub(crate) const TAB_WIDTH: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snippet {
    /// The folder and the file name without its extension, such as `rust/rolling-mean`.
    pub id: String,
    pub lang: String,
    /// Lines joined with `\n`, indented with spaces, without a line end after the last one.
    pub text: String,
    /// Spaces in one level of indent. The typing screen turns them into tabs when asked to.
    pub indent: usize,
}

/// Reads every snippet, in the order of their ids, so a seed picks the same one on any disk.
pub(super) fn load(dir: &Path) -> Result<Vec<Snippet>, ContentError> {
    let mut snippets = Vec::new();
    for lang_dir in entries(dir)? {
        let Some(lang) = lang_dir.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !lang_dir.is_dir() {
            continue;
        }
        for file in entries(&lang_dir)? {
            let Some(name) = file.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };
            let text = clean(&read(&file)?);
            if let Err(message) = check(&text) {
                return Err(ContentError::Damaged {
                    path: file.display().to_string(),
                    message,
                });
            }
            snippets.push(Snippet {
                id: format!("{lang}/{name}"),
                lang: lang.to_owned(),
                indent: indent_width(&text),
                text,
            });
        }
    }
    Ok(snippets)
}

fn entries(dir: &Path) -> Result<Vec<std::path::PathBuf>, ContentError> {
    let unreadable = |error: std::io::Error| ContentError::Unreadable {
        path: dir.display().to_string(),
        message: error.to_string(),
    };
    let mut paths = fs::read_dir(dir)
        .map_err(unreadable)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(unreadable)?;
    paths.sort();
    Ok(paths)
}

/// One form for every file: `\n` line ends, indents in spaces, nothing after the last character of
/// a line or of the file.
fn clean(source: &str) -> String {
    let lines: Vec<String> = source.lines().map(clean_line).collect();
    lines.join("\n").trim_matches('\n').to_owned()
}

/// Indents a line with spaces and drops the spaces after its last character.
pub(crate) fn clean_line(line: &str) -> String {
    let line = line.trim_end();
    let code = line.trim_start_matches([' ', '\t']);
    let width: usize = line[..line.len() - code.len()]
        .chars()
        .map(|c| if c == '\t' { TAB_WIDTH } else { 1 })
        .sum();
    format!("{}{code}", " ".repeat(width))
}

/// The first character of a line that no key of the layout types.
pub(crate) fn untypable(line: &str) -> Option<char> {
    line.chars().find(|c| !(' '..='~').contains(c))
}

/// A text that cannot be typed to its end must never start.
fn check(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err("the snippet is empty".to_owned());
    }
    match text.lines().find_map(untypable) {
        Some(c) => Err(format!("no key types {c:?}")),
        None => Ok(()),
    }
}

/// The narrowest indent in use is one level. Code without indents gets the common four.
fn indent_width(text: &str) -> usize {
    text.lines()
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .filter(|width| *width > 0)
        .min()
        .unwrap_or(TAB_WIDTH)
}

/// Picks a snippet of `lang`, or of any language for `None`. `avoid` is the one typed last: the
/// same snippet twice in a row would be typed from memory, so it returns only when it is alone.
pub fn pick_snippet<'a>(
    snippets: &'a [Snippet],
    lang: Option<&str>,
    avoid: Option<&str>,
    seed: u32,
) -> Option<&'a Snippet> {
    let of_lang = |snippet: &&Snippet| lang.is_none_or(|lang| snippet.lang == lang);
    let mut matching: Vec<&Snippet> = snippets
        .iter()
        .filter(of_lang)
        .filter(|snippet| avoid != Some(snippet.id.as_str()))
        .collect();
    if matching.is_empty() {
        matching = snippets.iter().filter(of_lang).collect();
    }
    if matching.is_empty() {
        return None;
    }
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
    Some(matching[below(&mut rng, matching.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, path: &str, text: &str) {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn snippet(id: &str) -> Snippet {
        Snippet {
            id: id.to_owned(),
            lang: id.split('/').next().unwrap().to_owned(),
            text: "x".to_owned(),
            indent: 4,
        }
    }

    #[test]
    fn files_become_clean_snippets_in_the_order_of_their_ids() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "go/sum.go",
            "func f() {\r\n\tif ok {  \r\n\t\treturn\r\n\t}\r\n}\r\n",
        );
        write(dir.path(), "vue/a.vue", "<p>\n  hi\n</p>\n\n");
        write(dir.path(), "go/abs.go", "x := 1\n");
        let snippets = load(dir.path()).unwrap();
        let ids: Vec<_> = snippets.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["go/abs", "go/sum", "vue/a"]);
        assert_eq!(
            snippets[1].text,
            "func f() {\n    if ok {\n        return\n    }\n}"
        );
        assert_eq!((snippets[1].indent, snippets[1].lang.as_str()), (4, "go"));
        assert_eq!(snippets[2].text, "<p>\n  hi\n</p>");
        assert_eq!(snippets[2].indent, 2);
        assert_eq!(snippets[0].indent, TAB_WIDTH, "no indent to learn from");
    }

    #[test]
    fn a_character_without_a_key_and_an_empty_file_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "go/a.go", "s := \"\u{43f}\"\n");
        assert!(matches!(
            load(dir.path()),
            Err(ContentError::Damaged { message, .. }) if message.contains("no key types")
        ));
        write(dir.path(), "go/a.go", "a\tb\n");
        assert!(load(dir.path()).is_err(), "a tab inside a line");
        write(dir.path(), "go/a.go", "\n\n");
        assert!(load(dir.path()).is_err());
        assert!(matches!(
            load(&dir.path().join("missing")),
            Err(ContentError::Unreadable { .. })
        ));
    }

    #[test]
    fn the_pick_keeps_the_language_and_avoids_the_last_one() {
        let list = [snippet("go/a"), snippet("go/b"), snippet("sql/c")];
        for seed in 0..20 {
            let pick = |lang, avoid| pick_snippet(&list, lang, avoid, seed).unwrap().id.clone();
            assert_eq!(pick(Some("go"), Some("go/a")), "go/b");
            assert_eq!(pick(Some("sql"), Some("sql/c")), "sql/c", "the only one");
            assert_ne!(pick(None, Some("sql/c")), "sql/c");
        }
        assert!(pick_snippet(&list, Some("cobol"), None, 1).is_none());
        assert!(pick_snippet(&[], None, None, 1).is_none());
    }

    /// The rules for writing a snippet (`content/README.md`).
    #[test]
    fn the_shipped_snippets_keep_the_rules() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content/code");
        let snippets = load(&dir).unwrap();
        for lang in ["go", "python", "rust", "sql", "typescript", "vue"] {
            let count = snippets.iter().filter(|s| s.lang == lang).count();
            assert_eq!(count, 12, "{lang}");
        }
        assert_eq!(snippets.len(), 6 * 12, "a folder the app does not list");
        for Snippet {
            id, text, indent, ..
        } in &snippets
        {
            let lines: Vec<&str> = text.lines().collect();
            assert!((5..=15).contains(&lines.len()), "{id}: {}", lines.len());
            assert!(!lines[0].starts_with(' '), "{id} starts indented");
            for line in lines {
                assert!(line.len() <= 72, "{id} is too wide: {line}");
                let width = line.len() - line.trim_start().len();
                assert_eq!(width % indent, 0, "{id} has an uneven indent: {line}");
            }
        }
    }
}
