// The headless build compiles the shared core without the Tauri command layer, so some of it is
// only reachable from the desktop app.
#![cfg_attr(not(feature = "desktop"), allow(dead_code, unused_imports))]

#[cfg(feature = "desktop")]
mod commands;
mod providers;
mod engine;
mod engine_host;
mod events;
mod extractor;
pub mod headless;
mod media_parser;
mod media_servers;
mod rclone;
mod tmdb;
mod organizer;
pub mod persistence;
mod scrapers;
pub mod secrets;
pub mod server;
mod service;
mod state;
mod streaming;
mod watchlist;

#[cfg(feature = "desktop")]
use state::AppState;
#[cfg(feature = "desktop")]
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
#[cfg(feature = "desktop")]
use tauri_plugin_deep_link::DeepLinkExt;

/// Holds a magnet URI received during cold start, before the frontend is ready.
#[cfg(feature = "desktop")]
pub struct PendingMagnetUri(pub std::sync::Mutex<Option<String>>);

/// The desktop app.
#[cfg(feature = "desktop")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = fix_path_env::fix();
    env_logger::init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("DebridDownloader")
                .build(),
        )
        .plugin(tauri_plugin_deep_link::init());
    // Flathub delivers updates to a Flatpak install, so the self-updater stays out of it.
    let builder = if commands::platform::running_in_flatpak() {
        builder
    } else {
        builder.plugin(tauri_plugin_updater::Builder::new().build())
    };
    builder
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // Always bring the window to front
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            for arg in argv.iter() {
                if commands::magnet::validate_magnet_uri(arg) {
                    let _ = app.emit("magnet-link-received", arg.clone());
                    return;
                }
            }
        }))
        .manage(PendingMagnetUri(std::sync::Mutex::new(None)))
        .setup(|app| {
            // settings.json (AppSettings blob, watchlist, tracker configs) through the persistence
            // seam; the desktop build keeps using tauri-plugin-store.
            app.manage(persistence::Persistence(std::sync::Arc::new(persistence::TauriStore::new(
                app.handle().clone(),
                commands::settings::SETTINGS_STORE,
            ))));

            // Deep-link handler for magnet URIs
            let app_handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                // Show and focus the window when a deep link arrives
                if let Some(window) = app_handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }

                for url in event.urls() {
                    let url_str = url.to_string();
                    if commands::magnet::validate_magnet_uri(&url_str) {
                        // Store as pending in case the frontend hasn't loaded yet (cold start)
                        if let Some(state) = app_handle.try_state::<PendingMagnetUri>() {
                            *state.0.lock().unwrap() = Some(url_str.clone());
                        }
                        let _ = app_handle.emit("magnet-link-received", url_str);
                    } else {
                        log::debug!("Dropped invalid magnet URI: {}", url_str);
                    }
                }
            });

            // Check for pending magnet URI from cold start CLI args (Windows/Linux)
            for arg in std::env::args().skip(1) {
                if commands::magnet::validate_magnet_uri(&arg) {
                    if let Some(state) = app.try_state::<PendingMagnetUri>() {
                        *state.0.lock().unwrap() = Some(arg);
                    }
                    break;
                }
            }

            // Build tray menu
            let show_i = MenuItemBuilder::with_id("show", "Show Window").build(app)?;
            let quit_i = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&show_i, &quit_i])
                .build()?;

            // Build tray icon
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("DebridDownloader")
                .menu(&menu)
                .menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            // No keyring access here: setup runs on the main thread after the window exists, so a
            // macOS keychain prompt would freeze the webview white (#38). The legacy-key migration
            // runs on first keyring use in secrets::KeyringStore instead.

            // Start streaming proxy server
            let state: tauri::State<'_, AppState> = app.state();
            let sessions = state.stream_sessions.clone();
            let port_holder = state.streaming_port.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = streaming::start_streaming_server(sessions, port_holder).await {
                    log::error!("Streaming server failed: {}", e);
                }
            });

            // Load persisted AppSettings from store (falls through to defaults on first run)
            {
                let state: tauri::State<'_, AppState> = app.state();
                let store: tauri::State<'_, persistence::Persistence> = app.state();
                if let Some(val) = store.get(commands::settings::SETTINGS_KEY)? {
                    match serde_json::from_value::<state::AppSettings>(val) {
                        Ok(loaded) => {
                            *state.settings.blocking_write() = loaded.clone();
                            *state.provider_id.blocking_write() = loaded.provider.clone();
                            match commands::auth::create_provider(&loaded.provider) {
                                Ok(p) => *state.provider.blocking_write() = p,
                                Err(e) => log::warn!("Persisted provider '{}' invalid, keeping default: {}", loaded.provider, e),
                            }
                        }
                        Err(e) => log::warn!("Failed to deserialize persisted AppSettings, using defaults: {}", e),
                    }
                }
            }

            // Load watch list data from store and spawn watch loop
            {
                let state: tauri::State<'_, AppState> = app.state();
                let store: tauri::State<'_, persistence::Persistence> = app.state();

                if let Some(val) = store.get(persistence::WATCH_RULES_KEY)? {
                    if let Ok(rules) = serde_json::from_value::<Vec<watchlist::WatchRule>>(val) {
                        *state.watch_rules.blocking_write() = rules;
                    }
                }

                if let Some(val) = store.get(persistence::WATCH_MATCHES_KEY)? {
                    if let Ok(matches) = serde_json::from_value::<Vec<watchlist::WatchMatch>>(val) {
                        *state.watch_matches.blocking_write() = matches;
                    }
                }

                if let Some(val) = store.get(persistence::WATCH_SEEN_KEY)? {
                    if let Ok(seen) = serde_json::from_value::<std::collections::HashMap<String, std::collections::HashSet<String>>>(val) {
                        *state.watch_seen.blocking_write() = seen;
                    }
                }

                let app_handle = app.handle().clone();
                let persistence = store.inner().clone();
                let events = std::sync::Arc::new(engine_host::TauriEvents::new(app_handle.clone()));
                let cancel = state.watch_cancel.clone();
                tauri::async_runtime::spawn(async move {
                    watchlist::start_watch_loop(app_handle, persistence, events, cancel).await;
                });
            }

            // Start the download engine (after settings are loaded)
            {
                let state: tauri::State<'_, AppState> = app.state();
                let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
                let config = state.settings.blocking_read().engine_config(state.rar_tool);
                let handle = app.handle().clone();
                let events: std::sync::Arc<dyn events::AppEvents> =
                    std::sync::Arc::new(engine_host::TauriEvents::new(handle.clone()));
                let engine = tauri::async_runtime::block_on(async move {
                    engine::Engine::start(engine::EngineDeps::new(
                        data_dir,
                        config,
                        std::sync::Arc::new(engine_host::HostSink::new(handle.clone(), events.clone())),
                        std::sync::Arc::new(engine_host::ProviderRefresher::new(handle)),
                        std::sync::Arc::new(engine_host::RcloneRunner::new(events)),
                    ))
                });
                let _ = state.engine.set(engine);
            }

            Ok(())
        })
        .manage(AppState::new())
        // Desktop build keeps secrets in the OS keyring (constructing it touches no keychain).
        .manage(secrets::Secrets(std::sync::Arc::new(secrets::KeyringStore::new())))
        // Closing the main window hides it to the tray; downloads keep running. Quit from the tray (or ⌘Q) exits.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Auth
            commands::auth::set_api_token,
            commands::auth::load_saved_token,
            commands::auth::logout,
            commands::auth::is_authenticated,
            commands::auth::get_user,
            commands::auth::oauth_start,
            commands::auth::oauth_poll_credentials,
            commands::auth::oauth_get_token,
            // Provider management
            commands::auth::get_available_providers,
            commands::auth::get_auth_method,
            commands::auth::switch_provider,
            commands::auth::get_active_provider,
            // Torrents
            commands::torrents::list_torrents,
            commands::torrents::get_torrent_info,
            commands::torrents::add_magnet,
            commands::torrents::add_torrent_file,
            commands::torrents::select_torrent_files,
            commands::torrents::delete_torrent,
            // Downloads
            commands::archive::inspect_torrent_archive,
            commands::archive::start_archive_contents_download,
            commands::downloads::unrestrict_torrent_links,
            commands::downloads::start_downloads,
            commands::downloads::cancel_download,
            commands::downloads::remove_download,
            commands::downloads::cancel_all_downloads,
            commands::downloads::get_download_tasks,
            commands::downloads::clear_completed_downloads,
            commands::downloads::get_download_history,
            commands::downloads::pause_download,
            commands::downloads::resume_download,
            commands::downloads::retry_download,
            commands::downloads::pause_all_downloads,
            commands::downloads::pause_batch,
            commands::downloads::resume_batch,
            commands::downloads::retry_batch,
            commands::downloads::cancel_batch,
            commands::downloads::resume_all_downloads,
            commands::downloads::retry_failed_downloads,
            // Settings
            commands::settings::get_settings,
            commands::settings::update_settings,
            // Search
            commands::search::search_torrents,
            commands::search::get_tracker_configs,
            commands::search::save_tracker_configs,
            commands::search::test_tracker,
            commands::search::check_cache_availability,
            // Streaming
            commands::streaming::get_stream_url,
            commands::streaming::cleanup_stream_session,
            // Magnet link handler
            commands::magnet::set_magnet_handler,
            commands::magnet::get_pending_magnet_uri,
            // rclone
            commands::rclone::check_rclone,
            commands::rclone::list_rclone_remotes,
            commands::rclone::validate_rclone_remote,
            // Media servers
            commands::media_servers::test_media_server,
            // Watch list
            commands::watchlist::get_watch_rules,
            commands::watchlist::add_watch_rule,
            commands::watchlist::update_watch_rule,
            commands::watchlist::delete_watch_rule,
            commands::watchlist::get_watch_matches,
            commands::watchlist::clear_watch_matches,
            commands::watchlist::run_watch_rule_now,
            // Extract
            commands::extractor::detect_rar_tool,
            // Backup
            commands::backup::export_settings,
            commands::backup::import_settings,
            // Platform
            commands::platform::is_flatpak,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // Tray "Quit" and OS shutdown both end here: checkpoint downloads so they resume next launch.
            tauri::RunEvent::Exit => {
                if let Some(engine) = app.state::<AppState>().engine.get().cloned() {
                    tauri::async_runtime::block_on(engine.shutdown());
                }
            }
            // macOS: clicking the Dock icon brings a hidden window back.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { has_visible_windows: false, .. } => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            _ => {}
        });
}
