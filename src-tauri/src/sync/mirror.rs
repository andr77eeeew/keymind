//! Copies journals between this computer and a shared folder (ADR-0026). Plain file logic, with no
//! thread and no Tauri.
//!
//! A journal file only grows, so a copy never writes a file again: it checks that the shorter file is
//! the start of the longer one and appends what is missing, in whole lines. A copy cut by a crash is
//! still such a start, so the next one goes on from there. Nothing is ever deleted.

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Marks a folder as ours. Without it nothing is written, so an unmounted drive or a folder that was
/// emptied is never filled again by mistake.
pub(super) const MARKER: &str = "keymind-sync.json";
const FORMAT: u32 = 1;
const JOURNALS: &str = "journal";
/// The folder made inside a chosen one that already holds other things.
const OWN_FOLDER: &str = "Keymind journals";

#[derive(Debug, thiserror::Error)]
pub enum MirrorError {
    #[error("This folder is not available. Is the drive mounted?")]
    Missing,
    #[error("This folder has no Keymind journals any more. Choose it again to start over in it.")]
    NotOurs,
    #[error("A newer version of Keymind made this folder. Update Keymind on this computer.")]
    Newer,
    #[error("Keymind keeps its own data there. Choose another folder.")]
    Overlap,
    #[error("Could not read or write {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

fn at(path: &Path) -> impl Fn(io::Error) -> MirrorError {
    move |source| MirrorError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Marker {
    format: u32,
}

/// What one exchange did.
#[derive(Debug, Default)]
pub struct Exchange {
    /// Lines of other computers have arrived, so the statistics have work.
    pub pulled: bool,
    /// This computer and the others with a journal in the folder.
    pub computers: usize,
    /// Files of other computers that do not continue the copy here. The copy stays as it is.
    pub diverged: usize,
    /// The first file that could not be copied. The others were.
    pub failed: Option<MirrorError>,
}

#[derive(Debug)]
pub enum Exchanged {
    Done(Exchange),
    /// The folder holds lines under the id of this computer that it did not write. Its data folder was
    /// copied to another computer, or came back from an old copy. Nothing was sent.
    SharedId,
}

/// Makes a chosen folder ready and returns the one that journals go to: the folder itself when it is
/// empty or ours already, otherwise a folder inside it.
pub fn prepare(chosen: &Path, data: &Path) -> Result<PathBuf, MirrorError> {
    if !chosen.is_dir() {
        return Err(MirrorError::Missing);
    }
    let (real, own) = (
        fs::canonicalize(chosen).map_err(at(chosen))?,
        fs::canonicalize(data).map_err(at(data))?,
    );
    if real.starts_with(&own) || own.starts_with(&real) {
        return Err(MirrorError::Overlap);
    }
    let inner = chosen.join(OWN_FOLDER);
    let empty = fs::read_dir(chosen).map_err(at(chosen))?.next().is_none();
    let target = if empty || chosen.join(MARKER).is_file() {
        chosen.to_path_buf()
    } else {
        inner
    };
    fs::create_dir_all(&target).map_err(at(&target))?;
    match check(&target) {
        Err(MirrorError::NotOurs) => {
            mark(&target)?;
            Ok(target)
        }
        checked => checked.map(|()| target),
    }
}

pub(super) fn mark(target: &Path) -> Result<(), MirrorError> {
    let marker = target.join(MARKER);
    let text = format!("{{\"format\": {FORMAT}}}\n");
    fs::write(&marker, text).map_err(at(&marker))
}

pub(super) fn check(target: &Path) -> Result<(), MirrorError> {
    if !target.is_dir() {
        return Err(MirrorError::Missing);
    }
    let path = target.join(MARKER);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Err(MirrorError::NotOurs),
        Err(cause) => return Err(at(&path)(cause)),
    };
    match serde_json::from_slice::<Marker>(&bytes) {
        Ok(marker) if marker.format > FORMAT => Err(MirrorError::Newer),
        // A damaged marker still says whose folder it is.
        _ => Ok(()),
    }
}

/// Takes the journals of other computers from `target` and gives it the ones of this computer.
pub fn exchange(journals: &Path, target: &Path, own: &str) -> Result<Exchanged, MirrorError> {
    check(target)?;
    let shared = target.join(JOURNALS);
    if shares_id(&journals.join(own), &shared.join(own))? {
        return Ok(Exchanged::SharedId);
    }
    let theirs = devices(&shared)?;
    let mut done = Exchange::default();
    for device in theirs.iter().filter(|device| *device != own) {
        let (from, to) = (shared.join(device), journals.join(device));
        copy_folder(&from, &to, &mut done, |done, _, step| match step {
            Step::Extended => done.pulled = true,
            Step::Diverged => done.diverged += 1,
            // The computer that owns the file has not sent the rest yet.
            Step::Same | Step::Shorter => {}
        });
    }
    copy_folder(
        &journals.join(own),
        &shared.join(own),
        &mut done,
        |_, _, _| {},
    );
    // Only the owner writes to a folder. One that is missing altogether, such as the journal of an old
    // computer that came from an archive, is given once, under another name until it is whole.
    for device in devices(journals)? {
        if device == own || theirs.contains(&device) {
            continue;
        }
        let (from, to) = (shared.join(format!("{device}.part")), shared.join(&device));
        copy_folder(&journals.join(&device), &from, &mut done, |_, _, _| {});
        if from.is_dir() && done.failed.is_none() {
            fs::rename(&from, &to).map_err(at(&from))?;
        }
    }
    // This one counts before its first line is there.
    let mut computers = devices(&shared)?;
    computers.insert(own.to_owned());
    done.computers = computers.len();
    Ok(Exchanged::Done(done))
}

/// Takes the journals of `from`, which came out of an archive. Nothing goes the other way. Every file
/// is on this computer, so all of them are compared, also those that have less than the copy here.
pub fn take(journals: &Path, from: &Path, own: &str) -> Result<Exchanged, MirrorError> {
    if shares_id(&journals.join(own), &from.join(own))? {
        return Ok(Exchanged::SharedId);
    }
    let mut done = Exchange::default();
    for device in devices(from)?.iter().filter(|device| *device != own) {
        let (source, copy) = (from.join(device), journals.join(device));
        copy_folder(&source, &copy, &mut done, |done, name, step| match step {
            Step::Extended => done.pulled = true,
            Step::Diverged => done.diverged += 1,
            Step::Same | Step::Shorter => match begins(&source.join(name), &copy.join(name)) {
                Ok(true) => {}
                Ok(false) => done.diverged += 1,
                Err(cause) => {
                    done.failed.get_or_insert(cause);
                }
            },
        });
    }
    Ok(Exchanged::Done(done))
}

/// Whether the whole lines of `short` are the start of `long`.
fn begins(short: &Path, long: &Path) -> Result<bool, MirrorError> {
    let start = fs::read(short).map_err(at(short))?;
    let start = whole_lines(&start);
    Ok(start.is_empty() || fs::read(long).map_err(at(long))?.starts_with(start))
}

/// The bytes up to the end of the last line. The rest of it may still be on its way.
pub fn whole_lines(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().rposition(|byte| *byte == b'\n');
    &bytes[..end.map_or(0, |end| end + 1)]
}

/// Whether the folder has lines under our id that are not in our journal.
fn shares_id(ours: &Path, shared: &Path) -> Result<bool, MirrorError> {
    for name in files(shared)? {
        let (local, remote) = (ours.join(&name), shared.join(&name));
        let (local_len, remote_len) = (length(&local)?, length(&remote)?);
        // Two files of one size but with different lines are told apart by the next line of either.
        if local_len == remote_len || remote_len == 0 {
            continue;
        }
        if local_len < remote_len
            || !fs::read(&local)
                .map_err(at(&local))?
                .starts_with(&fs::read(&remote).map_err(at(&remote))?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn copy_folder(
    from: &Path,
    to: &Path,
    done: &mut Exchange,
    mut count: impl FnMut(&mut Exchange, &str, Step),
) {
    let names = match files(from) {
        Ok(names) => names,
        Err(cause) => {
            done.failed.get_or_insert(cause);
            return;
        }
    };
    for name in names {
        match extend(&from.join(&name), &to.join(&name)) {
            Ok(step) => count(done, &name, step),
            // A file that a cloud client holds is tried again next time.
            Err(cause) => {
                done.failed.get_or_insert(cause);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Same,
    Extended,
    /// The source has less than the copy.
    Shorter,
    /// The source does not begin with the copy.
    Diverged,
}

/// Appends to `to` the whole lines of `from` that it does not have.
fn extend(from: &Path, to: &Path) -> Result<Step, MirrorError> {
    let (from_len, to_len) = (length(from)?, length(to)?);
    // The sizes answer most of the time, and asking for them does not download a file that a cloud
    // client keeps online.
    if from_len == to_len {
        return Ok(Step::Same);
    }
    if from_len < to_len {
        return Ok(Step::Shorter);
    }
    let source = fs::read(from).map_err(at(from))?;
    let copy = if to_len == 0 {
        Vec::new()
    } else {
        fs::read(to).map_err(at(to))?
    };
    let Some(rest) = source.strip_prefix(copy.as_slice()) else {
        return Ok(Step::Diverged);
    };
    let whole = whole_lines(rest);
    if whole.is_empty() {
        return Ok(Step::Same);
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(at(folder))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(to)
        .map_err(at(to))?;
    file.write_all(whole).map_err(at(to))?;
    // A virtual drive may not know how to flush, and the next exchange checks the copy anyway.
    let _ = file.sync_data();
    Ok(Step::Extended)
}

/// Zero for a file that does not exist.
fn length(path: &Path) -> Result<u64, MirrorError> {
    match fs::metadata(path) {
        Ok(found) => Ok(found.len()),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(cause) => Err(at(path)(cause)),
    }
}

/// The folders named by a device id. Cloud clients add names of their own, such as "x (1)".
pub fn devices(root: &Path) -> Result<BTreeSet<String>, MirrorError> {
    names(root, |name, entry| is_id(name) && entry.path().is_dir())
}

/// The files named by a date, for the same reason.
pub fn files(folder: &Path) -> Result<BTreeSet<String>, MirrorError> {
    names(folder, |name, _| is_day_file(name))
}

/// An id as the app writes it. The same id in capitals is another name but, on Windows, the same file.
pub fn is_id(name: &str) -> bool {
    Uuid::parse_str(name).is_ok_and(|id| id.to_string() == name)
}

/// `YYYY-MM-DD.jsonl`.
pub fn is_day_file(name: &str) -> bool {
    name.strip_suffix(".jsonl").is_some_and(|date| {
        date.len() == 10
            && date.bytes().enumerate().all(|(index, byte)| {
                if index == 4 || index == 7 {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit()
                }
            })
    })
}

/// A missing folder has no names.
fn names(
    folder: &Path,
    wanted: impl Fn(&str, &fs::DirEntry) -> bool,
) -> Result<BTreeSet<String>, MirrorError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(cause) => return Err(at(folder)(cause)),
    };
    let mut found = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(at(folder))?;
        if let Some(name) = entry.file_name().to_str()
            && wanted(name, &entry)
        {
            found.insert(name.to_owned());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaa-0000-4000-8000-000000000000";
    const B: &str = "bbbbbbbb-0000-4000-8000-000000000000";
    const C: &str = "cccccccc-0000-4000-8000-000000000000";
    const DAY: &str = "2026-12-31.jsonl";

    /// Two computers and the folder between them.
    struct World {
        dir: tempfile::TempDir,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            for name in ["a", "b", "shared"] {
                fs::create_dir_all(dir.path().join(name).join("journal")).unwrap();
            }
            fs::remove_dir(dir.path().join("shared/journal")).unwrap();
            let world = Self { dir };
            assert_eq!(
                prepare(&world.path("shared"), &world.path("a")).unwrap(),
                world.path("shared")
            );
            world
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        fn write(&self, place: &str, device: &str, day: &str, text: &str) {
            let folder = self.path(place).join("journal").join(device);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(day), text).unwrap();
        }

        fn read(&self, place: &str, device: &str, day: &str) -> Option<String> {
            fs::read_to_string(self.path(place).join("journal").join(device).join(day)).ok()
        }

        fn sync(&self, place: &str, own: &str) -> Exchange {
            match exchange(&self.path(place).join("journal"), &self.path("shared"), own).unwrap() {
                Exchanged::Done(done) => {
                    assert!(done.failed.is_none(), "{:?}", done.failed);
                    done
                }
                Exchanged::SharedId => panic!("shared id"),
            }
        }
    }

    #[test]
    fn two_computers_end_up_with_the_same_journals() {
        let world = World::new();
        world.write("a", A, DAY, "a1\na2\n");
        world.write("b", B, DAY, "b1\n");
        assert!(!world.sync("a", A).pulled);
        let done = world.sync("b", B);
        assert!(done.pulled);
        assert_eq!(done.computers, 2);
        assert!(world.sync("a", A).pulled);
        assert_eq!(world.read("a", B, DAY).unwrap(), "b1\n");
        assert_eq!(world.read("b", A, DAY).unwrap(), "a1\na2\n");

        world.write("a", A, DAY, "a1\na2\na3\n");
        world.sync("a", A);
        assert!(world.sync("b", B).pulled);
        assert_eq!(world.read("b", A, DAY).unwrap(), "a1\na2\na3\n");
        assert!(!world.sync("b", B).pulled, "nothing new");
    }

    #[test]
    fn a_copy_cut_at_any_byte_goes_on_to_the_same_file() {
        let whole = "one\ntwo\nthree\n";
        for cut in 0..=whole.len() {
            let world = World::new();
            world.write("shared", A, DAY, whole);
            world.write("b", A, DAY, &whole[..cut]);
            world.sync("b", B);
            assert_eq!(world.read("b", A, DAY).unwrap(), whole, "cut at {cut}");
        }
    }

    #[test]
    fn an_unfinished_line_waits_for_its_end() {
        let world = World::new();
        world.write("a", A, DAY, "one\ntw");
        world.sync("a", A);
        assert_eq!(world.read("shared", A, DAY).unwrap(), "one\n");
        world.write("a", A, DAY, "one\ntwo\n");
        world.sync("a", A);
        assert_eq!(world.read("shared", A, DAY).unwrap(), "one\ntwo\n");
        world.write("a", A, "2027-01-01.jsonl", "tor");
        world.sync("a", A);
        assert_eq!(world.read("shared", A, "2027-01-01.jsonl"), None);
    }

    #[test]
    fn nothing_here_is_lost_when_the_folder_has_less() {
        let world = World::new();
        world.write("shared", A, DAY, "one\n");
        world.write("b", A, DAY, "one\ntwo\n");
        world.write("b", A, "2026-12-30.jsonl", "old\n");
        let done = world.sync("b", B);
        assert_eq!((done.pulled, done.diverged), (false, 0));
        assert_eq!(world.read("b", A, DAY).unwrap(), "one\ntwo\n");
        assert_eq!(world.read("b", A, "2026-12-30.jsonl").unwrap(), "old\n");
        // The folder belongs to the other computer, so nothing is added for it either.
        assert_eq!(world.read("shared", A, DAY).unwrap(), "one\n");
    }

    #[test]
    fn a_file_that_does_not_continue_the_copy_changes_nothing() {
        let world = World::new();
        world.write("shared", A, DAY, "other\nlines\n");
        world.write("b", A, DAY, "one\n");
        assert_eq!(world.sync("b", B).diverged, 1);
        assert_eq!(world.read("b", A, DAY).unwrap(), "one\n");
    }

    #[test]
    fn copies_that_a_cloud_made_are_left_out() {
        let world = World::new();
        world.write("shared", A, DAY, "one\n");
        world.write("shared", A, "2026-12-31 (1).jsonl", "x\n");
        world.write("shared", A, "2026-12-31-PC.jsonl", "x\n");
        world.write("shared", &format!("{A} (1)"), DAY, "x\n");
        let done = world.sync("b", B);
        assert_eq!(done.computers, 2, "the owner of the file and this one");
        assert_eq!(files(&world.path("b/journal").join(A)).unwrap().len(), 1);
        assert_eq!(devices(&world.path("b/journal")).unwrap().len(), 1);
    }

    #[test]
    fn the_journal_of_an_old_computer_is_given_once() {
        let world = World::new();
        world.write("a", C, DAY, "c1\n");
        world.write("a", C, "2026-12-30.jsonl", "c0\n");
        // A copy that was cut before.
        world.write("shared", &format!("{C}.part"), "2026-12-30.jsonl", "c0");
        world.sync("a", A);
        assert_eq!(world.read("shared", C, DAY).unwrap(), "c1\n");
        assert_eq!(world.read("shared", C, "2026-12-30.jsonl").unwrap(), "c0\n");
        world.write("a", C, DAY, "c1\nc2\n");
        world.sync("a", A);
        assert_eq!(world.read("shared", C, DAY).unwrap(), "c1\n");
    }

    #[test]
    fn a_second_computer_with_the_same_id_is_noticed() {
        let shared_id = |local: Option<&str>| {
            let world = World::new();
            world.write("shared", A, DAY, "one\ntwo\n");
            if let Some(text) = local {
                world.write("b", A, DAY, text);
            }
            let journals = world.path("b/journal");
            let found = exchange(&journals, &world.path("shared"), A).unwrap();
            assert_eq!(world.read("shared", A, DAY).unwrap(), "one\ntwo\n");
            matches!(found, Exchanged::SharedId)
        };
        assert!(shared_id(Some("one\nmine\nmore\n")));
        assert!(shared_id(Some("one\n")), "the folder knows more");
        assert!(shared_id(None), "a day that is gone here");
    }

    #[test]
    fn a_folder_that_is_gone_or_empty_is_not_filled_again() {
        let world = World::new();
        world.write("a", A, DAY, "one\n");
        let journals = world.path("a/journal");
        fs::remove_file(world.path("shared").join(MARKER)).unwrap();
        assert!(matches!(
            exchange(&journals, &world.path("shared"), A),
            Err(MirrorError::NotOurs)
        ));
        assert!(matches!(
            exchange(&journals, &world.path("gone"), A),
            Err(MirrorError::Missing)
        ));
        assert!(!world.path("gone").exists());
        fs::write(world.path("shared").join(MARKER), "{\"format\": 2}").unwrap();
        assert!(matches!(
            exchange(&journals, &world.path("shared"), A),
            Err(MirrorError::Newer)
        ));
    }

    #[test]
    fn a_folder_with_other_things_gets_one_inside() {
        let world = World::new();
        let drive = world.path("drive");
        fs::create_dir_all(&drive).unwrap();
        fs::write(drive.join("photo.jpg"), "x").unwrap();
        let target = prepare(&drive, &world.path("a")).unwrap();
        assert_eq!(target, drive.join(OWN_FOLDER));
        // The other computer may choose either of the two.
        assert_eq!(prepare(&drive, &world.path("b")).unwrap(), target);
        assert_eq!(prepare(&target, &world.path("b")).unwrap(), target);
        assert!(matches!(
            prepare(&world.path("a/journal"), &world.path("a")),
            Err(MirrorError::Overlap)
        ));
        assert!(matches!(
            prepare(world.dir.path(), &world.path("a")),
            Err(MirrorError::Overlap)
        ));
        assert!(matches!(
            prepare(&world.path("gone"), &world.path("a")),
            Err(MirrorError::Missing)
        ));
    }
}
