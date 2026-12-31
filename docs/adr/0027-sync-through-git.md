# ADR-0027: Sync through a Git repository

- Status: accepted and built
- Date: 2026-12-31

## Context

SPEC wants a private Git repository as the second way to sync. ADR-0026 has an engine that exchanges
journals with a folder, appends only what is missing and never deletes. Each computer writes only its
own files, so two of them never change the same one.

## Options

**How Git is reached**

1. A library inside the app, such as `git2` or `gix`. Nothing to install, but the app would have to deal
   with tokens, SSH keys and proxies, and store secrets.
2. **The installed Git.** The sign-in that already works in a terminal works here, and the app sees no
   password. Git has to be installed, and its answers are text.

**How the two ends meet**

1. Commit here, then pull with a merge or a rebase. A history that both sides change can stop in the
   middle and wait for a person.
2. **Take the state of the server, let the engine add to it, commit and push.** When another computer
   was first, do it again. Nothing is ever merged, because the engine knows how to put journals together.

## Decision

Option 2 in both groups.

**The copy** is `sync-git/` in the data folder. A round is: fetch, reset to the server, exchange files as
with a folder, commit, push. Up to five tries when others push at the same time. A commit that did not
reach the server is dropped by the next reset, and its lines are in the next commit, since the journal
still has them. The copy holds nothing of its own, so after any local failure, such as a lock left by a
crash, it is deleted and made again.

**Connecting** is the only step that may ask the user something. It works on a new copy beside the old
one and changes nothing when it fails. An empty repository gets the mark of ADR-0026 and a first push,
which shows that writing works. One with the mark is joined after a trial push. Any other is refused, so
no project gets journals by mistake. In the background, prompts of Git, of its credential manager and of
SSH are off, and Settings offers Sign in instead.

**A repository that lost the mark or the branch** is not filled again by itself, as with a folder.

**Safety**

- Only `https`, `ssh` and `name@host:path` are taken, and Git is told to allow only these protocols.
  Others can start programs. An address with a password or a token in it is refused, because it is shown
  on the screen and saved in a file.
- Hooks, signing, submodules and changes of line ends are off for this copy. Attributes in `.git/info`
  win over those in the repository, so a journal stays the same byte by byte.
- Commits are by "Keymind" with a made-up address. The name and the e-mail of the user stay out.
- Whether a repository is private cannot be asked of every server, so Settings says it must be.

**Git runs** without a console window, below normal priority in the background, and is stopped after 5
minutes (10 while the user signs in). As in ADR-0026, a round waits while a session runs.

**One place at a time.** The folder and the address are both remembered, so changing between them asks
nothing again. Picking Git without an address leaves sync as it was until Connect has worked.

## Consequences

- No new dependency. Without Git, Settings says where to get it.
- Each round with news is one commit, so the history grows by a few commits a day. The first fetch takes
  only the newest state, so a new computer does not download the history.
- Errors are recognised by the English text of Git, which is asked for with `LC_ALL=C`. An unknown one is
  shown as Git wrote it.
- Journals are there twice on this disk, and compressed once more inside `.git`.
- SSH needs a key that works without a question, and a server that was accepted once in a terminal.
- Deleting something from the repository does not delete it from its history. To take data back, the user
  deletes the repository.
- Tests use a repository on the disk, and one run of the real app used a local HTTPS server with a
  password. GitHub itself is left to a check by hand.
