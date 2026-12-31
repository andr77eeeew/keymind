# ADR-0024: Reminders

- Status: accepted and built; the click is still to be confirmed by hand
- Date: 2026-12-31

## Context

SPEC wants one thing from the tray above all: to say that it is time to practise, at a fixed or a
"smart" time, never in quiet hours, with a click that opens a short session. It left open whether a
desktop app hears that click.

## Options

**Who shows the notification.**

1. `tauri-plugin-notification`. It hears a click only while the notification is on the screen, and an
   app that is started from `target\release` is shown as PowerShell.
2. `tauri-winrt-notification`, the crate under that plugin, with a name of our own in the registry.
   Windows then shows "Keymind" and its icon for an installed copy and for one from a folder.
3. A small window of our own. It works everywhere, but Do Not Disturb, the notification centre and the
   look of Windows would have to be rebuilt.

**A reminder whose time has passed while the computer was off.** Drop it, or show it later that day.

**Whose time Smart uses.** The hours with the most practice, or the usual first start of a day.

## Decision

**Option 2.** `HKCU\Software\Classes\AppUserModelId\dev.andrii.keymind` holds the name and the path of
the icon, which the app writes into its data folder. A run with `KEYMIND_DATA_DIR` shows nothing and
writes no key.

**The rules are a pure function** in `rules/reminders.rs`. The clock of the shell, which already wakes
once a minute, asks it. A reminder comes when all of this holds:

- none has come today on this computer, and "Quiet until tomorrow" is not chosen;
- its time has come, and the quiet hours do not cover this minute;
- the computer has been on, or awake, for ten minutes;
- the window of Keymind is not the active one;
- the daily goal is not met.

**A missed one comes later the same day** (the user's choice), because the rule only asks whether the
time has passed. Quiet hours that cover the time move it to their end. When they run to midnight,
nothing comes that day, and Settings says so next to them.

**Sleep is read from the clock.** Looks are a minute apart, so a gap of more than three minutes means
that the computer slept. It uses UTC, so daylight saving is no gap.

**Smart is the median** of the first start of the last 14 practice days, today left out. A median
ignores one late night. With fewer than five days it uses the fixed time, and Settings says that. A
start counts at the local time it was written with, so a trip does not shift the habit.

**The text** names the streak when it would break today, otherwise the weak spot: the slowest measured
transition into the focus key, or the key itself. It comes from the choice of the brain for the next
session, so the click trains what the text names. The clean mode, and a brain without enough samples,
say "Time for practice". The mockup says ten minutes; a short session is five (ADR-0023).

**The day of the last reminder is in `this-computer.json`,** saved before the notification is shown. If
it cannot be saved, nothing is shown, because otherwise it would come every minute.

**The first time the window closes into the tray,** a notification says once that Keymind still runs.

## Consequences

- Each computer reminds on its own. With sync at stage 7, practice on one stops the reminder on the
  other once its journal has arrived.
- Windows holds a notification back under Do Not Disturb. The app is not told and does not repeat it.
- A click needs the running app. After Quit, an old notification in the notification centre does
  nothing.
- A click cannot be tested by a script, because Windows hides its notifications from UI automation. One
  test waits for a real click:
  `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored a_click_is_heard`. If it fails, option 3
  is the way out.
- Reading the word list for the text keeps it in memory afterwards.
- Two new dependencies: `tauri-winrt-notification` and `windows-registry`. Neither changes the version
  of Tauri.
