//! Keymind core. Pure logic lives in the domain modules; `commands` is the only
//! layer that knows about the UI bridge, which keeps the logic unit-testable.

pub mod brain;
pub mod commands;
pub mod error;
pub mod generator;
pub mod imports;
pub mod integrations;
pub mod journal;
pub mod projector;
pub mod rules;
pub mod settings;
pub mod stats;
pub mod storage;
pub mod sync;

use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tauri::path::BaseDirectory;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use error::AppError;

/// Grants the rewards that are due and tells the window. Runs on the projector thread after a pass.
/// Returns true when it wrote to the journal. A failed write is tried again after the next pass.
fn grant_rewards(
    connection: &Connection,
    journal: &journal::JournalService,
    settings: &Mutex<settings::Settings>,
    ledger: &Mutex<rules::rewards::Ledger>,
    handle: &AppHandle,
) -> bool {
    if !settings.lock().is_ok_and(|settings| settings.gamification) {
        return false;
    }
    let (Ok(standing), Ok(mut ledger), Ok(now)) = (
        projector::queries::standing(connection),
        ledger.lock(),
        OffsetDateTime::now_utc().format(&Rfc3339),
    ) else {
        return false;
    };
    let due = ledger.due(standing, &now);
    if due.is_empty() {
        return false;
    }
    let events = due
        .iter()
        .map(|reward| journal::Event::new(journal::EventBody::RewardGranted(reward.clone())))
        .collect();
    if journal.append(events).is_err() {
        return false;
    }
    ledger.record(&due);
    for reward in &due {
        // No window listening is fine: the summary and Home read the level themselves.
        let _ = handle.emit("reward", reward);
    }
    true
}

/// Opens the data folder and starts the background threads before the first window needs them.
fn prepare_state(app: &tauri::App) -> Result<commands::AppState, AppError> {
    // Automated runs use a throwaway folder, so they never touch the journals of a real user.
    let root = match std::env::var_os("KEYMIND_DATA_DIR") {
        Some(dir) => std::path::PathBuf::from(dir),
        None => app.path().app_local_data_dir()?,
    };
    let paths = storage::AppPaths::prepare(&root).map_err(AppError::Storage)?;
    let journal = journal::JournalService::start(&paths.journal).map_err(AppError::Storage)?;
    let settings = Arc::new(Mutex::new(settings::load(
        &paths.settings_cache,
        &paths.journal,
    )?));
    let handle = app.handle().clone();
    let reward_handle = app.handle().clone();
    let reward_journal = journal.clone();
    let reward_settings = settings.clone();
    let ledger = Mutex::new(rules::rewards::Ledger::default());
    let projector = projector::ProjectorService::start_with(
        &paths.database,
        &paths.journal_root,
        move |status| {
            // No window listening yet is fine: the UI also asks for the status when it opens.
            let _ = handle.emit("stats-status", status);
        },
        move |connection| {
            grant_rewards(
                connection,
                &reward_journal,
                &reward_settings,
                &ledger,
                &reward_handle,
            )
        },
    )
    .map_err(AppError::Storage)?;
    let content_dir = app
        .path()
        .resolve("content", BaseDirectory::Resource)
        .map_err(AppError::Tauri)?;
    Ok(commands::AppState {
        paths,
        journal,
        projector,
        content: Arc::new(generator::ContentStore::new(content_dir)),
        settings,
    })
}

/// Builds and runs the desktop application until its last window closes.
pub fn run() -> Result<(), AppError> {
    tauri::Builder::default()
        .setup(|app| {
            let state = prepare_state(app)?;
            app.manage(state);
            Ok(())
        })
        // The window starts hidden, so a dark theme never opens with a white flash. Showing it from
        // here and not from the UI means that a page which fails to run still gets a window.
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                let _ = webview.window().show();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::append_events,
            commands::session_summary,
            commands::stats_status,
            commands::stats_overview,
            commands::stats_session,
            commands::last_setups,
            commands::rebuild_stats,
            commands::generate_words,
            commands::pick_passage,
            commands::next_adaptive,
            commands::brain_next,
            commands::clean_text,
            commands::import_file,
            commands::list_imports,
            commands::load_import,
            commands::save_import_offset,
            commands::delete_import,
            commands::get_settings,
            commands::set_setting,
            commands::first_run,
            commands::starting_test,
            commands::session_keys,
            commands::progress_level,
            commands::session_xp,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
