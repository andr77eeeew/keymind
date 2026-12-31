# ADR-0028: Everything in one ZIP

- Status: accepted and built
- Date: 2026-12-31

## Context

SPEC wants to export and import all data as one ZIP: a backup, and a way to a new computer without a
shared place. The journal is the source of truth, so it is nearly all of the data. Settings are events
in it. Imported texts are not, and sync does not carry them (ADR-0026).

## Options

**What an import does with the data here**

1. Replace it. Easy to explain, and one wrong click loses weeks of practice.
2. **Add to it.** The rules of sync already say how two journals come together, and an import can be
   repeated without harm. It cannot bring an old state back.

**How the archive is read**

1. Straight into the data folder. No second copy, but an archive that turns out to be damaged in the
   middle has already changed something.
2. **Into a folder beside the data, all of it, and only then into the journal.** For a moment the data is
   on the disk twice.

## Decision

Option 2 in both groups.

**Inside** are `keymind-export.json` with the version of the layout, `journal/<device-id>/<date>.jsonl`
for every computer whose journal is here, and `imports/` with the texts and the place reached in each.
Left out: the database, which is worked out from the journals; the device id, so a new computer writes a
journal of its own; paths of code folders and the address of the sync, which mean nothing elsewhere.

**An export** takes whole lines only, so it may run during a session. It is written beside the chosen
name and renamed at the end, so a full disk leaves an older archive as it was.

**An import** uses the engine of ADR-0026 in one direction. Lines that are missing are appended, and a
file that does not match the copy here is left out and counted. Here all files are local, so even a
shorter file is compared, which sync avoids for the sake of cloud drives. Lines under the id of this
computer that it did not write mean a copied data folder, and are handled as sync does: this computer
takes a new id. A text is added when its id is not here, and one that is here keeps its place. The
import and the sync never write journals at the same time.

**The answer** names the sessions that are new in the statistics. They are counted there after the
projector has caught up, because the same session can come twice and counts once.

**An archive is not trusted.** Only the names above are unpacked, so no name can lead to another folder.
The limits are 512 MB a file, 4 GB in all and 100,000 files, counted on what really comes out and not on
what the archive says. An export keeps to the same limits, so it can always be read back. Texts go
through the same cleaning as a new import. A newer layout is refused with advice to update.

## Consequences

- No new dependency: the `zip` crate already reads EPUB.
- The archive is not encrypted and holds everything that was typed. Settings says so.
- An import cannot undo anything. To go back to an old state, the user starts with an empty data folder.
- A text that was deleted here comes back with an archive that has it. The same book imported on two
  computers has two ids, so it is there twice after an import.
- Imported settings follow the rule of sync: the latest change wins, and the three settings of a computer
  stay its own.
- The mockup speaks of journals and settings. Settings also names the texts and says where the ZIP was
  saved.
