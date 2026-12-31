//! Everything the user has made here in one ZIP, and back (ADR-0028).
//!
//! The archive holds the journals of all computers and the imported texts. The database is left out,
//! because it is worked out from the journals, and so are paths and addresses that mean something on
//! this computer only. An archive from outside is not trusted: it is unpacked beside the data first,
//! with only the names that the app writes, and nothing here changes until all of it was read.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::imports::{ImportError, ImportedText, Library};
use crate::sync::SyncService;
use crate::sync::mirror::{self, MirrorError};

/// Says that the archive is ours, and how it is laid out.
const MARKER: &str = "keymind-export.json";
const FORMAT: u32 = 1;
const JOURNALS: &str = "journal";
const TEXTS: &str = "imports";
const TEXT_LIST: &str = "index.json";

/// Far above what years of typing give. They keep a hostile archive from filling the disk or the
/// memory. An export keeps to them too, so that it can always be read back.
#[derive(Debug, Clone, Copy)]
struct Limits {
    entries: usize,
    file: u64,
    total: u64,
}

const LIMITS: Limits = Limits {
    entries: 100_000,
    file: 512 * 1024 * 1024,
    total: 4 * 1024 * 1024 * 1024,
};

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("This is not a ZIP that Keymind exported, or it is damaged. Nothing was imported.")]
    NotOurs,
    #[error("A newer version of Keymind made this ZIP. Update Keymind on this computer.")]
    Newer,
    #[error("This ZIP is damaged at {0}. Nothing was imported.")]
    Damaged(String),
    #[error("This is larger than a Keymind ZIP can be, so it was left alone.")]
    TooLarge,
    #[error("Could not read or write {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("Could not write the ZIP: {0}")]
    Write(#[from] zip::result::ZipError),
    #[error("Could not write the ZIP: {0}")]
    Encode(#[from] serde_json::Error),
    #[error(transparent)]
    Journals(#[from] MirrorError),
    #[error(transparent)]
    Texts(#[from] ImportError),
}

fn at(path: &Path) -> impl Fn(io::Error) -> ArchiveError {
    move |source| ArchiveError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Marker {
    format: u32,
}

/// What an import added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Imported {
    /// `None` when the statistics could not be worked out. The journals are here all the same.
    pub sessions: Option<u64>,
    pub texts: usize,
    /// Journal files that do not match the copies here. The copies were kept.
    pub diverged: usize,
}

/// Writes the archive under another name first, so a failure leaves no half of one and an older
/// archive with this name stays whole.
pub fn export(journals: &Path, texts: &Library, to: &Path) -> Result<(), ArchiveError> {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let part = to.with_file_name(name);
    let done =
        write(journals, texts, &part, LIMITS).and_then(|()| fs::rename(&part, to).map_err(at(to)));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

fn write(
    journals: &Path,
    texts: &Library,
    part: &Path,
    limits: Limits,
) -> Result<(), ArchiveError> {
    let file = File::create(part).map_err(at(part))?;
    let mut zip = Packer {
        zip: ZipWriter::new(BufWriter::new(file)),
        path: part,
        limits,
        entries: 0,
        total: 0,
    };
    zip.add(MARKER, &serde_json::to_vec(&Marker { format: FORMAT })?)?;
    for device in mirror::devices(journals)? {
        let folder = journals.join(&device);
        for name in mirror::files(&folder)? {
            let path = folder.join(&name);
            let bytes = fs::read(&path).map_err(at(&path))?;
            // A session may be writing its next line right now.
            let lines = mirror::whole_lines(&bytes);
            if !lines.is_empty() {
                zip.add(&format!("{JOURNALS}/{device}/{name}"), lines)?;
            }
        }
    }
    let mut list = Vec::new();
    for entry in texts.list()? {
        let path = texts.text_path(&entry.id);
        match fs::read(&path) {
            Ok(text) => zip.add(&format!("{TEXTS}/{}.txt", entry.id), &text)?,
            // It cannot be typed here either, and must not stop the rest.
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => continue,
            Err(cause) => return Err(at(&path)(cause)),
        }
        list.push(entry);
    }
    if !list.is_empty() {
        zip.add(
            &format!("{TEXTS}/{TEXT_LIST}"),
            &serde_json::to_vec_pretty(&list)?,
        )?;
    }
    let mut file = zip.zip.finish()?;
    file.flush().map_err(at(part))?;
    file.get_ref().sync_all().map_err(at(part))
}

struct Packer<'a, W: Write + Seek> {
    zip: ZipWriter<W>,
    path: &'a Path,
    limits: Limits,
    entries: usize,
    total: u64,
}

impl<W: Write + Seek> Packer<'_, W> {
    fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), ArchiveError> {
        self.entries += 1;
        self.total += bytes.len() as u64;
        if self.entries > self.limits.entries
            || bytes.len() as u64 > self.limits.file
            || self.total > self.limits.total
        {
            return Err(ArchiveError::TooLarge);
        }
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        self.zip.start_file(name, options)?;
        self.zip.write_all(bytes).map_err(at(self.path))
    }
}

/// One at a time, because all use the same folder to unpack in.
static IMPORTING: Mutex<()> = Mutex::new(());

/// Adds what an archive has and this computer does not. Safe to repeat.
pub fn import(
    archive: &Path,
    data: &Path,
    sync: &SyncService,
    texts: &Library,
) -> Result<Imported, ArchiveError> {
    let _alone = IMPORTING.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = Unpacked::new(data)?;
    unpack(archive, &folder.0, LIMITS)?;
    let journals = sync.merge(&folder.0.join(JOURNALS))?;
    let texts = texts.merge(&Library::new(folder.0.join(TEXTS)))?;
    Ok(Imported {
        sessions: journals.sessions,
        texts,
        diverged: journals.diverged,
    })
}

/// The folder an archive is unpacked in. It is among the data of the app, because the journals in it
/// are as private as the ones here, and goes away with this value.
struct Unpacked(PathBuf);

impl Unpacked {
    fn new(data: &Path) -> Result<Self, ArchiveError> {
        let folder = data.join("importing");
        // Left by an import that was cut short.
        match fs::remove_dir_all(&folder) {
            Err(cause) if cause.kind() != io::ErrorKind::NotFound => {
                return Err(at(&folder)(cause));
            }
            _ => {}
        }
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        Ok(Self(folder))
    }
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Unpacks an archive into an empty folder and gives the folder of its journals, for the bench.
pub fn open_journals(archive: &Path, into: &Path) -> Result<PathBuf, ArchiveError> {
    unpack(archive, into, LIMITS)?;
    Ok(into.join(JOURNALS))
}

/// Unpacks the names that an export writes, and checks every byte of them. Other names are left out,
/// so no name can lead outside `into`.
fn unpack(archive: &Path, into: &Path, limits: Limits) -> Result<(), ArchiveError> {
    let file = File::open(archive).map_err(at(archive))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| ArchiveError::NotOurs)?;
    if zip.len() > limits.entries {
        return Err(ArchiveError::TooLarge);
    }
    let marker = zip.by_name(MARKER).map_err(|_| ArchiveError::NotOurs)?;
    // The marker is one short line.
    let marker: Marker =
        serde_json::from_reader(marker.take(1024)).map_err(|_| ArchiveError::NotOurs)?;
    if marker.format > FORMAT {
        return Err(ArchiveError::Newer);
    }

    let mut total = 0;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|_| ArchiveError::Damaged(format!("entry {index}")))?;
        // A name that is no text is not one of ours either.
        let name = entry.name().unwrap_or_default().into_owned();
        if !is_ours(&name) {
            continue;
        }
        let target = into.join(&name);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(at(folder))?;
        }
        let mut out = File::create_new(&target).map_err(at(&target))?;
        // What the archive says about its sizes is not asked: only what comes out counts.
        let mut size = 0;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            // Reading to the end also checks the sum of the file.
            let read = entry
                .read(&mut buffer)
                .map_err(|_| ArchiveError::Damaged(name.clone()))?;
            if read == 0 {
                break;
            }
            size += read as u64;
            total += read as u64;
            if size > limits.file || total > limits.total {
                return Err(ArchiveError::TooLarge);
            }
            out.write_all(&buffer[..read]).map_err(at(&target))?;
        }
    }

    let list = into.join(TEXTS).join(TEXT_LIST);
    if list.is_file() {
        // The library reads a damaged list as an empty one, which would lose the texts silently.
        let bytes = fs::read(&list).map_err(at(&list))?;
        serde_json::from_slice::<Vec<ImportedText>>(&bytes)
            .map_err(|_| ArchiveError::Damaged(format!("{TEXTS}/{TEXT_LIST}")))?;
    }
    Ok(())
}

fn is_ours(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        [JOURNALS, device, file] => mirror::is_id(device) && mirror::is_day_file(file),
        [TEXTS, TEXT_LIST] => true,
        [TEXTS, file] => file.strip_suffix(".txt").is_some_and(mirror::is_id),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::JournalService;
    use crate::projector::{ProjectorService, queries};
    use crate::storage::AppPaths;

    const A: &str = "aaaaaaaa-0000-4000-8000-000000000000";
    const DAY: &str = "2026-12-31.jsonl";

    /// A computer with the services that an import needs.
    struct Computer {
        root: PathBuf,
        paths: AppPaths,
        projector: ProjectorService,
        sync: SyncService,
        library: Library,
    }

    fn computer(root: PathBuf) -> Computer {
        let paths = AppPaths::prepare(&root).unwrap();
        let journal = JournalService::start(paths.journal()).unwrap();
        let projector =
            ProjectorService::start(&paths.database, &paths.journal_root, |_| {}).unwrap();
        let sync = SyncService::start(&root, &paths, journal, projector.clone(), |_| {}).unwrap();
        Computer {
            library: Library::new(&paths.imports),
            root,
            paths,
            projector,
            sync,
        }
    }

    impl Computer {
        fn import(&self, archive: &Path) -> Result<Imported, ArchiveError> {
            let done = import(archive, &self.root, &self.sync, &self.library);
            assert!(!self.root.join("importing").exists());
            done
        }

        fn tables(&self) -> String {
            assert!(self.projector.catch_up_now());
            self.projector
                .read(|connection| Ok(queries::dump(connection)))
                .unwrap()
        }

        fn journal_files(&self) -> Vec<(PathBuf, Vec<u8>)> {
            let mut found = Vec::new();
            for device in mirror::devices(&self.paths.journal_root).unwrap() {
                let folder = self.paths.journal_root.join(device);
                for name in mirror::files(&folder).unwrap() {
                    let path = folder.join(name);
                    found.push((path.clone(), fs::read(path).unwrap()));
                }
            }
            found
        }
    }

    /// The journal files of a golden case, under ids as the app writes them.
    fn golden(case: &str, journal_root: &Path) {
        let case = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(case);
        let mut devices: Vec<_> = fs::read_dir(case)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .collect();
        devices.sort();
        for (index, device) in devices.iter().enumerate() {
            let folder = journal_root.join(format!("{index:08}-0000-4000-8000-000000000000"));
            fs::create_dir_all(&folder).unwrap();
            for file in fs::read_dir(device).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), folder.join(file.file_name())).unwrap();
            }
        }
    }

    fn zip_of(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    const OURS: (&str, &[u8]) = (MARKER, br#"{"format":1}"#);

    #[test]
    fn an_empty_computer_gets_the_same_statistics_and_texts() {
        let dir = tempfile::tempdir().unwrap();
        golden("two_devices", &dir.path().join("a/journal"));
        let a = computer(dir.path().join("a"));
        let book = a.library.add("Book.txt", b"one two three").unwrap();
        a.library.set_offset(&book.id, 4).unwrap();
        let archive = dir.path().join("all.zip");
        fs::write(&archive, "an older one").unwrap();
        export(&a.paths.journal_root, &a.library, &archive).unwrap();
        assert!(!dir.path().join("all.zip.part").exists());

        let b = computer(dir.path().join("b"));
        let done = b.import(&archive).unwrap();
        assert_eq!((done.sessions, done.texts, done.diverged), (Some(2), 1, 0));
        assert_eq!(b.tables(), a.tables());
        assert_eq!(b.library.list().unwrap(), a.library.list().unwrap());
        assert_eq!(b.library.load(&book.id).unwrap(), "one two three");

        // Again, after the text was read further here.
        b.library.set_offset(&book.id, 8).unwrap();
        let done = b.import(&archive).unwrap();
        assert_eq!((done.sessions, done.texts, done.diverged), (Some(0), 0, 0));
        assert_eq!(b.library.list().unwrap()[0].offset, 8);
    }

    #[test]
    fn a_line_that_is_being_written_and_other_files_stay_out() {
        let dir = tempfile::tempdir().unwrap();
        let journals = dir.path().join("journal");
        fs::create_dir_all(journals.join(A)).unwrap();
        fs::write(journals.join(A).join(DAY), "one\ntw").unwrap();
        fs::write(journals.join(A).join("2026-12-31 (1).jsonl"), "x\n").unwrap();
        fs::write(journals.join("notes.txt"), "x").unwrap();
        let archive = dir.path().join("all.zip");
        export(&journals, &Library::new(dir.path().join("none")), &archive).unwrap();
        let mut zip = ZipArchive::new(File::open(&archive).unwrap()).unwrap();
        let mut names: Vec<String> = zip
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                format!("journal/{A}/{DAY}"),
                "keymind-export.json".to_owned()
            ]
        );
        let text = io::read_to_string(zip.by_index(1).unwrap()).unwrap();
        assert_eq!(text, "one\n");
    }

    #[test]
    fn names_that_an_export_never_writes_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("all.zip");
        let good = format!("journal/{A}/{DAY}");
        let capitals = good.to_uppercase();
        zip_of(
            &archive,
            &[
                OURS,
                (&good, b"one\n"),
                (&capitals, b"x"),
                ("../outside.txt", b"x"),
                ("journal/../../outside.txt", b"x"),
                ("journal\\..\\outside.txt", b"x"),
                ("C:/outside.txt", b"x"),
                (&format!("/journal/{A}/{DAY}"), b"x"),
                (&format!("journal/{A}/con.jsonl"), b"x"),
                (&format!("journal/{A}/{DAY}/deeper"), b"x"),
                ("imports/../settings.json", b"x"),
                ("imports/book.txt", b"x"),
                ("derived.sqlite", b"x"),
                ("device-id", b"x"),
            ],
        );
        let into = dir.path().join("in/side");
        fs::create_dir_all(&into).unwrap();
        unpack(&archive, &into, LIMITS).unwrap();
        let mut found = Vec::new();
        let mut folders = vec![dir.path().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path != archive {
                    found.push(path);
                }
            }
        }
        assert_eq!(found, [into.join("journal").join(A).join(DAY)]);
    }

    #[test]
    fn a_list_of_texts_cannot_name_another_path() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("all.zip");
        let list = br#"[{"id":"../../secret","title":"x","chars":1,"removed":0,"offset":0}]"#;
        zip_of(&archive, &[OURS, ("imports/index.json", list)]);
        let b = computer(dir.path().join("b"));
        fs::write(dir.path().join("b/secret.txt"), "secret").unwrap();
        assert_eq!(b.import(&archive).unwrap().texts, 0);
        assert!(b.library.list().unwrap().is_empty());
    }

    #[test]
    fn a_bad_archive_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        golden("words", &dir.path().join("a/journal"));
        let a = computer(dir.path().join("a"));
        a.library.add("Book.txt", b"one two three").unwrap();
        let archive = dir.path().join("all.zip");
        export(&a.paths.journal_root, &a.library, &archive).unwrap();
        let whole = fs::read(&archive).unwrap();
        let b = computer(dir.path().join("b"));

        // Cut anywhere, and with a changed byte in the middle of the journal.
        let mut bad: Vec<Vec<u8>> = [0, 10, whole.len() / 2, whole.len() - 1]
            .iter()
            .map(|cut| whole[..*cut].to_vec())
            .collect();
        let mut changed = whole.clone();
        changed[whole.len() / 3] ^= 0xFF;
        bad.push(changed);
        for bytes in bad {
            fs::write(&archive, bytes).unwrap();
            assert!(matches!(
                b.import(&archive),
                Err(ArchiveError::NotOurs | ArchiveError::Damaged(_))
            ));
        }
        let day = format!("journal/{A}/{DAY}");
        for (files, newer) in [
            (vec![(day.as_str(), b"one\n".as_slice())], false),
            (vec![(MARKER, b"{".as_slice())], false),
            (vec![(MARKER, br#"{"format":2}"#.as_slice())], true),
            (
                vec![OURS, (&day, b"one\n"), ("imports/index.json", b"{")],
                false,
            ),
        ] {
            zip_of(&archive, &files);
            let cause = b.import(&archive).unwrap_err();
            assert_eq!(matches!(cause, ArchiveError::Newer), newer, "{cause}");
        }
        assert!(b.journal_files().is_empty());
        assert!(b.library.list().unwrap().is_empty());
    }

    #[test]
    fn an_archive_over_a_limit_is_refused_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("all.zip");
        let journals = dir.path().join("journal");
        fs::create_dir_all(journals.join(A)).unwrap();
        // It packs to almost nothing, as a hostile one does.
        let mut lines = vec![b' '; 200_000];
        lines.push(b'\n');
        fs::write(journals.join(A).join(DAY), &lines).unwrap();
        let none = Library::new(dir.path().join("none"));
        write(&journals, &none, &archive, LIMITS).unwrap();
        assert!(fs::metadata(&archive).unwrap().len() < 5_000);

        let roomy = Limits {
            entries: 2,
            file: 200_001,
            total: 200_100,
        };
        for (index, (limits, fits)) in [
            (roomy, true),
            (
                Limits {
                    entries: 1,
                    ..roomy
                },
                false,
            ),
            (
                Limits {
                    file: 200_000,
                    ..roomy
                },
                false,
            ),
            (
                Limits {
                    total: 200_000,
                    ..roomy
                },
                false,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let into = dir.path().join(format!("into-{index}"));
            fs::create_dir(&into).unwrap();
            assert_eq!(unpack(&archive, &into, limits).is_ok(), fits, "{limits:?}");
            let other = dir.path().join("other.zip");
            let written = write(&journals, &none, &other, limits);
            assert_eq!(written.is_ok(), fits, "{limits:?}");
        }
    }

    #[test]
    fn an_export_that_fails_leaves_the_older_archive() {
        let dir = tempfile::tempdir().unwrap();
        // A folder in the place of the archive cannot be replaced by a file.
        let taken = dir.path().join("all.zip");
        fs::create_dir(&taken).unwrap();
        let none = Library::new(dir.path().join("none"));
        assert!(export(&dir.path().join("journal"), &none, &taken).is_err());
        assert!(taken.is_dir());
        assert!(!dir.path().join("all.zip.part").exists());
    }

    /// The data folder was copied, so two histories go on under one id.
    #[test]
    fn a_later_history_under_our_own_id_is_kept_beside_ours() {
        let dir = tempfile::tempdir().unwrap();
        let b = computer(dir.path().join("b"));
        let id = b.paths.device.id();
        fs::create_dir_all(b.paths.journal()).unwrap();
        fs::write(b.paths.journal().join(DAY), "common\nours\n").unwrap();
        let archive = dir.path().join("all.zip");
        let day = format!("journal/{id}/{DAY}");
        zip_of(&archive, &[OURS, (&day, b"common\ntheirs\n")]);
        b.import(&archive).unwrap();
        assert_ne!(b.paths.device.id(), id);
        let read =
            |device: &str| fs::read_to_string(b.paths.journal_root.join(device).join(DAY)).unwrap();
        assert_eq!(read(&b.paths.device.id()), "common\nours\n");
        assert_eq!(read(&id), "common\ntheirs\n");
    }

    #[test]
    fn a_file_that_does_not_match_the_copy_here_is_counted_and_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let b = computer(dir.path().join("b"));
        let copy = b.paths.journal_root.join(A);
        fs::create_dir_all(&copy).unwrap();
        fs::write(copy.join(DAY), "one\ntwo\n").unwrap();
        let archive = dir.path().join("all.zip");
        let day = format!("journal/{A}/{DAY}");
        // Longer, of the same size and shorter, then the start of ours.
        for (text, diverged) in [
            ("one\nnew\nmore\n", 1),
            ("one\nnew\n", 1),
            ("new\n", 1),
            ("one\n", 0),
        ] {
            zip_of(&archive, &[OURS, (&day, text.as_bytes())]);
            assert_eq!(b.import(&archive).unwrap().diverged, diverged, "{text}");
        }
        assert_eq!(fs::read_to_string(copy.join(DAY)).unwrap(), "one\ntwo\n");
    }
}
