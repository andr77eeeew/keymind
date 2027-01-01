//! Keymind core. Pure logic lives in the domain modules; `commands` is the only
//! layer that knows about the UI bridge, which keeps the logic unit-testable.

pub mod archive;
pub mod brain;
pub mod commands;
pub mod error;
pub mod generator;
pub mod ghost;
pub mod imports;
pub mod integrations;
pub mod journal;
pub mod projector;
pub mod rules;
pub mod settings;
pub mod shell;
pub mod stats;
pub mod storage;
pub mod sync;

use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tauri::path::BaseDirectory;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use error::AppError;

/// The app waits this long for a last sync when it ends.
const SYNC_AT_EXIT: std::time::Duration = std::time::Duration::from_secs(5);

/// What the window hears of a reward: the event as written, and for a quest its title.
#[derive(Clone, serde::Serialize)]
struct RewardNotice<'a> {
    #[serde(flatten)]
    reward: &'a journal::event::RewardGranted,
    title: Option<&'a str>,
}

/// Grants the rewards that are due and tells the window. Runs on the projector thread after a pass.
/// Returns true when it wrote to the journal. A failed write is tried again after the next pass.
fn grant_rewards(
    connection: &Connection,
    journal: &journal::JournalService,
    settings: &Mutex<settings::Settings>,
    rules: &rules::store::RuleStore,
    ledger: &Mutex<rules::rewards::Ledger>,
    handle: &AppHandle,
) -> bool {
    let Ok(settings) = settings.lock().map(|settings| *settings) else {
        return false;
    };
    if !settings.gamification {
        return false;
    }
    let (Ok(mut ledger), Ok(now)) = (ledger.lock(), OffsetDateTime::now_utc().format(&Rfc3339))
    else {
        return false;
    };
    // Quests come first: their XP can lift the level, which the next round then grants.
    let mut due: Vec<(journal::event::RewardGranted, Option<String>)> = Vec::new();
    if let Ok(quests) = rules.quests() {
        let today = rules::calendar::today();
        if let Ok(found) = projector::progress::due_quests(connection, &quests, today, &now) {
            due.extend(
                found
                    .into_iter()
                    .map(|(reward, title)| (reward, Some(title))),
            );
        }
    }
    // The second task of an event pays XP like a quest.
    if settings.events
        && let Ok(events) = rules.events()
    {
        let today = rules::calendar::today();
        if let Ok(found) = projector::progress::due_event_rewards(connection, &events, today, &now)
        {
            due.extend(
                found
                    .into_iter()
                    .map(|(reward, title)| (reward, Some(title))),
            );
        }
    }
    // Achievements give no XP, so they can come in the same round as the quests.
    if let Ok(achievements) = rules.achievements() {
        let today = rules::calendar::today();
        if let Ok(found) = projector::progress::due_achievements(
            connection,
            &achievements,
            today,
            settings.streaks,
            settings.streak_freeze,
            &now,
        ) {
            due.extend(
                found
                    .into_iter()
                    .map(|(reward, title)| (reward, Some(title))),
            );
        }
    }
    if let Ok(standing) = projector::queries::standing(connection) {
        due.extend(
            ledger
                .due(standing, &now)
                .into_iter()
                .map(|reward| (reward, None)),
        );
    }
    let due = ledger.unwritten(due, |(reward, _)| reward.id.as_str());
    if due.is_empty() {
        return false;
    }
    let events = due
        .iter()
        .map(|(reward, _)| journal::Event::new(journal::EventBody::RewardGranted(reward.clone())))
        .collect();
    if journal.append(events).is_err() {
        return false;
    }
    let written: Vec<_> = due.iter().map(|(reward, _)| reward.clone()).collect();
    ledger.record(&written);
    for (reward, title) in &due {
        // No window listening is fine: the summary and Home read the progress themselves.
        let _ = handle.emit(
            "reward",
            RewardNotice {
                reward,
                title: title.as_deref(),
            },
        );
    }
    true
}

/// Takes the settings that another computer changed later (ADR-0026). Runs on the projector thread
/// after a pass. What was changed here is in the settings already.
fn follow_settings(
    connection: &Connection,
    paths: &storage::AppPaths,
    settings: &Mutex<settings::Settings>,
    recent: &settings::Recent,
    handle: &AppHandle,
) {
    let Ok(changes) = projector::queries::latest_settings(connection) else {
        return;
    };
    let (before, after) = {
        let Ok(mut current) = settings.lock() else {
            return;
        };
        let before = *current;
        *current = settings::follow(&before, changes, &paths.device.id(), recent);
        (before, *current)
    };
    if before == after {
        return;
    }
    // The cache only saves time at the next start, so a failure here changes nothing.
    let _ = settings::save_cache(&paths.settings_cache, &after);
    let _ = handle.emit("settings-changed", after);
    for key in settings::changed_keys(&before, &after) {
        shell::setting_changed(handle, &key);
    }
}

/// What the window hears when today starts to count for the streak.
#[derive(Clone, Copy, serde::Serialize)]
struct DayCounted {
    /// The streak with today in it.
    days: u32,
}

/// Tells the window that today has its five minutes. Nothing is written: the streak is derived from
/// the sessions, and this is only a message (ADR-0013). Runs on the projector thread after a pass.
fn tell_day_counted(
    connection: &Connection,
    settings: &Mutex<settings::Settings>,
    watch: &Mutex<rules::streak::DayWatch>,
    handle: &AppHandle,
) {
    let (Ok(settings), Ok(mut watch)) = (settings.lock().map(|found| *found), watch.lock()) else {
        return;
    };
    let today = rules::calendar::today();
    let Ok(practice) = projector::progress::daily_practice(connection) else {
        return;
    };
    let streak = rules::streak::streak(&practice, today, settings.streak_freeze);
    // The watch looks even while the policies are off, so turning them on brings no old news.
    if watch.starts_to_count(today, streak.today) && settings.gamification && settings.streaks {
        let _ = handle.emit("day-counted", DayCounted { days: streak.days });
    }
}

/// Opens the data folder and starts the background threads before the first window needs them.
fn prepare_state(app: &tauri::App) -> Result<commands::AppState, AppError> {
    // Automated runs use a throwaway folder, so they never touch the journals of a real user.
    let root = match std::env::var_os("KEYMIND_DATA_DIR") {
        Some(dir) => std::path::PathBuf::from(dir),
        None => app.path().app_local_data_dir()?,
    };
    let paths = storage::AppPaths::prepare(&root).map_err(AppError::Storage)?;
    let journal = journal::JournalService::start(paths.journal()).map_err(AppError::Storage)?;
    let settings = Arc::new(Mutex::new(settings::load(
        &paths.settings_cache,
        &paths.journal(),
    )?));
    let content_dir = app
        .path()
        .resolve("content", BaseDirectory::Resource)
        .map_err(AppError::Tauri)?;
    let rules = Arc::new(rules::store::RuleStore::new(&content_dir));
    let reward_rules = rules.clone();
    let handle = app.handle().clone();
    let reward_handle = app.handle().clone();
    let reward_journal = journal.clone();
    let reward_settings = settings.clone();
    let recent = Arc::new(settings::Recent::default());
    let follow_paths = paths.clone();
    let follow_recent = recent.clone();
    let ledger = Mutex::new(rules::rewards::Ledger::default());
    let watch = Mutex::new(rules::streak::DayWatch::default());
    let projector = projector::ProjectorService::start_with(
        &paths.database,
        &paths.journal_root,
        move |status| {
            // No window listening yet is fine: the UI also asks for the status when it opens.
            let _ = handle.emit("stats-status", status);
        },
        move |connection| {
            follow_settings(
                connection,
                &follow_paths,
                &reward_settings,
                &follow_recent,
                &reward_handle,
            );
            tell_day_counted(connection, &reward_settings, &watch, &reward_handle);
            if let Ok(settings) = reward_settings.lock().map(|settings| *settings) {
                shell::tray::after_pass(&reward_handle, connection, &settings);
            }
            grant_rewards(
                connection,
                &reward_journal,
                &reward_settings,
                &reward_rules,
                &ledger,
                &reward_handle,
            )
        },
    )
    .map_err(AppError::Storage)?;
    let sync_handle = app.handle().clone();
    let sync = sync::SyncService::start(
        &root,
        &paths,
        journal.clone(),
        projector.clone(),
        move |state| {
            let _ = sync_handle.emit("sync-state", state);
        },
    )
    .map_err(AppError::Storage)?;
    let content = Arc::new(generator::ContentStore::new(content_dir));
    let (trainer_content, trainer_handle) = (content.clone(), app.handle().clone());
    let trainer = brain::trainer::Trainer::start(
        projector.clone(),
        move || {
            let words = trainer_content.words().ok()?;
            Some(brain::gram::Language::new(
                &words[..words.len().min(generator::adaptive::POOL)],
            ))
        },
        move || {
            let _ = trainer_handle.emit("brain-learned", ());
        },
    )
    .map_err(AppError::Storage)?;
    Ok(commands::AppState {
        paths,
        journal,
        projector,
        sync,
        trainer,
        recent,
        content,
        rules,
        settings,
    })
}

/// Puts the icon in the tray and opens the window, unless Windows started the app for the tray.
fn open_shell(app: &tauri::App) -> Result<(), AppError> {
    let handle = app.handle();
    let kept = app
        .state::<commands::AppState>()
        .settings
        .lock()
        .is_ok_and(|settings| settings.tray);
    // Without a tray the app works as a plain window, so a failure here stops nothing.
    let tray = shell::tray::build(handle, kept).is_ok();
    let to_tray = std::env::args().any(|arg| arg == shell::TRAY_ARG);
    if !(to_tray && kept && tray) {
        shell::build_window(handle)?;
    }
    let _ = shell::start_clock(handle);
    // Reads the journal folder and the registry, which the first window does not wait for.
    let autostart = handle.clone();
    std::thread::spawn(move || shell::autostart::apply(&autostart));
    Ok(())
}

/// Runs the app until the user quits: from the tray, or by closing the window without a tray.
pub fn run() -> Result<(), AppError> {
    let mut builder = tauri::Builder::default();
    // Two copies would put two icons in the tray and write one journal from two processes. The
    // plugin asks to be the first one. A test with its own data folder may run beside the app.
    if !shell::is_isolated() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == shell::TRAY_ARG) {
                shell::open_window(app);
            }
        }));
    }
    if shell::autostart::is_available() {
        builder = builder.plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(shell::TRAY_ARG)
                .build(),
        );
    }
    let app = builder
        // Used from the core only. The page has no permission for it (ADR-0016).
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(shell::Shell::default());
            let state = prepare_state(app)?;
            app.manage(state);
            open_shell(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. })
                && let Some(window) = window.get_webview_window(window.label())
            {
                shell::remember_shape(&window);
            }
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
            commands::pick_snippet,
            commands::list_code_folders,
            commands::add_code_folder,
            commands::remove_code_folder,
            commands::code_folder_languages,
            commands::pick_own_snippet,
            commands::next_adaptive,
            commands::next_symbols_session,
            commands::brain_next,
            commands::brain_report,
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
            commands::progress_overview,
            commands::achievements,
            commands::weekly_events,
            commands::session_xp,
            commands::session_tip,
            commands::challenges,
            commands::session_play,
            commands::ghost_race,
            commands::take_launch_action,
            commands::autostart_state,
            commands::reminder_state,
            commands::sync_state,
            commands::choose_sync_folder,
            commands::connect_sync_repository,
            commands::set_sync,
            commands::sync_now,
            commands::export_archive,
            commands::import_archive,
        ])
        .build(tauri::generate_context!())?;
    app.run(|handle, event| {
        // The last session is sent before the app is gone. The window has closed already.
        if matches!(event, RunEvent::Exit)
            && let Some(state) = handle.try_state::<commands::AppState>()
        {
            state.sync.finish(SYNC_AT_EXIT);
        }
        // `code` is empty when the last window closed, and set when Quit ends the app.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
            && shell::stays_in_tray(handle)
        {
            api.prevent_exit();
            // Writes a file and asks Windows, which the event loop does not wait for.
            let app = handle.clone();
            std::thread::spawn(move || shell::reminders::tell_still_running(&app));
        }
    });
    Ok(())
}
