# ADR-0026: Sync through a folder

- Status: accepted and built
- Date: 2026-12-31

## Context

Stage 7 brings the practice of several computers together. SPEC wants a folder of Google Drive,
OneDrive or Dropbox first, then Git. The ground is ready: each device writes only its own
`journal/<device-id>/` (ADR-0001, ADR-0003), and the projector takes journals that arrive late
(ADR-0008). ADR-0003 expected that the journal folder itself would become configurable.

A cloud folder is a poor place to write into. The drive may be missing, the client may hold a file, and
it may keep files online only. How clients treat a file that keeps growing is not documented, so the
design must not depend on it.

## Options

**Where the journal is written**

1. In the shared folder. One copy, no extra code, and every problem of the folder becomes a lost
   keystroke.
2. **Where it always was, with a copy in the shared folder.** Typing never waits for a cloud. The data
   is stored twice, which is 13 MB for two months of real use.

**How a file is copied**

1. Whole, when size or time differ. Simple, but a torn copy looks like a changed file, and a day file is
   sent again after each session.
2. **Only the missing end.** A journal file only grows, so the shorter of two copies must be the start of
   the longer one. The start is compared and whole lines are appended. A copy cut by a crash is still
   such a start and goes on next time.

**Settings from other computers.** All are shared, none are, or shared with exceptions. The user chose
shared, except the three that belong to a computer: `autostart`, `tray` and `paper_figure`.

## Decision

Option 2 in both groups.

**The folder** holds `keymind-sync.json`, which marks it and gives the version of the format, and
`journal/<device-id>/<date>.jsonl`. An empty folder is used as it is. In one with other things a folder
`Keymind journals` is made. A folder without the mark is never written to, so an unplugged drive or an
emptied folder is not filled again by itself: Settings says what is wrong and the user decides.

**Each computer writes only its own journals and reads only the others.** Files are never deleted or
shortened, here or there. Only names that are a date, in folders named by a UUID, are read, which leaves
out copies such as `2026-12-31 (1).jsonl` that a client makes. A device that the folder does not have at
all, such as an old computer from an archive, is given once, under a temporary name until it is whole.

**When copies do not match.** A file of another computer that does not continue the copy here is left
alone and counted in Settings. Lines under our own id that we did not write mean that two computers have
one id, which happens when the data folder is copied. This computer then takes a new id and moves its
whole journal to that name. What both have in common is there twice, and the projector already drops
repeated lines by session and number, so nothing is lost or counted twice.

**When.** At the start, after each session, every 15 minutes and by a button, on a thread of its own. It
waits while a session runs; two minutes without keys count as its end. The app waits up to 5 seconds for
an exchange when it ends. New lines ask the projector for a pass.

**Settings.** The projector keeps the last change of each setting per device in `settings_latest`
(schema 12, one rebuild). After each pass the core applies the latest one over all devices, compared as
moments and not as text. A change made here a moment ago may not be in that table yet, so the core
remembers its own changes since the start and an older value never replaces them.

**The place belongs to this computer.** On or off, the folder and the time of the last sync are in
`this-computer.json`, not in the journal: the path is another one on every computer. The page never
sends a path, it only asks the core to open the dialog, as with folders of code (ADR-0016).

**What Settings says.** Journals hold everything typed, also pasted texts, Zen and own code, without
encryption. ADR-0016 promised to repeat that here.

## Consequences

- A lost connection, a full cloud or a missing drive never touches typing. It is one line in Settings.
- A setting chosen on a new computer is newer than the ones that arrive, so the theme picked in its
  first steps reaches the other computers.
- Imported texts and lists of code folders do not travel. ADR-0028 will put the texts in the archive.
- A computer whose clock is wrong can win with an old setting. Statistics do not depend on it.
- Two files of the same size are taken as equal without reading them. That keeps a client from
  downloading files that it holds online, and a difference shows as soon as one of them grows.
- To take data out of the shared folder, the user deletes it there. Keymind does not put it back into a
  folder without the mark, but it does into one that keeps the mark.
- ADR-0027 adds a Git repository as a second place for the same exchange.
- Real clouds are not covered by tests. Two data folders with one folder between them are.
