//! Starting with Windows (ADR-0023). The plugin writes the `Run` key of the user. The app touches
//! it only when the setting or the path of the program changes, so turning it off in the Task
//! Manager stays off.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::{AutoLaunchManager, ManagerExt};

use super::local;
use crate::commands::AppState;
use crate::settings;

/// What Settings says beside the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AutostartState {
    On,
    Off,
    /// The setting is on, but Windows will not start the app: it was turned off in the Task Manager.
    Blocked,
    /// A development build or a test run, which never registers itself.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Leave,
    Enable,
    Disable,
}

/// `registered` is the program that was registered last, `exe` the one that runs now.
fn step(wanted: bool, registered: Option<&str>, exe: &str) -> Step {
    match (wanted, registered) {
        (true, Some(path)) if path == exe => Step::Leave,
        (true, _) => Step::Enable,
        (false, Some(_)) => Step::Disable,
        (false, None) => Step::Leave,
    }
}

/// The plugin is there only in a release build that uses the real data folder.
pub fn is_available() -> bool {
    !cfg!(debug_assertions) && !super::is_isolated()
}

/// Makes Windows follow the setting. Before the first steps are done nothing is registered, so the
/// app does not start with Windows for someone who has only looked at it.
pub fn apply(app: &AppHandle) {
    let (Some(manager), Some(state)) = (
        app.try_state::<AutoLaunchManager>(),
        app.try_state::<AppState>(),
    ) else {
        return;
    };
    let Ok(settings) = state.settings.lock().map(|settings| *settings) else {
        return;
    };
    let steps = settings::first_run(&settings, &state.paths.journal_root);
    if steps.theme || steps.test {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.display().to_string();
    let mut computer = local::load(&state.paths.this_computer);
    let done = match step(settings.autostart, computer.autostart_exe.as_deref(), &exe) {
        Step::Leave => return,
        Step::Enable => {
            computer.autostart_exe = Some(exe);
            manager.enable()
        }
        Step::Disable => {
            computer.autostart_exe = None;
            manager.disable()
        }
    };
    // After a failure nothing is remembered, so the next start tries again.
    if done.is_ok() {
        let _ = local::save(&state.paths.this_computer, &computer);
    }
}

pub fn state(app: &AppHandle) -> AutostartState {
    let wanted = app.try_state::<AppState>().is_some_and(|state| {
        state
            .settings
            .lock()
            .is_ok_and(|settings| settings.autostart)
    });
    if app.try_state::<AutoLaunchManager>().is_none() {
        return AutostartState::Unavailable;
    }
    match (wanted, app.autolaunch().is_enabled()) {
        (false, _) => AutostartState::Off,
        (true, Ok(false)) => AutostartState::Blocked,
        // Windows would not say, and guessing that it is blocked could be wrong.
        (true, _) => AutostartState::On,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "C:\\Keymind\\keymind.exe";

    #[test]
    fn it_registers_once_and_then_leaves_windows_alone() {
        assert_eq!(step(true, None, EXE), Step::Enable);
        // The user may have turned it off in the Task Manager since.
        assert_eq!(step(true, Some(EXE), EXE), Step::Leave);
    }

    #[test]
    fn a_program_that_moved_is_registered_again() {
        assert_eq!(step(true, Some("D:\\old\\keymind.exe"), EXE), Step::Enable);
    }

    #[test]
    fn turning_it_off_removes_only_what_was_registered() {
        assert_eq!(step(false, Some(EXE), EXE), Step::Disable);
        assert_eq!(step(false, None, EXE), Step::Leave);
    }
}
