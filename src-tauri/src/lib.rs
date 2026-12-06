mod api;
mod archive;
mod db;
mod images;
mod location;
mod matching;
mod model;
mod stores;
mod store;
mod text;
mod updates;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
#[cfg(desktop)]
use tauri::{WindowEvent, menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
use tauri_plugin_notification::NotificationExt;

use db::{DbConfig, DbHandle, DbInfo};
use model::{AdsInfo, Settings, Snapshot, StoreResult, UpdateInfo};
use store::AppStore;

async fn snapshot(store: &AppStore, db: &DbHandle) -> Snapshot {
    let info = db.info().await;
    store.snapshot(&db.settings(), &db.watchlist(), info)
}

async fn emit_snapshot(app: &AppHandle, store: &AppStore, db: &DbHandle) -> Snapshot {
    let snapshot = snapshot(store, db).await;
    let _ = app.emit("state-updated", snapshot.clone());
    snapshot
}

#[tauri::command]
async fn get_snapshot(
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
) -> Result<Snapshot, String> {
    Ok(snapshot(&state, &db).await)
}

#[tauri::command]
fn get_ads_info(state: tauri::State<'_, AppStore>, db: tauri::State<'_, DbHandle>) -> AdsInfo {
    state.ads_info(&db.settings().store_number)
}

#[tauri::command]
fn get_history(
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
) -> Vec<model::ProductHistory> {
    state.history(&db.settings().store_number)
}

#[tauri::command]
fn purge_ads(state: tauri::State<'_, AppStore>, db: tauri::State<'_, DbHandle>) -> AdsInfo {
    state.purge_ads(&db.settings())
}

#[tauri::command]
async fn refresh(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
) -> Result<Snapshot, String> {
    // A manual refresh is also a good moment to pick up edits from the other device.
    db.refresh_from_db().await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(perform_refresh(&app, &state, &db, true).await)
}

/// Re-read the database after the window regains focus, so a change made on the
/// other device shows up without a restart.
#[tauri::command]
async fn reload_state(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
) -> Result<Snapshot, String> {
    db.refresh_from_db().await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &state, &db).await)
}

#[tauri::command]
async fn add_watch(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
    name: String,
    kind: Option<String>,
) -> Result<Snapshot, String> {
    let name = name.trim().to_string();
    let tokens = matching::watch_tokens(&name);
    if tokens.is_empty() {
        return Err("Enter a product name with at least two letters.".into());
    }
    let kind = if kind.as_deref() == Some(matching::KIND_PRODUCT) {
        matching::KIND_PRODUCT
    } else {
        matching::KIND_KEYWORDS
    };
    if let Some(existing) = db
        .watchlist()
        .into_iter()
        .find(|w| w.name.eq_ignore_ascii_case(&name))
    {
        if kind == matching::KIND_PRODUCT && existing.kind != matching::KIND_PRODUCT {
            // An older keyword entry that is this exact product: tighten it.
            let titles = std::collections::HashSet::from([existing.tokens.join(" ")]);
            db.upgrade_product_watches(&titles).await?;
            state.save_mirror(&db.settings(), &db.watchlist());
            return Ok(emit_snapshot(&app, &state, &db).await);
        }
        return Err("That product is already on your watchlist.".into());
    }
    let id = format!("w-{}-{}", chrono::Utc::now().timestamp_millis(), db.watchlist().len());
    db.add_watch(model::WatchItem {
        id,
        name,
        kind: kind.to_string(),
        tokens,
        created_at: chrono::Utc::now().to_rfc3339(),
    })
    .await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &state, &db).await)
}

#[tauri::command]
async fn remove_watch(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
    id: String,
) -> Result<Snapshot, String> {
    db.remove_watch(&id).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &state, &db).await)
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
    settings: Settings,
) -> Result<Snapshot, String> {
    let next = validate_settings(settings)?;
    let previous_store = db.settings().store_number;
    db.save_settings(next.clone()).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    if previous_store != next.store_number {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = handle.state::<AppStore>();
            let db = handle.state::<DbHandle>();
            perform_refresh(&handle, &state, &db, true).await;
        });
    }
    Ok(emit_snapshot(&app, &state, &db).await)
}

fn validate_settings(settings: Settings) -> Result<Settings, String> {
    let store = settings.store_number.trim().to_string();
    if store.is_empty() || store.len() > 5 || !store.chars().all(|c| c.is_ascii_digit()) {
        return Err("Enter a valid Publix store number (2-5 digits).".into());
    }
    if settings.font_size < 10 || settings.font_size > 24 {
        return Err("Font size must be between 10 and 24.".into());
    }
    let mut next = settings;
    next.store_number = store;
    next.check_interval_hours = next.check_interval_hours.clamp(1, 24);
    next.zoom = next.zoom.clamp(0.7, 1.6);
    next.purge_keep_ads = next.purge_keep_ads.clamp(1, 104);
    next.purge_after_days = next.purge_after_days.clamp(7, 3650);
    next.update_interval_hours = next.update_interval_hours.clamp(1, 168);
    if !matches!(next.purge_mode.as_str(), "never" | "count" | "days") {
        next.purge_mode = "never".into();
    }
    if !matches!(next.ad_display.as_str(), "cards" | "table" | "list") {
        next.ad_display = "cards".into();
    }
    next.ad_columns = next.ad_columns.clamp(2, 3);
    Ok(next)
}

#[tauri::command]
async fn get_db_info(db: tauri::State<'_, DbHandle>) -> Result<DbInfo, String> {
    Ok(db.info().await)
}

#[tauri::command]
async fn test_database(url: String, token: String) -> Result<(), String> {
    DbHandle::test_remote(&url, &token).await
}

#[tauri::command]
async fn connect_database(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
    url: String,
    token: String,
) -> Result<Snapshot, String> {
    db.use_database(DbConfig { url, token }).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &state, &db).await)
}

#[tauri::command]
async fn disconnect_database(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
) -> Result<Snapshot, String> {
    db.use_database(DbConfig::default()).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &state, &db).await)
}

#[tauri::command]
async fn search_stores(query: String) -> Result<Vec<StoreResult>, String> {
    stores::search(&query).await
}

#[tauri::command]
async fn approx_location() -> Result<Vec<StoreResult>, String> {
    let (latitude, longitude) = location::approx().await?;
    stores::nearby(latitude, longitude).await
}

#[tauri::command]
async fn nearby_stores(latitude: f64, longitude: f64) -> Result<Vec<StoreResult>, String> {
    stores::nearby(latitude, longitude).await
}

#[tauri::command]
async fn check_update() -> Result<UpdateInfo, String> {
    updates::latest().await
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn test_notification(app: AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title("Publix BOGOs")
        .body("Notifications are working. We'll ping you when a watched product is BOGO.")
        .show()
        .map_err(|e| e.to_string())
}

#[cfg(desktop)]
fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn send_notifications(app: &AppHandle, settings: &Settings, notes: Vec<(String, String)>) {
    if !settings.notifications_enabled || notes.is_empty() {
        return;
    }
    let total = notes.len();
    for (title, body) in notes.into_iter().take(3) {
        let _ = app.notification().builder().title(title).body(body).show();
    }
    if total > 3 {
        let _ = app
            .notification()
            .builder()
            .title("More Publix BOGOs found")
            .body(format!(
                "{} more watched products are on BOGO this week.",
                total - 3
            ))
            .show();
    }
}

async fn perform_refresh(
    app: &AppHandle,
    store: &AppStore,
    db: &DbHandle,
    force: bool,
) -> Snapshot {
    if !store.begin_refresh() {
        return snapshot(store, db).await;
    }
    let settings = db.settings();
    let watchlist = db.watchlist();
    // Automatic checks reuse the saved ad until its week ends; manual refreshes always pull.
    if !force && store.ad_is_current(&settings.store_number) {
        store.end_refresh();
        return snapshot(store, db).await;
    }
    let result = api::fetch_weekly_ad(&settings.store_number).await;
    store.end_refresh();

    match result {
        Ok(items) => {
            let ad = store::build_ad(&items, &settings.store_number);
            let notes = store.apply_refresh(items, ad, &settings, &watchlist);
            send_notifications(app, &settings, notes);
            emit_snapshot(app, store, db).await
        }
        Err(message) => {
            store.mark_error(&message);
            emit_snapshot(app, store, db).await
        }
    }
}

#[cfg(desktop)]
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Publix BOGOs", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Now", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &refresh_item, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Publix BOGOs")
        .menu(&menu)
        .show_menu_on_left_click(false);

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "refresh" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = handle.state::<AppStore>();
                    let db = handle.state::<DbHandle>();
                    perform_refresh(&handle, &state, &db, true).await;
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg(desktop)]
fn setup_close_handler(app: &tauri::App) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let handle = app.handle().clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let db = handle.state::<DbHandle>();
            if db.settings().close_to_tray {
                api.prevent_close();
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
        }
    });
}

fn start_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        {
            let state = app.state::<AppStore>();
            let db = app.state::<DbHandle>();
            if db.settings().auto_check {
                perform_refresh(&app, &state, &db, false).await;
            }
        }

        loop {
            tokio::time::sleep(Duration::from_secs(300)).await;
            let state = app.state::<AppStore>();
            let db = app.state::<DbHandle>();
            let settings = db.settings();
            if !settings.auto_check {
                continue;
            }
            let due = state
                .hours_since_check()
                .map(|hours| hours >= settings.check_interval_hours as f64)
                .unwrap_or(true);
            if due {
                perform_refresh(&app, &state, &db, false).await;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Registered first: a second launch must hand off to the running instance
    // before any other plugin starts.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        show_main(app);
    }));

    let builder = builder
        .register_asynchronous_uri_scheme_protocol("publiximg", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let cache = app.state::<images::ImageCache>();
                let response = images::serve(&cache, &request).await;
                responder.respond(response);
            });
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_geolocation::init());

    builder
        .setup(|app| {
            let store = AppStore::load(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            let db = DbHandle::open(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            let titles = store.titles(&db.settings().store_number);
            tauri::async_runtime::block_on(db.upgrade_product_watches(&titles))
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            store.save_mirror(&db.settings(), &db.watchlist());
            app.manage(store);
            app.manage(db);
            let cache = images::ImageCache::new(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            app.manage(cache);
            #[cfg(desktop)]
            {
                setup_close_handler(app);
                setup_tray(app)?;
            }
            start_scheduler(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_ads_info,
            get_history,
            purge_ads,
            refresh,
            reload_state,
            add_watch,
            remove_watch,
            save_settings,
            get_db_info,
            test_database,
            connect_database,
            disconnect_database,
            search_stores,
            nearby_stores,
            approx_location,
            check_update,
            quit_app,
            test_notification
        ])
        .run(tauri::generate_context!())
        .expect("error while running Publix BOGOs");
}
