//! Sync through a private Git repository (ADR-0027). For the engine of ADR-0026 a repository is a
//! folder: a working copy in the data folder of the app. This brings the copy up to date, lets the
//! engine exchange files with it, and pushes what is new.
//!
//! The copy is only a means. Everything in it is in the repository or in the journal, so it is thrown
//! away and made again when it breaks. It runs the installed Git, which knows how the user signs in, so
//! no password or token passes through the app.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::mirror::{self, Exchange, MirrorError};

const BRANCH: &str = "main";
const REMOTE_BRANCH: &str = "refs/remotes/origin/main";
/// Another computer may push between our fetch and our push.
const ATTEMPTS: usize = 5;
const LIMIT: Duration = Duration::from_secs(5 * 60);
/// A connect waits for the user to sign in.
const LIMIT_WITH_USER: Duration = Duration::from_secs(10 * 60);

/// They win over attributes and settings of the user and of the repository: a file must stay as it is
/// byte by byte, or it would no longer begin like the copy here.
const ATTRIBUTES: &str = "* -text -ident -filter -working-tree-encoding\n";

/// Settings of the user that must not apply to this copy: hooks, signing and changes of line ends.
const CONFIG: [&str; 14] = [
    "core.hooksPath=/dev/null",
    "core.autocrlf=false",
    "core.safecrlf=false",
    "core.symlinks=false",
    "core.fsmonitor=false",
    "core.longpaths=true",
    "commit.gpgSign=false",
    "push.gpgSign=false",
    "push.followTags=false",
    "submodule.recurse=false",
    "fetch.recurseSubmodules=false",
    "advice.detachedHead=false",
    // A connection that brings nothing for half a minute is dead.
    "http.lowSpeedLimit=1",
    "http.lowSpeedTime=30",
];

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("Git is not installed. Get it from git-scm.com and start Keymind again.")]
    NoGit,
    #[error("{0}")]
    Address(&'static str),
    #[error("Could not reach the server. Keymind tries again later.")]
    Offline,
    #[error("Git could not sign in to the server.")]
    SignIn,
    #[error("The repository was not found. Check the address, and that your account can open it.")]
    NotFound,
    #[error("Your account may not write to this repository.")]
    Denied,
    #[error(
        "SSH does not know this server yet. Connect to it once in a terminal and accept its key."
    )]
    UnknownHost,
    #[error("This repository holds other things. Make an empty private one for Keymind.")]
    Foreign,
    #[error(
        "The repository has no Keymind journals any more. Connect it again to start over in it."
    )]
    Emptied,
    #[error("A newer version of Keymind made this repository. Update Keymind on this computer.")]
    Newer,
    #[error("The server did not take the journals: {0}")]
    Refused(String),
    #[error("Git took too long. Keymind tries again later.")]
    TooLong,
    #[error("Git failed: {0}")]
    Failed(String),
    #[error(transparent)]
    Mirror(#[from] MirrorError),
    #[error("Could not prepare the copy of the repository: {0}")]
    Io(#[from] io::Error),
}

/// An address that is safe to give to Git and to show on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(String);

impl Address {
    /// Takes `https://`, `ssh://` and `name@host:path`. Others are not needed, and some of them make
    /// Git run a program.
    pub fn parse(text: &str) -> Result<Self, GitError> {
        const HOW: &str = "Use an address like https://github.com/you/journals.git or git@github.com:you/journals.git.";
        let text = text.trim();
        if text.is_empty() || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(GitError::Address(HOW));
        }
        if let Some(rest) = text.strip_prefix("https://") {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            if host.contains('@') || path.contains('?') || path.contains('#') {
                return Err(GitError::Address(
                    "Take the name, password or token out of the address. Git asks for them itself.",
                ));
            }
            if !is_host(host) || path.is_empty() {
                return Err(GitError::Address(HOW));
            }
        } else if let Some(rest) = text.strip_prefix("ssh://") {
            let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
            let (name, host) = place.rsplit_once('@').unwrap_or(("git", place));
            if name.contains(':') {
                return Err(GitError::Address("Take the password out of the address."));
            }
            if !is_name(name) || !is_host(host) || path.is_empty() {
                return Err(GitError::Address(HOW));
            }
        } else {
            let parts = text
                .split_once(':')
                .and_then(|(place, path)| Some((place.split_once('@')?, path)));
            let good = parts.is_some_and(|((name, host), path)| {
                is_name(name) && is_name(host) && !path.is_empty() && !path.starts_with('-')
            });
            if !good {
                return Err(GitError::Address(HOW));
            }
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A repository on this disk, instead of a server.
    #[cfg(test)]
    pub fn local(path: &Path) -> Self {
        Self(format!(
            "file:///{}",
            path.display().to_string().replace('\\', "/")
        ))
    }
}

/// A name that cannot be taken for an option.
fn is_name(text: &str) -> bool {
    !text.starts_with('-')
        && !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// A name with a port or without one.
fn is_host(text: &str) -> bool {
    let (host, port) = text.split_once(':').unwrap_or((text, "443"));
    is_name(host) && port.parse::<u16>().is_ok()
}

/// Connects a repository and returns the copy made for it, which `replace` puts in its place. The user
/// is there, so Git may open a window to sign in. An empty repository gets the mark at once, which also
/// shows that pushing works.
pub fn connect(copy: &Path, address: &Address) -> Result<PathBuf, GitError> {
    let fresh = copy.with_extension("new");
    let git = Git {
        copy: fresh.clone(),
        with_user: true,
    };
    let connected = git.make(address).and_then(|()| {
        for _ in 0..ATTEMPTS {
            let first = match git.remote_branch()? {
                Remote::Empty => {
                    mirror::mark(&git.copy)?;
                    git.commit()?;
                    true
                }
                Remote::Ours => {
                    git.follow()?;
                    false
                }
                Remote::Foreign => return Err(GitError::Foreign),
            };
            if git.push(!first)? {
                return Ok(());
            }
            git.fetch(false)?;
        }
        Err(GitError::TooLong)
    });
    match connected {
        Ok(()) => Ok(fresh),
        Err(cause) => {
            let _ = remove(&fresh);
            Err(cause)
        }
    }
}

/// Puts the copy that `connect` made in the place of the one before.
pub fn replace(copy: &Path, fresh: &Path) -> Result<(), GitError> {
    remove(copy)?;
    fs::rename(fresh, copy)?;
    Ok(())
}

/// Fetches, lets `mirror` exchange files with the copy, and pushes. Never asks the user for anything.
pub fn exchange(
    copy: &Path,
    address: &Address,
    mut mirror: impl FnMut(&Path) -> Result<Exchange, MirrorError>,
) -> Result<Exchange, GitError> {
    let git = Git {
        copy: copy.to_path_buf(),
        with_user: false,
    };
    let mut remade = false;
    for _ in 0..ATTEMPTS {
        match git.round(address, &mut mirror) {
            Ok(Some(done)) => return Ok(done),
            // Another computer was first.
            Ok(None) => {}
            // A lock or a file that a crash left behind. The copy holds nothing of its own.
            Err(GitError::Failed(_)) if !remade => {
                remade = true;
                remove(copy)?;
            }
            Err(cause) => return Err(cause),
        }
    }
    Err(GitError::TooLong)
}

enum Remote {
    Empty,
    Ours,
    Foreign,
}

struct Git {
    copy: PathBuf,
    with_user: bool,
}

impl Git {
    /// `None` when the push came too late.
    fn round(
        &self,
        address: &Address,
        mirror: &mut impl FnMut(&Path) -> Result<Exchange, MirrorError>,
    ) -> Result<Option<Exchange>, GitError> {
        if self.copy.join(".git").is_dir() {
            self.fetch(false)?;
        } else {
            self.make(address)?;
        }
        match self.remote_branch()? {
            Remote::Ours => self.follow()?,
            Remote::Empty | Remote::Foreign => return Err(GitError::Emptied),
        }
        let done = mirror(&self.copy)?;
        // A commit that was never pushed is gone by now, and its lines are in this one.
        if !self.commit()? || self.push(false)? {
            Ok(Some(done))
        } else {
            Ok(None)
        }
    }

    /// Makes the copy from nothing.
    fn make(&self, address: &Address) -> Result<(), GitError> {
        remove(&self.copy)?;
        fs::create_dir_all(&self.copy)?;
        let branch = format!("--initial-branch={BRANCH}");
        self.run(&["init", "--quiet", "--template=", &branch])?;
        let info = self.copy.join(".git").join("info");
        fs::create_dir_all(&info)?;
        fs::write(info.join("attributes"), ATTRIBUTES)?;
        self.run(&["remote", "add", "origin", address.as_str()])?;
        // Older versions of the files are of no use here.
        self.fetch(true)
    }

    fn fetch(&self, newest: bool) -> Result<(), GitError> {
        let mut args = vec!["fetch", "--quiet", "--no-tags", "--prune"];
        if newest {
            args.push("--depth=1");
        }
        args.extend(["origin", "+refs/heads/*:refs/remotes/origin/*"]);
        let output = self.output(&args)?;
        if output.good {
            Ok(())
        } else if newest && output.err.trim().is_empty() {
            // Git fails without a word when it is asked for the newest commit of an empty repository.
            self.fetch(false)
        } else {
            Err(explain(&output.err))
        }
    }

    fn remote_branch(&self) -> Result<Remote, GitError> {
        let branches = self.run(&["for-each-ref", "--format=%(refname)", "refs/remotes/origin"])?;
        if branches.trim().is_empty() {
            return Ok(Remote::Empty);
        }
        let files = if branches.lines().any(|branch| branch == REMOTE_BRANCH) {
            self.run(&["ls-tree", "--name-only", REMOTE_BRANCH])?
        } else {
            String::new()
        };
        if files.lines().any(|file| file == mirror::MARKER) {
            Ok(Remote::Ours)
        } else {
            Ok(Remote::Foreign)
        }
    }

    /// Makes the files what they are in the repository.
    fn follow(&self) -> Result<(), GitError> {
        self.run(&["reset", "--quiet", "--hard", REMOTE_BRANCH])?;
        // What a push that failed has left behind.
        self.run(&["clean", "--quiet", "-ffdx"])?;
        match mirror::check(&self.copy) {
            Err(MirrorError::Newer) => Err(GitError::Newer),
            checked => Ok(checked?),
        }
    }

    /// False when there is nothing new.
    fn commit(&self) -> Result<bool, GitError> {
        self.run(&["add", "--all", "--force", "."])?;
        if self.run(&["status", "--porcelain"])?.trim().is_empty() {
            return Ok(false);
        }
        self.run(&["commit", "--quiet", "--no-verify", "-m", "Add journals"])?;
        Ok(true)
    }

    /// False when another computer pushed first.
    fn push(&self, only_try: bool) -> Result<bool, GitError> {
        let branch = format!("HEAD:refs/heads/{BRANCH}");
        let mut args = vec!["push", "--porcelain", "--no-verify"];
        if only_try {
            args.push("--dry-run");
        }
        args.extend(["origin", &branch]);
        let output = self.output(&args)?;
        let text = format!("{}\n{}", output.out, output.err);
        if output.good {
            Ok(true)
        } else if text.contains("[rejected]") || text.contains("cannot lock ref") {
            Ok(false)
        } else {
            Err(match explain(&text) {
                GitError::Failed(reason) => GitError::Refused(reason),
                known => known,
            })
        }
    }

    /// Runs a command on the copy alone.
    fn run(&self, args: &[&str]) -> Result<String, GitError> {
        let output = self.output(args)?;
        if output.good {
            Ok(output.out)
        } else {
            Err(GitError::Failed(reason(&output.err)))
        }
    }

    fn output(&self, args: &[&str]) -> Result<Output, GitError> {
        for program in programs() {
            let mut command = Command::new(program);
            command.current_dir(&self.copy);
            // Without them Git would look for a repository in the folders above.
            if args.first() != Some(&"init") {
                command
                    .env("GIT_DIR", self.copy.join(".git"))
                    .env("GIT_WORK_TREE", &self.copy);
            }
            self.prepare(&mut command);
            match command.args(args).spawn() {
                Ok(child) if self.with_user => return wait(child, LIMIT_WITH_USER),
                Ok(child) => return wait(child, LIMIT),
                Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
                Err(cause) => return Err(cause.into()),
            }
        }
        Err(GitError::NoGit)
    }

    fn prepare(&self, command: &mut Command) {
        for setting in CONFIG {
            command.args(["-c", setting]);
        }
        let protocols = if cfg!(test) { "file" } else { "https:ssh" };
        command
            .env("GIT_ALLOW_PROTOCOL", protocols)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .env_remove("GIT_INDEX_FILE")
            // The commits are of the app. The name and the address of the user stay out of them.
            .env("GIT_AUTHOR_NAME", "Keymind")
            .env("GIT_AUTHOR_EMAIL", "keymind@localhost")
            .env("GIT_COMMITTER_NAME", "Keymind")
            .env("GIT_COMMITTER_EMAIL", "keymind@localhost")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !self.with_user {
            command
                .args(["-c", "core.askPass="])
                .env_remove("GIT_ASKPASS")
                .env("SSH_ASKPASS_REQUIRE", "never")
                .env("GCM_INTERACTIVE", "0");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            // A session may start while Git still works.
            let priority = if self.with_user {
                0
            } else {
                BELOW_NORMAL_PRIORITY_CLASS
            };
            command.creation_flags(CREATE_NO_WINDOW | priority);
        }
    }
}

/// Where Git may be. The path of this process is older than a Git that was installed a moment ago.
fn programs() -> Vec<PathBuf> {
    let mut found = vec![PathBuf::from("git")];
    for (variable, folder) in [("ProgramFiles", "Git"), ("LOCALAPPDATA", "Programs/Git")] {
        if let Some(root) = std::env::var_os(variable) {
            found.push(PathBuf::from(root).join(folder).join("cmd/git.exe"));
        }
    }
    found
}

struct Output {
    good: bool,
    out: String,
    err: String,
}

/// Waits for the end of a command, but no longer than `limit`.
fn wait(mut child: Child, limit: Duration) -> Result<Output, GitError> {
    let until = Instant::now() + limit;
    let (out, err) = (read(child.stdout.take()), read(child.stderr.take()));
    let good = loop {
        if let Some(status) = child.try_wait()? {
            break status.success();
        }
        if Instant::now() >= until {
            let _ = child.kill();
            return Err(GitError::TooLong);
        }
        thread::sleep(Duration::from_millis(10));
    };
    // A helper that Git has left running may hold them open, so this does not wait for their end.
    let text = |from: &mpsc::Receiver<String>| {
        from.recv_timeout(Duration::from_secs(5))
            .unwrap_or_default()
    };
    Ok(Output {
        good,
        out: text(&out),
        err: text(&err),
    })
}

fn read(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = sender.send(String::from_utf8_lossy(&bytes).into_owned());
        });
    }
    receiver
}

/// What a failed talk with the server means for the user.
fn explain(text: &str) -> GitError {
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["Host key verification failed"]) {
        GitError::UnknownHost
    } else if has(&["returned error: 403", "Permission to "]) {
        GitError::Denied
    } else if has(&[
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "Permission denied (",
        "returned error: 401",
    ]) {
        GitError::SignIn
    } else if has(&[
        "not found",
        "returned error: 404",
        "does not appear to be a git repository",
    ]) {
        GitError::NotFound
    } else if has(&[
        "Could not resolve host",
        "Failed to connect",
        "Could not connect",
        "Connection refused",
        "Connection timed out",
        "Connection reset",
        "Operation too slow",
        "Recv failure",
        "Send failure",
        "returned error: 5",
    ]) {
        GitError::Offline
    } else {
        GitError::Failed(reason(text))
    }
}

/// The line that says why, without the rest of what Git writes.
fn reason(text: &str) -> String {
    let refused = text
        .lines()
        .find(|line| line.starts_with('!'))
        .and_then(|line| line.rsplit('\t').next());
    let line = refused
        .or_else(|| {
            text.lines().find_map(|line| {
                ["fatal: ", "error: "]
                    .iter()
                    .find_map(|p| line.strip_prefix(p))
            })
        })
        .or_else(|| text.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or("it gave no reason");
    line.trim().chars().take(200).collect()
}

/// Files of Git are read-only, which `remove_dir_all` can deal with.
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => Err(cause),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaa-0000-4000-8000-000000000000";
    const B: &str = "bbbbbbbb-0000-4000-8000-000000000000";
    const DAY: &str = "2026-12-31.jsonl";

    /// Two computers and a repository between them.
    struct World {
        dir: tempfile::TempDir,
        address: Address,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            for name in ["server", "other", "a/journal", "b/journal"] {
                fs::create_dir_all(dir.path().join(name)).unwrap();
            }
            let world = Self {
                address: Address::local(&dir.path().join("server")),
                dir,
            };
            world.git("server", &["init", "--quiet", "--bare"]);
            world
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        /// A plain Git command, as the user or a server would run it.
        fn git(&self, place: &str, args: &[&str]) -> String {
            let output = Command::new("git")
                .args(["-c", "user.name=x", "-c", "user.email=x@localhost"])
                .args(["-c", "commit.gpgSign=false"])
                .args(args)
                .current_dir(self.path(place))
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap()
        }

        fn connect(&self, place: &str) -> Result<(), GitError> {
            let copy = self.path(place).join("sync-git");
            let fresh = connect(&copy, &self.address)?;
            replace(&copy, &fresh)
        }

        fn write(&self, place: &str, device: &str, text: &str) {
            let folder = self.path(place).join("journal").join(device);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(DAY), text).unwrap();
        }

        fn read(&self, place: &str, device: &str) -> Option<String> {
            fs::read_to_string(self.path(place).join("journal").join(device).join(DAY)).ok()
        }

        fn on_server(&self, device: &str) -> String {
            self.git("server", &["show", &format!("main:journal/{device}/{DAY}")])
        }

        fn sync(&self, place: &str, own: &str) -> Result<Exchange, GitError> {
            let journals = self.path(place).join("journal");
            exchange(&self.path(place).join("sync-git"), &self.address, |copy| {
                match mirror::exchange(&journals, copy, own)? {
                    mirror::Exchanged::Done(done) => Ok(done),
                    mirror::Exchanged::SharedId => panic!("shared id"),
                }
            })
        }
    }

    #[test]
    fn two_computers_meet_in_a_repository() {
        let world = World::new();
        world.connect("a").unwrap();
        world.connect("b").unwrap();
        // Line ends of both kinds have to stay as they are.
        world.write("a", A, "a1\na2\r\n");
        world.write("b", B, "b1\n");
        assert!(!world.sync("a", A).unwrap().pulled);
        let done = world.sync("b", B).unwrap();
        assert!(done.pulled);
        assert_eq!(done.computers, 2);
        assert!(world.sync("a", A).unwrap().pulled);
        assert_eq!(world.read("a", B).unwrap(), "b1\n");
        assert_eq!(world.read("b", A).unwrap(), "a1\na2\r\n");

        let commits = world.git("server", &["rev-list", "--count", "main"]);
        world.sync("a", A).unwrap();
        world.sync("b", B).unwrap();
        assert_eq!(
            world.git("server", &["rev-list", "--count", "main"]),
            commits,
            "nothing new, no commit"
        );
        let authors = world.git("server", &["log", "--format=%an %ae %cn %ce", "main"]);
        assert!(
            authors
                .lines()
                .all(|line| line == "Keymind keymind@localhost Keymind keymind@localhost")
        );
    }

    #[test]
    fn a_push_that_comes_too_late_is_made_again() {
        let world = World::new();
        world.connect("a").unwrap();
        world.connect("b").unwrap();
        world.write("a", A, "a1\n");
        world.write("b", B, "b1\n");
        let journals = world.path("a/journal");
        let mut rounds = 0;
        exchange(&world.path("a/sync-git"), &world.address, |copy| {
            rounds += 1;
            if rounds == 1 {
                // Between the fetch and the push of the first computer.
                world.sync("b", B).unwrap();
            }
            match mirror::exchange(&journals, copy, A)? {
                mirror::Exchanged::Done(done) => Ok(done),
                mirror::Exchanged::SharedId => panic!("shared id"),
            }
        })
        .unwrap();
        assert_eq!(rounds, 2);
        assert_eq!(world.on_server(A), "a1\n");
        assert_eq!(world.on_server(B), "b1\n");
        assert_eq!(world.read("a", B).unwrap(), "b1\n");
    }

    #[test]
    fn a_server_that_is_away_loses_nothing() {
        let world = World::new();
        world.connect("a").unwrap();
        world.write("a", A, "a1\n");
        fs::rename(world.path("server"), world.path("away")).unwrap();
        assert!(world.sync("a", A).is_err());
        fs::rename(world.path("away"), world.path("server")).unwrap();
        world.write("a", A, "a1\na2\n");
        world.sync("a", A).unwrap();
        assert_eq!(world.on_server(A), "a1\na2\n");
    }

    #[test]
    fn a_broken_copy_is_made_again() {
        let world = World::new();
        world.connect("a").unwrap();
        world.write("a", A, "a1\n");
        world.sync("a", A).unwrap();
        // What a crash leaves behind.
        fs::write(world.path("a/sync-git/.git/index.lock"), "").unwrap();
        world.write("a", A, "a1\na2\n");
        world.sync("a", A).unwrap();
        assert_eq!(world.on_server(A), "a1\na2\n");
        fs::remove_dir_all(world.path("a/sync-git")).unwrap();
        world.write("a", A, "a1\na2\na3\n");
        world.sync("a", A).unwrap();
        assert_eq!(world.on_server(A), "a1\na2\na3\n");
    }

    #[test]
    fn a_repository_with_other_things_is_left_alone() {
        for branch in ["main", "master"] {
            let world = World::new();
            world.git("other", &["init", "--quiet", "-b", branch]);
            fs::write(world.path("other/README.md"), "mine").unwrap();
            world.git("other", &["add", "."]);
            world.git("other", &["commit", "--quiet", "--no-verify", "-m", "x"]);
            world.git(
                "other",
                &["push", "--quiet", world.address.as_str(), branch],
            );
            let before = world.git("server", &["for-each-ref"]);
            assert!(matches!(world.connect("a"), Err(GitError::Foreign)));
            assert_eq!(world.git("server", &["for-each-ref"]), before);
            assert!(!world.path("a/sync-git.new").exists());
            assert!(!world.path("a/sync-git").exists());
        }
    }

    #[test]
    fn a_repository_that_was_emptied_is_not_filled_again() {
        let world = World::new();
        world.connect("a").unwrap();
        world.write("a", A, "a1\n");
        world.git("server", &["update-ref", "-d", "refs/heads/main"]);
        assert!(matches!(world.sync("a", A), Err(GitError::Emptied)));
        world.connect("a").unwrap();
        world.sync("a", A).unwrap();
        assert_eq!(world.on_server(A), "a1\n");
    }

    #[test]
    fn hooks_and_attributes_change_nothing() {
        let world = World::new();
        world.connect("a").unwrap();
        // Attributes that came with the repository would turn line ends around.
        world.git(
            "other",
            &[
                "clone",
                "--quiet",
                "-b",
                "main",
                world.address.as_str(),
                "x",
            ],
        );
        fs::write(world.path("other/x/.gitattributes"), "* text eol=crlf\n").unwrap();
        world.git("other/x", &["add", "."]);
        world.git("other/x", &["commit", "--quiet", "--no-verify", "-m", "x"]);
        world.git("other/x", &["push", "--quiet", "origin", "HEAD:main"]);
        let hooks = world.path("a/sync-git/.git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").unwrap();
        fs::write(hooks.join("post-commit"), "#!/bin/sh\ntouch ran\n").unwrap();
        world.write("a", A, "a1\n");
        world.sync("a", A).unwrap();
        world.connect("b").unwrap();
        world.sync("b", B).unwrap();
        assert_eq!(world.on_server(A), "a1\n");
        assert_eq!(world.read("b", A).unwrap(), "a1\n");
        assert!(!world.path("a/sync-git/ran").exists());
    }

    #[test]
    fn only_plain_addresses_are_taken() {
        for good in [
            "https://github.com/you/journals.git",
            "  https://git.example.com:8443/you/journals ",
            "ssh://git@example.com:2222/you/journals.git",
            "ssh://example.com/journals",
            "git@github.com:you/journals.git",
        ] {
            assert_eq!(Address::parse(good).unwrap().as_str(), good.trim());
        }
        for bad in [
            "",
            "github.com/you/journals",
            "http://github.com/you/journals",
            "https://github.com",
            "https://you@github.com/you/journals",
            "https://you:secret@github.com/you/journals",
            "https://github.com/you/journals?token=secret",
            "ssh://git:secret@example.com/journals",
            "ssh://-oProxyCommand=calc/journals",
            "-oProxyCommand=calc@example.com:journals",
            "git@-oProxyCommand=calc:journals",
            "git@example.com:--upload-pack=calc",
            "ext::sh -c calc",
            "ext::calc",
            "file:///C:/journals",
            "C:\\journals",
            "https://github.com/you/a b",
        ] {
            assert!(
                matches!(Address::parse(bad), Err(GitError::Address(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn errors_are_told_apart() {
        let of = |text| explain(text).to_string();
        for (text, wanted) in [
            (
                "fatal: unable to access 'https://x/': Could not resolve host: x",
                GitError::Offline,
            ),
            (
                "fatal: unable to access 'https://x/': The requested URL returned error: 503",
                GitError::Offline,
            ),
            (
                "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
                GitError::SignIn,
            ),
            (
                "git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.",
                GitError::SignIn,
            ),
            (
                "remote: Permission to a/b.git denied to c.\nfatal: unable to access 'https://x/': The requested URL returned error: 403",
                GitError::Denied,
            ),
            (
                "remote: Repository not found.\nfatal: repository 'https://x/' not found",
                GitError::NotFound,
            ),
            (
                "Host key verification failed.\nfatal: Could not read from remote repository.",
                GitError::UnknownHost,
            ),
        ] {
            assert_eq!(of(text), wanted.to_string(), "{text}");
        }
        assert_eq!(of("warning: x\nfatal: odd"), "Git failed: odd");
        assert_eq!(
            reason(
                "To https://x\n!\tHEAD:refs/heads/main\t[remote rejected] (hook declined)\nDone"
            ),
            "[remote rejected] (hook declined)"
        );
    }
}
