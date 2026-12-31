//! Windows notifications (ADR-0024). Windows draws them and holds them back under Do Not Disturb; this
//! only gives the text and hears the click, which works while the app runs.

use std::fs;
use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_winrt_notification::Toast;

use crate::commands::AppState;
use crate::rules::reminders::Words;

/// The name Windows shows above the text.
const NAME: &str = "Keymind";
const ICON: &[u8] = include_bytes!("../../icons/128x128.png");

#[derive(Debug, thiserror::Error)]
enum NotifyError {
    #[error("the name or the icon could not be registered: {0}")]
    Register(#[from] std::io::Error),
    #[error("Windows did not show the notification: {0}")]
    Show(#[from] tauri_winrt_notification::Error),
}

/// Shows a notification. A failure is quiet, because nobody can act on it. A run with its own data
/// folder shows nothing and writes no registry key.
pub fn show(app: &AppHandle, words: &Words, on_click: fn(&AppHandle)) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if super::is_isolated() {
        return;
    }
    let icon = state.paths.this_computer.with_file_name("notification.png");
    let clicked = app.clone();
    let _ = show_as(&app.config().identifier, &icon, words, move || {
        on_click(&clicked);
    });
}

/// Without a name in the registry Windows says that PowerShell sent the notification. An installed
/// app gets one from its Start menu entry, one that is started from its folder does not.
fn register(id: &str, icon: &Path) -> std::io::Result<()> {
    if fs::read(icon).ok().as_deref() != Some(ICON) {
        fs::write(icon, ICON)?;
    }
    let key = windows_registry::CURRENT_USER.create(registry_path(id))?;
    key.set_string("DisplayName", NAME)?;
    key.set_string("IconUri", icon.display().to_string())?;
    Ok(())
}

fn registry_path(id: &str) -> String {
    format!("Software\\Classes\\AppUserModelId\\{id}")
}

fn show_as(
    id: &str,
    icon: &Path,
    words: &Words,
    on_click: impl Fn() + Send + 'static,
) -> Result<(), NotifyError> {
    register(id, icon)?;
    Toast::new(id)
        .title(&words.title)
        .text1(&words.body)
        .on_activated(move |_| {
            on_click();
            Ok(())
        })
        .show()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// Run by hand, because it needs someone to click:
    /// `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored a_click_is_heard`
    #[test]
    #[ignore = "shows a real notification and waits for a click"]
    fn a_click_is_heard() {
        let id = "dev.andrii.keymind.test";
        let dir = tempfile::tempdir().unwrap();
        let words = Words {
            title: "Five minutes on ea?".to_owned(),
            body: "A test. Click it, here or in the notification centre.".to_owned(),
        };
        let (sender, receiver) = mpsc::channel();
        show_as(id, &dir.path().join("icon.png"), &words, move || {
            let _ = sender.send(());
        })
        .unwrap();
        let heard = receiver.recv_timeout(Duration::from_secs(60));
        windows_registry::CURRENT_USER
            .remove_tree(registry_path(id))
            .unwrap();
        assert!(heard.is_ok(), "no click within a minute");
    }
}
