mod api;
mod archive;
mod images;
mod matching;
mod model;
mod store;
mod text;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
#[cfg(desktop)]
use tauri::{WindowEvent, menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
use tauri_plugin_notification::NotificationExt;

use model::{AdsInfo, Settings, Snapshot};
use store::AppStore;

#[tauri::command]
fn get_snapshot(state: tauri::State<'_, AppStore>) -> Snapshot {
    state.snapshot()
}

#[tauri::command]
fn get_ads_info(state: tauri::State<'_, AppStore>) -> AdsInfo {
    state.ads_info()
}

#[tauri::command]
fn purge_ads(state: tauri::State<'_, AppStore>) -> AdsInfo {
    state.purge_ads()
}

#[tauri::command]
async fn refresh(app: AppHandle, state: tauri::State<'_, AppStore>) -> Result<Snapshot, String> {
    Ok(perform_refresh(&app, &state, true).await)
}

#[tauri::command]
fn add_watch(state: tauri::State<'_, AppStore>, name: String) -> Result<Snapshot, String> {
    state.add_watch(&name)?;
    Ok(state.snapshot())
}

#[tauri::command]
fn remove_watch(state: tauri::State<'_, AppStore>, id: String) -> Snapshot {
    state.remove_watch(&id);
    state.snapshot()
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, AppStore>,
    settings: Settings,
) -> Result<Snapshot, String> {
    let store_changed = state.save_settings(settings)?;
    if store_changed {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = handle.state::<AppStore>();
            perform_refresh(&handle, &state, true).await;
        });
    }
    let snapshot = state.snapshot();
    let _ = app.emit("state-updated", snapshot.clone());
    Ok(snapshot)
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
        let _ = app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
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

fn send_refresh_emitted(app: &AppHandle, snapshot: &Snapshot) {
    let _ = app.emit("state-updated", snapshot.clone());
}

async fn perform_refresh(app: &AppHandle, store: &AppStore, force: bool) -> Snapshot {
    if !store.begin_refresh() {
        return store.snapshot();
    }
    let settings = store.settings();
    // Automatic checks reuse the saved ad until its week ends; manual refreshes always pull.
    if !force && store.ad_is_current(&settings.store_number) {
        store.end_refresh();
        return store.snapshot();
    }
    let result = api::fetch_weekly_ad(&settings.store_number).await;
    store.end_refresh();

    match result {
        Ok(items) => {
            let ad = store::build_ad(&items, &settings.store_number);
            let notes = store.apply_refresh(items, ad);
            send_notifications(app, &settings, notes);
            let snapshot = store.snapshot();
            send_refresh_emitted(app, &snapshot);
            snapshot
        }
        Err(message) => {
            store.mark_error(&message);
            let snapshot = store.snapshot();
            send_refresh_emitted(app, &snapshot);
            snapshot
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
                    perform_refresh(&handle, &state, true).await;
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
            let store = handle.state::<AppStore>();
            if store.settings().close_to_tray {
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
            if state.settings().auto_check {
                perform_refresh(&app, &state, false).await;
            }
        }

        loop {
            tokio::time::sleep(Duration::from_secs(300)).await;
            let state = app.state::<AppStore>();
            let settings = state.settings();
            if !settings.auto_check {
                continue;
            }
            let due = state
                .hours_since_check()
                .map(|hours| hours >= settings.check_interval_hours as f64)
                .unwrap_or(true);
            if due {
                perform_refresh(&app, &state, false).await;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
        .setup(|app| {
            let store = AppStore::load(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            app.manage(store);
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
            purge_ads,
            refresh,
            add_watch,
            remove_watch,
            save_settings,
            quit_app,
            test_notification
        ])
        .run(tauri::generate_context!())
        .expect("error while running Publix BOGOs");
}
