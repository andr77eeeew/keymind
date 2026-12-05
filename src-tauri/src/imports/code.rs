//! Folders with the user's own code (ADR-0016). Only their paths are kept, in a local file. The code
//! is read when a session asks for it and is never copied.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use serde::{Deserialize, Serialize};

use super::fragments::{Comments, Cut};
use crate::generator::below;

/// A larger file is data or generated code.
const MAX_FILE_BYTES: u64 = 256 * 1024;
/// Stops a walk through a whole disk. Sorted by name, so the same part is read every time.
const MAX_ENTRIES: usize = 50_000;
/// Files opened in search of one fragment. Most files have some.
const MAX_READS: usize = 300;
/// Code of other people that a project may keep without ignoring it.
const VENDORED: [&str; 6] = [
    "node_modules",
    "vendor",
    "venv",
    "__pycache__",
    "target",
    "dist",
];

const SLASH: Comments = Comments {
    line: &["//"],
    block: &[("/*", "*/")],
};
const HASH: Comments = Comments {
    line: &["#"],
    block: &[("\"\"\"", "\"\"\"")],
};
const DASH: Comments = Comments {
    line: &["--"],
    block: &[("/*", "*/")],
};
const MARKUP: Comments = Comments {
    line: &["//"],
    block: &[("<!--", "-->"), ("/*", "*/")],
};

struct Language {
    id: &'static str,
    extensions: &'static [&'static str],
    comments: Comments,
}

/// The ids match `src/typing/code.ts`, which has the names.
const LANGUAGES: &[Language] = &[
    language("python", &["py"], HASH),
    language("typescript", &["ts", "tsx", "mts", "cts"], SLASH),
    language("javascript", &["js", "jsx", "mjs", "cjs"], SLASH),
    language("vue", &["vue"], MARKUP),
    language("svelte", &["svelte"], MARKUP),
    language("html", &["html", "htm"], MARKUP),
    language("css", &["css", "scss", "less"], SLASH),
    language("rust", &["rs"], SLASH),
    language("go", &["go"], SLASH),
    language("sql", &["sql"], DASH),
    language("c", &["c", "h"], SLASH),
    language("cpp", &["cpp", "cc", "cxx", "hpp", "hh"], SLASH),
    language("csharp", &["cs"], SLASH),
    language("java", &["java"], SLASH),
    language("kotlin", &["kt", "kts"], SLASH),
    language("swift", &["swift"], SLASH),
    language("dart", &["dart"], SLASH),
    language("php", &["php"], SLASH),
    language("ruby", &["rb"], HASH),
    language("shell", &["sh", "bash"], HASH),
    language("lua", &["lua"], DASH),
];

const fn language(
    id: &'static str,
    extensions: &'static [&'static str],
    comments: Comments,
) -> Language {
    Language {
        id,
        extensions,
        comments,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("no code folder has this id")]
    NotFound,
    #[error("the folder was not found at {0}")]
    Missing(PathBuf),
    #[error("this folder has no code to type")]
    NothingToType,
    #[error("could not access the list of code folders at {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not encode the list of code folders: {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Folder {
    /// Random, because the journal stores it and must not tell the path.
    id: String,
    path: PathBuf,
}

/// A folder as the setup screen lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderView {
    pub id: String,
    pub name: String,
    pub path: String,
    /// False when it was moved, deleted, or is on a drive that is not there.
    pub found: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LangCount {
    pub id: &'static str,
    pub files: usize,
}

/// A fragment ready to type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnSnippet {
    pub lang: &'static str,
    pub text: String,
    pub indent: usize,
    /// Where it comes from, inside the folder. Only the screen shows it.
    pub file: String,
}

struct SourceFile {
    path: PathBuf,
    language: &'static Language,
}

/// The list of folders, one JSON file.
pub struct CodeFolders {
    path: PathBuf,
}

impl CodeFolders {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn list(&self) -> Result<Vec<FolderView>, FolderError> {
        Ok(self.read()?.iter().map(view).collect())
    }

    /// Adds a folder that has something to type. One that is already there is returned as it is.
    pub fn add(&self, path: &Path) -> Result<FolderView, FolderError> {
        let mut folders = self.read()?;
        if let Some(known) = folders.iter().find(|folder| folder.path == path) {
            return Ok(view(known));
        }
        if pick(path, None, None, 0).is_none() {
            return Err(FolderError::NothingToType);
        }
        let folder = Folder {
            id: uuid::Uuid::new_v4().to_string(),
            path: path.to_owned(),
        };
        let added = view(&folder);
        folders.push(folder);
        self.save(&folders)?;
        Ok(added)
    }

    /// Forgets a folder. Its files are not touched.
    pub fn remove(&self, id: &str) -> Result<(), FolderError> {
        let mut folders = self.read()?;
        let before = folders.len();
        folders.retain(|folder| folder.id != id);
        if folders.len() == before {
            return Err(FolderError::NotFound);
        }
        self.save(&folders)
    }

    /// The languages of a folder, the most common first.
    pub fn languages(&self, id: &str) -> Result<Vec<LangCount>, FolderError> {
        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        for file in source_files(&self.existing(id)?) {
            *counts.entry(file.language.id).or_default() += 1;
        }
        let mut counts: Vec<LangCount> = counts
            .into_iter()
            .map(|(id, files)| LangCount { id, files })
            .collect();
        counts.sort_by_key(|count| std::cmp::Reverse(count.files));
        Ok(counts)
    }

    /// `avoid` is the text typed last.
    pub fn pick(
        &self,
        id: &str,
        lang: Option<&str>,
        avoid: Option<&str>,
        seed: u32,
    ) -> Result<OwnSnippet, FolderError> {
        pick(&self.existing(id)?, lang, avoid, seed).ok_or(FolderError::NothingToType)
    }

    fn existing(&self, id: &str) -> Result<PathBuf, FolderError> {
        let folder = self
            .read()?
            .into_iter()
            .find(|folder| folder.id == id)
            .ok_or(FolderError::NotFound)?;
        if folder.path.is_dir() {
            Ok(folder.path)
        } else {
            Err(FolderError::Missing(folder.path))
        }
    }

    fn read(&self) -> Result<Vec<Folder>, FolderError> {
        match fs::read(&self.path) {
            // A damaged list loses the links, not the code.
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(source) => Err(self.io(source)),
        }
    }

    fn save(&self, folders: &[Folder]) -> Result<(), FolderError> {
        let temporary = self.path.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(folders)?;
        fs::write(&temporary, data)
            .and_then(|()| fs::rename(&temporary, &self.path))
            .map_err(|source| self.io(source))
    }

    fn io(&self, source: std::io::Error) -> FolderError {
        FolderError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

fn view(folder: &Folder) -> FolderView {
    let path = folder.path.display().to_string();
    FolderView {
        id: folder.id.clone(),
        // A whole drive has no last part.
        name: folder
            .path
            .file_name()
            .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned()),
        path,
        found: folder.path.is_dir(),
    }
}

fn language_of(path: &Path) -> Option<&'static Language> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    LANGUAGES
        .iter()
        .find(|language| language.extensions.contains(&extension.as_str()))
}

/// The source files of a folder: no hidden files, nothing that `.gitignore` leaves out, no links.
fn source_files(root: &Path) -> Vec<SourceFile> {
    WalkBuilder::new(root)
        // A folder without Git can still have a `.gitignore`.
        .require_git(false)
        .max_filesize(Some(MAX_FILE_BYTES))
        .sort_by_file_name(std::ffi::OsStr::cmp)
        .filter_entry(|entry| {
            entry.depth() == 0
                || !entry.file_type().is_some_and(|kind| kind.is_dir())
                || !VENDORED.iter().any(|name| entry.file_name() == *name)
        })
        .build()
        .take(MAX_ENTRIES)
        // A file that cannot be read is one file less.
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .filter(|entry| !entry.file_name().to_string_lossy().contains(".min."))
        .filter_map(|entry| {
            let path = entry.into_path();
            let language = language_of(&path)?;
            Some(SourceFile { path, language })
        })
        .collect()
}

/// Opens files in random order until one has a fragment.
fn pick(root: &Path, lang: Option<&str>, avoid: Option<&str>, seed: u32) -> Option<OwnSnippet> {
    let mut files = source_files(root);
    files.retain(|file| lang.is_none_or(|lang| file.language.id == lang));
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
    let mut repeated = None;
    for _ in 0..MAX_READS.min(files.len()) {
        let file = files.swap_remove(below(&mut rng, files.len()));
        // Not UTF-8, or gone since the walk.
        let Ok(source) = fs::read_to_string(&file.path) else {
            continue;
        };
        let cut = Cut::new(
            source.trim_start_matches('\u{feff}'),
            file.language.comments,
        );
        if cut.is_empty() {
            continue;
        }
        let first = below(&mut rng, cut.len());
        for index in (first..cut.len()).chain(0..first) {
            let Some(text) = cut.text(index) else {
                continue;
            };
            let same = avoid == Some(text.as_str());
            let snippet = OwnSnippet {
                lang: file.language.id,
                text,
                indent: cut.indent,
                file: relative(root, &file.path),
            };
            if !same {
                return Some(snippet);
            }
            repeated = Some(snippet);
        }
    }
    repeated
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYTHON: &str = "\
def total(items):
    result = 0
    for item in items:
        result += item.price * item.count
    return result
";
    const GO: &str = "\
func total(items []Item) int {
\tresult := 0
\tfor _, item := range items {
\t\tresult += item.Price * item.Count
\t}
\treturn result
}
";

    struct Project {
        dir: tempfile::TempDir,
    }

    impl Project {
        fn new(files: &[(&str, &str)]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            for (path, text) in files {
                let file = dir.path().join("code").join(path);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            Self { dir }
        }

        fn path(&self) -> PathBuf {
            self.dir.path().join("code")
        }

        fn folders(&self) -> CodeFolders {
            CodeFolders::new(self.dir.path().join("code-folders.json"))
        }

        fn files(&self) -> Vec<String> {
            source_files(&self.path())
                .iter()
                .map(|file| relative(&self.path(), &file.path))
                .collect()
        }
    }

    #[test]
    fn only_the_users_own_source_files_are_read() {
        let big = format!("{PYTHON}{}", "# x\n".repeat(100_000));
        let project = Project::new(&[
            (".gitignore", "secret/\n*.gen.py\n"),
            ("a.py", PYTHON),
            ("src/b.go", GO),
            ("notes.md", "# text"),
            ("lib.min.js", "x"),
            ("node_modules/x/index.js", "x"),
            ("secret/keys.py", PYTHON),
            ("c.gen.py", PYTHON),
            (".hidden/d.py", PYTHON),
            ("big.py", &big),
        ]);
        assert_eq!(project.files(), ["a.py", "src/b.go"]);
    }

    #[test]
    fn a_folder_is_added_once_listed_and_forgotten() {
        let project = Project::new(&[("a.py", PYTHON)]);
        let folders = project.folders();
        assert!(folders.list().unwrap().is_empty());
        let added = folders.add(&project.path()).unwrap();
        assert_eq!((added.name.as_str(), added.found), ("code", true));
        assert_eq!(folders.add(&project.path()).unwrap(), added);
        assert_eq!(folders.list().unwrap(), vec![added.clone()]);
        folders.remove(&added.id).unwrap();
        assert!(folders.list().unwrap().is_empty());
        assert!(project.path().join("a.py").exists(), "the code stays");
        assert!(matches!(
            folders.remove(&added.id),
            Err(FolderError::NotFound)
        ));
    }

    #[test]
    fn a_folder_without_code_is_refused_and_a_moved_one_says_so() {
        let empty = Project::new(&[("notes.md", "text"), ("short.py", "x = 1\n")]);
        assert!(matches!(
            empty.folders().add(&empty.path()),
            Err(FolderError::NothingToType)
        ));
        let project = Project::new(&[("a.py", PYTHON)]);
        let folders = project.folders();
        let id = folders.add(&project.path()).unwrap().id;
        fs::rename(project.path(), project.dir.path().join("moved")).unwrap();
        assert!(!folders.list().unwrap()[0].found);
        assert!(matches!(
            folders.pick(&id, None, None, 1),
            Err(FolderError::Missing(_))
        ));
        assert!(matches!(
            folders.languages(&id),
            Err(FolderError::Missing(_))
        ));
        assert!(matches!(
            folders.pick("other", None, None, 1),
            Err(FolderError::NotFound)
        ));
    }

    #[test]
    fn the_pick_keeps_the_language_and_avoids_the_last_text() {
        let project = Project::new(&[
            ("a.py", PYTHON),
            ("b/c.go", GO),
            ("d.py", &PYTHON.replace("total", "sum_of")),
        ]);
        let folders = project.folders();
        let id = folders.add(&project.path()).unwrap().id;
        let counts = folders.languages(&id).unwrap();
        assert_eq!(
            counts,
            [
                LangCount {
                    id: "python",
                    files: 2
                },
                LangCount { id: "go", files: 1 }
            ]
        );
        for seed in 0..20 {
            let go = folders.pick(&id, Some("go"), None, seed).unwrap();
            assert_eq!((go.lang, go.file.as_str(), go.indent), ("go", "b/c.go", 4));
            assert!(go.text.contains("\n    result := 0\n"));
            let again = folders.pick(&id, Some("go"), Some(&go.text), seed).unwrap();
            assert_eq!(again.text, go.text, "the only one");
            let first = folders.pick(&id, Some("python"), None, seed).unwrap();
            let next = folders
                .pick(&id, Some("python"), Some(&first.text), seed)
                .unwrap();
            assert_ne!(next.text, first.text);
        }
        assert!(matches!(
            folders.pick(&id, Some("rust"), None, 1),
            Err(FolderError::NothingToType)
        ));
    }

    #[test]
    fn a_damaged_list_reads_as_empty() {
        let project = Project::new(&[("a.py", PYTHON)]);
        fs::write(project.dir.path().join("code-folders.json"), "{broken").unwrap();
        assert!(project.folders().list().unwrap().is_empty());
    }
}
