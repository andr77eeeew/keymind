# ADR-0023: The tray and an app without a window

- Status: accepted and built
- Date: 2026-12-31

## Context

SPEC wants Keymind to live in the tray and to remind while its window is closed. Until now the app was
its window: closing it ended the process. Stage 6 needs a process that goes on without one, a way to
quit it, and a way to start it with Windows.

## Options

**The window after it is closed.**

1. Hide it. It opens at once and on the same screen, but the browser engine stays in memory all day for
   an app that is used for minutes.
2. Destroy it and make a new one when it is needed. The memory is free, and starting with Windows needs
   no window at all, so there is one way to open it instead of two. Opening takes longer and always
   starts on Home.

**What a "short session" is.** The mockups promise ten minutes in one place and five in another, and an
ordinary Adaptive session is about three.

**A second start of the app.** Allowed, as before, or handed to the copy that runs.

## Decision

**The window is destroyed** (option 2, the user's choice). `tauri.conf.json` creates none; `src/shell/`
builds it from that entry at the start, on a click in the tray and on a second start of the app. The
window ends its session before it goes, as it did before, and `ExitRequested` without a code is refused
while the app stays in the tray. The size and the maximized state are kept in memory for the next
window. The remembered setups come from the journal (ADR-0007), so Home loses nothing.

**The tray menu** has Start short session, Open Keymind, the two status lines and Quit. A left click
opens the window. The lines are redrawn after each pass of the projector, when a policy changes and at
midnight, never on a timer of their own. The clean mode has none, and without streaks there is no
streak line. The menu is described as plain rows and compared before it is drawn, so an unchanged menu
is left alone.

**Quit closes the window first,** which saves a running session, and ends the app after that. If the
window does not answer within four seconds, the app ends anyway: the keystrokes are in the journal in
batches, so at most the last batch is lost, as in a crash.

**A short session is Adaptive for five minutes** (the user's choice). Five minutes is what a day needs
for the streak (ADR-0013). The text fills six minutes at the measured speed, up to 700 words, so a good
day does not end it too early. It has no time limit: a limit would need a new kind of session, and the
length of a text is already part of the recipe. `recipe.v` stays 1, because a journaled recipe still
gives the same text. A session that runs and the first launch are never interrupted.

**The tray asks, the window does.** The request waits in the core until the window takes it, because a
new window cannot hear an event before its page has loaded. An open window is told to look.

**One copy.** `tauri-plugin-single-instance` hands a second start to the first copy, which opens its
window. Two copies would put two icons in the tray and write one journal from two processes. A run with
`KEYMIND_DATA_DIR` is let through, because it uses its own journal.

**Starting with Windows** uses `tauri-plugin-autostart`: the `Run` key of the user with `--tray`, which
opens no window. The app writes the key when the setting changes or when the program has moved, and
remembers which program it registered in `this-computer.json`. It does not repair the key at every
start, because that would undo the choice someone made in the Task Manager; Settings shows that choice
instead. Nothing is registered before the first launch is finished, in a development build or in a run
with `KEYMIND_DATA_DIR`.

**`this-computer.json` is not journaled.** It holds facts about one computer. They are not settings, and
on another computer they would be wrong. Losing the file only makes the app register itself again.

## Consequences

- Closing the window no longer frees `keymind.exe`. Quit it from the tray before `tauri build`, which
  replaces the file, and before `tauri dev`, which would only open the running copy.
- Starting `keymind.exe` from `target\release` once moves the autostart entry to that path. The
  installed copy takes it back at its next start.
- Measured on the development laptop: the window is ready 340 to 370 ms after the click, against 530 ms
  for a cold start of the app. With the window the app holds about 230 MB of private memory, in the tray
  8 MB.
- Without a tray (the setting is off, or Windows gives no icon) the app is a plain window again.
- The status lines are English, as the rest of the app, until the interface is translated.
