mod account;
mod api;
mod archive;
#[cfg(target_os = "android")]
mod bridge;
mod db;
mod images;
mod location;
mod matching;
mod model;
mod retailers;
mod scavio;
mod stores;
mod store;
mod text;
mod updates;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
#[cfg(desktop)]
use tauri::{WindowEvent, menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
use tauri_plugin_notification::NotificationExt;

use account::{AccountHandle, AccountStatus};
use db::{DbHandle, DbInfo};
use model::{AdsInfo, Settings, Snapshot, StoreResult, UpdateInfo};
use store::AppStore;

/// The free tier's watchlist ceiling, mirrored from the web client.
const FREE_WATCH_LIMIT: usize = 10;

/// Pull the account's synced watchlist and make the local copy match it.
///
/// Local rows are the working copy: the app keeps working offline and on free
/// accounts, and sync only runs while signed in with Pro.
async fn sync_down(account: &AccountHandle, db: &DbHandle) -> Result<(usize, usize), String> {
    let remote = account.watchlist().await?;
    let local = db.watchlist();
    let key = |kind: &str, name: &str| format!("{kind}:{}", name.to_lowercase());

    let remote_keys: Vec<String> = remote.iter().map(|w| key(&w.kind, &w.name)).collect();
    let mut removed = 0;
    for item in local.iter() {
        if !remote_keys.iter().any(|k| *k == key(&item.kind, &item.name)) {
            db.remove_watch(&item.id).await?;
            removed += 1;
        }
    }

    let mut added = 0;
    for watch in remote.iter() {
        let already = db
            .watchlist()
            .iter()
            .any(|w| key(&w.kind, &w.name) == key(&watch.kind, &watch.name));
        if already {
            continue;
        }
        db.add_watch(model::WatchItem {
            id: watch.id.clone(),
            name: watch.name.clone(),
            kind: watch.kind.clone(),
            tokens: watch.tokens.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
        })
        .await?;
        added += 1;
    }
    Ok((added, removed))
}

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
fn get_ads_info(state: tauri::State<'_, AppStore>) -> AdsInfo {
    state.ads_info()
}

#[tauri::command]
fn get_history(state: tauri::State<'_, AppStore>) -> Vec<model::ProductHistory> {
    state.history()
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
    // Coming back to the window is the cheap moment to reconcile with the
    // account, so a change made on the phone appears without a restart.
    let account = app.state::<AccountHandle>();
    if account.is_pro() {
        let _ = sync_down(&account, &db).await;
        let _ = account.refresh().await;
    }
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
    let pro = app.state::<AccountHandle>().is_pro();
    if !pro && db.watchlist().len() >= FREE_WATCH_LIMIT {
        return Err(format!(
            "The free watchlist holds {FREE_WATCH_LIMIT} items. Pro lifts the limit and adds alerts."
        ));
    }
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
        name: name.clone(),
        kind: kind.to_string(),
        tokens,
        created_at: chrono::Utc::now().to_rfc3339(),
    })
    .await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    let snapshot = emit_snapshot(&app, &state, &db).await;
    // Mirror to the account when signed in with Pro. The device list stays the
    // source of truth for the UI; a failed push only costs the other device a
    // refresh cycle, so it is not surfaced as an error here.
    if pro {
        let account = app.state::<AccountHandle>();
        // Local rows carry no Publix id, so they sync as keyword watches: the
        // server recomputes tokens from the name.
        let _ = account.add_watch(&name, matching::KIND_KEYWORDS, None).await;
    }
    Ok(snapshot)
}

#[tauri::command]
async fn remove_watch(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    db: tauri::State<'_, DbHandle>,
    id: String,
) -> Result<Snapshot, String> {
    let removed = db.watchlist().into_iter().find(|w| w.id == id);
    db.remove_watch(&id).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    if let Some(watch) = removed {
        let account = app.state::<AccountHandle>();
        if account.is_pro() {
            if let Ok(remote) = account.watchlist().await {
                if let Some(hit) = remote
                    .into_iter()
                    .find(|w| w.name.eq_ignore_ascii_case(&watch.name))
                {
                    let _ = account.remove_watch(&hit.id).await;
                }
            }
        }
    }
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
    let previous = db.settings();
    let shop_changed = previous.store_number != next.store_number
        || previous.retailers != next.retailers
        || previous.postal_code != next.postal_code
        || previous.scavio_api_key != next.scavio_api_key;
    db.save_settings(next.clone()).await?;
    state.save_mirror(&db.settings(), &db.watchlist());
    if shop_changed {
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
    next.scavio_api_key = next.scavio_api_key.trim().to_string();
    next.postal_code = next.postal_code.trim().to_string();
    if next.postal_code.len() > 10
        || !next
            .postal_code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-')
    {
        return Err("Enter a valid ZIP code.".into());
    }
    let mut seen = std::collections::HashSet::new();
    next.retailers = next
        .retailers
        .into_iter()
        .filter(|config| {
            retailers::spec(&config.id)
                .map(|spec| spec.kind != retailers::Kind::Publix)
                .unwrap_or(false)
        })
        .filter(|config| seen.insert(config.id.clone()))
        .map(|mut config| {
            config.store_id = config.store_id.trim().to_string();
            config.store_label = config.store_label.trim().to_string();
            config
        })
        .collect();
    Ok(next)
}

#[tauri::command]
async fn get_db_info(db: tauri::State<'_, DbHandle>) -> Result<DbInfo, String> {
    Ok(db.info().await)
}

// --- Account -------------------------------------------------------------

#[tauri::command]
async fn account_status(account: tauri::State<'_, AccountHandle>) -> Result<AccountStatus, String> {
    Ok(account.status())
}

/// Sign in with the account. If the account has no synced watchlist yet, the
/// device list is offered to it once, so upgrading does not start from empty.
#[tauri::command]
async fn account_login(
    app: AppHandle,
    account: tauri::State<'_, AccountHandle>,
    db: tauri::State<'_, DbHandle>,
    store: tauri::State<'_, AppStore>,
    username: String,
    password: String,
) -> Result<AccountStatus, String> {
    let status = account.login(username, password).await?;
    if status.is_pro() {
        let local = db.watchlist();
        if !local.is_empty() {
            let remote_empty = account.watchlist().await.map(|w| w.is_empty()).unwrap_or(false);
            if remote_empty && !local.is_empty() {
                let entries: Vec<serde_json::Value> = local
                    .iter()
                    .map(|w| {
                        serde_json::json!({
                            "name": w.name,
                            "kind": "keywords",
                            "externalItemId": serde_json::Value::Null,
                        })
                    })
                    .collect();
                let _ = account.import(entries).await;
            }
        }
        let _ = sync_down(&account, &db).await;
    }
    store.save_mirror(&db.settings(), &db.watchlist());
    let _ = app.emit("account-updated", account.status());
    Ok(account.refresh().await)
}

#[tauri::command]
async fn account_logout(
    app: AppHandle,
    account: tauri::State<'_, AccountHandle>,
) -> Result<AccountStatus, String> {
    let status = account.logout().await;
    let _ = app.emit("account-updated", status.clone());
    Ok(status)
}

/// Re-read the plan (after checkout in a browser) and pull the synced watchlist.
#[tauri::command]
async fn account_refresh(
    app: AppHandle,
    account: tauri::State<'_, AccountHandle>,
) -> Result<AccountStatus, String> {
    let status = account.refresh().await;
    let _ = app.emit("account-updated", status.clone());
    Ok(status)
}

#[tauri::command]
async fn account_sync(
    app: AppHandle,
    account: tauri::State<'_, AccountHandle>,
    db: tauri::State<'_, DbHandle>,
    store: tauri::State<'_, AppStore>,
) -> Result<Snapshot, String> {
    if !account.is_pro() {
        return Ok(emit_snapshot(&app, &store, &db).await);
    }
    sync_down(&account, &db).await?;
    store.save_mirror(&db.settings(), &db.watchlist());
    Ok(emit_snapshot(&app, &store, &db).await)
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
    // Alerts are the paid feature: free accounts browse and keep a local list,
    // but nothing is pushed to the OS. Server-sent alerts cover Pro accounts
    // even while this app is closed.
    if !app.state::<AccountHandle>().is_pro() {
        return;
    }
    // A big week would fire a dozen toasts, so three or more matches arrive as
    // one summary; one or two still name their product.
    if notes.len() >= 3 {
        let head = notes
            .iter()
            .take(3)
            .map(|(title, _)| title.clone())
            .collect::<Vec<_>>()
            .join(" · ");
        let _ = app
            .notification()
            .builder()
            .title(format!("{} watched products are on sale", notes.len()))
            .body(head)
            .show();
        return;
    }
    for (title, body) in notes {
        let _ = app.notification().builder().title(title).body(body).show();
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
    // Automatic checks reuse the saved offers until every shop's week ends;
    // manual refreshes always pull.
    if !force && store.ads_are_current(&settings) {
        store.end_refresh();
        return snapshot(store, db).await;
    }

    let key = settings.scavio_api_key.trim().to_string();
    let zip = settings.postal_code.trim().to_string();
    let terms = retailers::search_terms(&watchlist, 3);
    let mut fresh: Vec<(model::AdInfo, Vec<model::BogoItem>)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for spec in retailers::enabled(&settings) {
        let shop = retailers::shop_store(&settings, spec.id);
        let result = if spec.kind == retailers::Kind::Publix {
            if key.is_empty() {
                api::fetch_weekly_ad(&settings.store_number).await
            } else {
                scavio::fetch_weekly_ad(&key, &settings.store_number).await
            }
        } else {
            let ctx = retailers::Ctx {
                api_key: &key,
                store: &shop,
                zip: &zip,
                terms: &terms,
            };
            retailers::fetch(spec, &ctx).await
        };
        match result {
            Ok(items) => {
                if items.is_empty() {
                    continue;
                }
                match store::build_ad(&items, spec.id, &shop) {
                    Some(ad) => fresh.push((ad, items)),
                    None => errors.push(format!("{}: no dated offers came back.", spec.name)),
                }
            }
            Err(message) => {
                // The banner names the store before the reason, unless the
                // adapter already opened with it.
                let entry = if message.starts_with(spec.name) {
                    message
                } else {
                    format!("{}: {}", spec.name, message)
                };
                errors.push(entry);
            }
        }
    }
    store.end_refresh();

    if fresh.is_empty() {
        let message = if errors.is_empty() {
            "No offers came back. Check the retailers and stores in Settings.".to_string()
        } else {
            errors.join(" · ")
        };
        store.mark_error(&message);
        return emit_snapshot(app, store, db).await;
    }

    let notes = store.apply_refresh(fresh, &settings, &watchlist);
    // One retailer failing must not hide the ones that worked, so the error is
    // reported next to the offers that did arrive.
    if !errors.is_empty() {
        store.mark_error(&errors.join(" · "));
    }
    send_notifications(app, &settings, notes);
    emit_snapshot(app, store, db).await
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
            // A new ad only appears at the store's ad start (local midnight
            // after the saved week ends), so nothing is fetched before then.
            if !state.ad_started(&settings) {
                continue;
            }
            // The interval setting paces retries: at the first tick after the
            // ad start, and again while Scavio still serves last week's ad.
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
            let account = AccountHandle::open(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            let titles = store.titles();
            tauri::async_runtime::block_on(db.upgrade_product_watches(&titles))
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            store.save_mirror(&db.settings(), &db.watchlist());
            app.manage(store);
            app.manage(db);
            app.manage(account);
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
            account_status,
            account_login,
            account_logout,
            account_refresh,
            account_sync,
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
