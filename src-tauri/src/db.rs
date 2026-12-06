use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use libsql::{params_from_iter, Builder, Connection, Value};
use serde::{Deserialize, Serialize};

use crate::model::{Settings, WatchItem};

/// Where this install keeps its rows: a local libSQL file, or a Turso database.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub token: String,
}

impl DbConfig {
    fn is_remote(&self) -> bool {
        !self.url.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbInfo {
    pub mode: String,
    pub url: String,
    pub connected: bool,
    pub error: Option<String>,
}

struct State {
    conn: Option<Connection>,
    config: DbConfig,
    error: Option<String>,
}

#[derive(Default)]
struct Cache {
    settings: Settings,
    watchlist: Vec<WatchItem>,
}

pub struct DbHandle {
    state: tokio::sync::Mutex<State>,
    cache: Mutex<Cache>,
    config_path: PathBuf,
    local_path: PathBuf,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  store_number TEXT NOT NULL,
  check_interval_hours INTEGER NOT NULL,
  notifications_enabled INTEGER NOT NULL,
  close_to_tray INTEGER NOT NULL,
  auto_check INTEGER NOT NULL,
  theme TEXT NOT NULL,
  accent TEXT NOT NULL,
  font_family TEXT NOT NULL,
  font_size INTEGER NOT NULL,
  zoom REAL NOT NULL,
  purge_mode TEXT NOT NULL,
  purge_keep_ads INTEGER NOT NULL,
  purge_after_days INTEGER NOT NULL,
  auto_update INTEGER NOT NULL,
  update_interval_hours INTEGER NOT NULL,
  ad_display TEXT NOT NULL DEFAULT 'cards',
  ad_columns INTEGER NOT NULL DEFAULT 2
);
CREATE TABLE IF NOT EXISTS watches (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'keywords',
  tokens TEXT NOT NULL,
  created_at TEXT NOT NULL
);
"#;

const SETTINGS_COLUMNS: &str = "SELECT store_number, check_interval_hours, notifications_enabled, \
     close_to_tray, auto_check, theme, accent, font_family, font_size, zoom, purge_mode, \
     purge_keep_ads, purge_after_days, auto_update, update_interval_hours, \
     ad_display, ad_columns FROM settings WHERE id = 1";

const SETTINGS_UPSERT: &str = "INSERT INTO settings (
        id, store_number, check_interval_hours, notifications_enabled, close_to_tray,
        auto_check, theme, accent, font_family, font_size, zoom, purge_mode,
        purge_keep_ads, purge_after_days, auto_update, update_interval_hours,
        ad_display, ad_columns
     ) VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT(id) DO UPDATE SET
        store_number = excluded.store_number,
        check_interval_hours = excluded.check_interval_hours,
        notifications_enabled = excluded.notifications_enabled,
        close_to_tray = excluded.close_to_tray,
        auto_check = excluded.auto_check,
        theme = excluded.theme,
        accent = excluded.accent,
        font_family = excluded.font_family,
        font_size = excluded.font_size,
        zoom = excluded.zoom,
        purge_mode = excluded.purge_mode,
        purge_keep_ads = excluded.purge_keep_ads,
        purge_after_days = excluded.purge_after_days,
        auto_update = excluded.auto_update,
        update_interval_hours = excluded.update_interval_hours,
        ad_display = excluded.ad_display,
        ad_columns = excluded.ad_columns";

const WATCH_UPSERT: &str =
    "INSERT OR IGNORE INTO watches (id, name, kind, tokens, created_at) VALUES (?, ?, ?, ?, ?)";

fn settings_values(settings: &Settings) -> Vec<Value> {
    vec![
        Value::Text(settings.store_number.clone()),
        Value::Integer(settings.check_interval_hours as i64),
        Value::Integer(settings.notifications_enabled as i64),
        Value::Integer(settings.close_to_tray as i64),
        Value::Integer(settings.auto_check as i64),
        Value::Text(settings.theme.clone()),
        Value::Text(settings.accent.clone()),
        Value::Text(settings.font_family.clone()),
        Value::Integer(settings.font_size as i64),
        Value::Real(settings.zoom as f64),
        Value::Text(settings.purge_mode.clone()),
        Value::Integer(settings.purge_keep_ads as i64),
        Value::Integer(settings.purge_after_days as i64),
        Value::Integer(settings.auto_update as i64),
        Value::Integer(settings.update_interval_hours as i64),
        Value::Text(settings.ad_display.clone()),
        Value::Integer(settings.ad_columns as i64),
    ]
}

fn row_to_settings(row: &libsql::Row) -> Result<Settings, String> {
    let text = |index: i32| row.get::<String>(index).map_err(|e| e.to_string());
    let number = |index: i32| row.get::<i64>(index).map_err(|e| e.to_string());
    Ok(Settings {
        store_number: text(0)?,
        check_interval_hours: number(1)? as u32,
        notifications_enabled: number(2)? != 0,
        close_to_tray: number(3)? != 0,
        auto_check: number(4)? != 0,
        theme: text(5)?,
        accent: text(6)?,
        font_family: text(7)?,
        font_size: number(8)? as u32,
        zoom: row.get::<f64>(9).map_err(|e| e.to_string())? as f32,
        purge_mode: text(10)?,
        purge_keep_ads: number(11)? as u32,
        purge_after_days: number(12)? as u32,
        auto_update: number(13)? != 0,
        update_interval_hours: number(14)? as u32,
        ad_display: text(15)?,
        ad_columns: number(16)? as u32,
    })
}

fn watch_params(watch: &WatchItem) -> Vec<Value> {
    vec![
        Value::Text(watch.id.clone()),
        Value::Text(watch.name.clone()),
        Value::Text(watch.kind.clone()),
        Value::Text(watch.tokens.join(",")),
        Value::Text(watch.created_at.clone()),
    ]
}

impl DbHandle {
    pub fn open(app: &tauri::AppHandle) -> Result<Self, String> {
        // libSQL's async connect future is large; the Windows main thread only
        // gets a 1 MB stack, so build the handle on a roomier thread.
        let app = app.clone();
        let thread = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || Self::build(&app))
            .map_err(|e| format!("Could not start the database thread: {e}"))?;
        thread
            .join()
            .map_err(|_| "The database thread stopped unexpectedly.".to_string())?
    }

    fn build(app: &tauri::AppHandle) -> Result<Self, String> {
        use tauri::Manager;
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("Could not locate the app folder: {e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create the app folder: {e}"))?;
        let config_path = dir.join("database.json");
        let local_path = dir.join("publix-bogos.db");
        adopt_legacy_db(&dir, &local_path);
        let config = read_config(&config_path);
        let handle = Self {
            state: tokio::sync::Mutex::new(State {
                conn: None,
                config,
                error: None,
            }),
            cache: Mutex::new(Cache::default()),
            config_path,
            local_path,
        };
        tauri::async_runtime::block_on(handle.bootstrap())?;
        Ok(handle)
    }

    async fn bootstrap(&self) -> Result<(), String> {
        let config = self.state.lock().await.config.clone();
        let connected = if config.is_remote() {
            self.connect_remote(&config).await
        } else {
            self.connect_local().await
        };
        match connected {
            Ok(conn) => {
                self.ensure_schema(&conn).await?;
                self.seed_if_empty(&conn).await?;
                self.load_cache(&conn).await?;
                self.state.lock().await.conn = Some(conn);
                Ok(())
            }
            Err(error) => {
                // A dead Turso connection must never stop the app from opening.
                let conn = self.connect_local().await?;
                self.ensure_schema(&conn).await?;
                self.seed_if_empty(&conn).await?;
                self.load_cache(&conn).await?;
                let mut state = self.state.lock().await;
                state.conn = Some(conn);
                state.error = Some(error);
                Ok(())
            }
        }
    }

    async fn connect_local(&self) -> Result<Connection, String> {
        Builder::new_local(&self.local_path)
            .build()
            .await
            .map_err(|e| format!("Could not open the local database: {e}"))?
            .connect()
            .map_err(|e| format!("Could not open the local database: {e}"))
    }

    async fn connect_remote(&self, config: &DbConfig) -> Result<Connection, String> {
        Builder::new_remote(remote_url(&config.url), config.token.trim().to_string())
            .build()
            .await
            .map_err(|e| format!("Could not reach Turso: {e}"))?
            .connect()
            .map_err(|e| format!("Could not reach Turso: {e}"))
    }

    async fn ensure_schema(&self, conn: &Connection) -> Result<(), String> {
        conn.execute_batch(SCHEMA)
            .await
            .map_err(|e| format!("Could not prepare the database: {e}"))?;
        // Databases created before exact product watches have no kind column.
        let mut rows = conn
            .query("PRAGMA table_info(watches)", ())
            .await
            .map_err(|e| format!("Could not read the watchlist table: {e}"))?;
        let mut has_kind = false;
        while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
            let column: String = row.get(1).map_err(|e| e.to_string())?;
            if column == "kind" {
                has_kind = true;
            }
        }
        drop(rows);
        if !has_kind {
            conn.execute(
                "ALTER TABLE watches ADD COLUMN kind TEXT NOT NULL DEFAULT 'keywords'",
                (),
            )
            .await
            .map_err(|e| format!("Could not prepare the database: {e}"))?;
        }
        // Settings gained the weekly ad layout after the first release.
        let mut rows = conn
            .query("PRAGMA table_info(settings)", ())
            .await
            .map_err(|e| format!("Could not read the settings table: {e}"))?;
        let mut has_ad_display = false;
        let mut has_ad_columns = false;
        while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
            let column: String = row.get(1).map_err(|e| e.to_string())?;
            if column == "ad_display" {
                has_ad_display = true;
            } else if column == "ad_columns" {
                has_ad_columns = true;
            }
        }
        drop(rows);
        if !has_ad_display {
            conn.execute(
                "ALTER TABLE settings ADD COLUMN ad_display TEXT NOT NULL DEFAULT 'cards'",
                (),
            )
            .await
            .map_err(|e| format!("Could not prepare the database: {e}"))?;
        }
        if !has_ad_columns {
            conn.execute(
                "ALTER TABLE settings ADD COLUMN ad_columns INTEGER NOT NULL DEFAULT 2",
                (),
            )
            .await
            .map_err(|e| format!("Could not prepare the database: {e}"))?;
        }
        Ok(())
    }

    async fn connection(&self) -> Result<Connection, String> {
        self.state
            .lock()
            .await
            .conn
            .clone()
            .ok_or_else(|| "The database is not ready yet.".to_string())
    }

    /// First run on this database: import the legacy JSON state, or seed defaults.
    async fn seed_if_empty(&self, conn: &Connection) -> Result<(), String> {
        let mut rows = conn
            .query("SELECT COUNT(*) FROM settings", ())
            .await
            .map_err(|e| e.to_string())?;
        let count = match rows.next().await.map_err(|e| e.to_string())? {
            Some(row) => row.get::<i64>(0).map_err(|e| e.to_string())?,
            None => 0,
        };
        if count > 0 {
            return Ok(());
        }
        let dir = self
            .config_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let (settings, watchlist) = legacy_state(&dir);
        conn.execute(SETTINGS_UPSERT, params_from_iter(settings_values(&settings)))
            .await
            .map_err(|e| format!("Could not save settings: {e}"))?;
        for watch in &watchlist {
            conn.execute(WATCH_UPSERT, params_from_iter(watch_params(watch)))
                .await
                .map_err(|e| format!("Could not import a watch: {e}"))?;
        }
        Ok(())
    }

    async fn load_cache(&self, conn: &Connection) -> Result<(), String> {
        let mut rows = conn
            .query(SETTINGS_COLUMNS, ())
            .await
            .map_err(|e| e.to_string())?;
        let settings = match rows.next().await.map_err(|e| e.to_string())? {
            Some(row) => row_to_settings(&row)?,
            None => Settings::default(),
        };
        drop(rows);

        let mut rows = conn
            .query(
                "SELECT id, name, kind, created_at FROM watches ORDER BY created_at",
                (),
            )
            .await
            .map_err(|e| e.to_string())?;
        let mut watchlist = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
            let name: String = row.get(1).map_err(|e| e.to_string())?;
            let kind: String = row.get(2).map_err(|e| e.to_string())?;
            watchlist.push(WatchItem {
                id: row.get(0).map_err(|e| e.to_string())?,
                tokens: crate::matching::watch_tokens(&name),
                kind: if kind == crate::matching::KIND_PRODUCT {
                    crate::matching::KIND_PRODUCT.into()
                } else {
                    crate::matching::KIND_KEYWORDS.into()
                },
                name,
                created_at: row.get(3).map_err(|e| e.to_string())?,
            });
        }
        let mut cache = self.cache.lock().unwrap();
        cache.settings = settings;
        cache.watchlist = watchlist;
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.cache.lock().unwrap().settings.clone()
    }

    pub fn watchlist(&self) -> Vec<WatchItem> {
        self.cache.lock().unwrap().watchlist.clone()
    }

    pub async fn save_settings(&self, settings: Settings) -> Result<(), String> {
        let conn = self.connection().await?;
        conn.execute(SETTINGS_UPSERT, params_from_iter(settings_values(&settings)))
            .await
            .map_err(|e| format!("Could not save settings: {e}"))?;
        self.cache.lock().unwrap().settings = settings;
        Ok(())
    }

    pub async fn add_watch(&self, watch: WatchItem) -> Result<(), String> {
        let conn = self.connection().await?;
        conn.execute(WATCH_UPSERT, params_from_iter(watch_params(&watch)))
            .await
            .map_err(|e| format!("Could not save the watch: {e}"))?;
        self.cache.lock().unwrap().watchlist.push(watch);
        Ok(())
    }

    pub async fn remove_watch(&self, id: &str) -> Result<(), String> {
        let conn = self.connection().await?;
        conn.execute("DELETE FROM watches WHERE id = ?", params_from_iter(vec![Value::Text(id.to_string())]))
            .await
            .map_err(|e| format!("Could not remove the watch: {e}"))?;
        self.cache.lock().unwrap().watchlist.retain(|w| w.id != id);
        Ok(())
    }

    /// Older entries added from a card were stored as keyword watches. If the
    /// name is an exact ad title, tighten it so it follows that product only.
    pub async fn upgrade_product_watches(
        &self,
        titles: &std::collections::HashSet<String>,
    ) -> Result<(), String> {
        let ids: Vec<String> = {
            let cache = self.cache.lock().unwrap();
            cache
                .watchlist
                .iter()
                .filter(|watch| watch.kind != crate::matching::KIND_PRODUCT)
                .filter(|watch| titles.contains(&watch.tokens.join(" ")))
                .map(|watch| watch.id.clone())
                .collect()
        };
        if ids.is_empty() {
            return Ok(());
        }
        let conn = self.connection().await?;
        for id in &ids {
            conn.execute(
                "UPDATE watches SET kind = ? WHERE id = ?",
                params_from_iter(vec![
                    Value::Text(crate::matching::KIND_PRODUCT.into()),
                    Value::Text(id.clone()),
                ]),
            )
            .await
            .map_err(|e| format!("Could not update a watch: {e}"))?;
        }
        let mut cache = self.cache.lock().unwrap();
        for watch in cache.watchlist.iter_mut() {
            if ids.contains(&watch.id) {
                watch.kind = crate::matching::KIND_PRODUCT.into();
            }
        }
        Ok(())
    }

    pub async fn refresh_from_db(&self) -> Result<(), String> {
        let conn = self.connection().await?;
        self.load_cache(&conn).await
    }

    pub async fn info(&self) -> DbInfo {
        let state = self.state.lock().await;
        DbInfo {
            mode: if state.config.is_remote() {
                "turso".into()
            } else {
                "local".into()
            },
            url: state.config.url.trim().to_string(),
            connected: state.conn.is_some(),
            error: state.error.clone(),
        }
    }

    /// Point the app at another database. An empty URL switches back to local.
    pub async fn use_database(&self, config: DbConfig) -> Result<DbInfo, String> {
        let config = DbConfig {
            url: config.url.trim().to_string(),
            token: config.token.trim().to_string(),
        };
        let conn = if config.is_remote() {
            let conn = self.connect_remote(&config).await?;
            self.ensure_schema(&conn).await?;
            if self.count_watches(&conn).await? == 0 {
                // Empty database: put this device's data in it.
                self.push_cache(&conn).await?;
            }
            conn
        } else {
            let conn = self.connect_local().await?;
            self.ensure_schema(&conn).await?;
            conn
        };
        self.load_cache(&conn).await?;
        write_config(&self.config_path, &config)?;
        let mut state = self.state.lock().await;
        state.conn = Some(conn);
        state.config = config;
        state.error = None;
        Ok(DbInfo {
            mode: if state.config.is_remote() {
                "turso".into()
            } else {
                "local".into()
            },
            url: state.config.url.clone(),
            connected: true,
            error: None,
        })
    }

    async fn count_watches(&self, conn: &Connection) -> Result<i64, String> {
        let mut rows = conn
            .query("SELECT COUNT(*) FROM watches", ())
            .await
            .map_err(|e| e.to_string())?;
        match rows.next().await.map_err(|e| e.to_string())? {
            Some(row) => row.get::<i64>(0).map_err(|e| e.to_string()),
            None => Ok(0),
        }
    }

    async fn push_cache(&self, conn: &Connection) -> Result<(), String> {
        let (settings, watchlist) = {
            let cache = self.cache.lock().unwrap();
            (cache.settings.clone(), cache.watchlist.clone())
        };
        conn.execute(SETTINGS_UPSERT, params_from_iter(settings_values(&settings)))
            .await
            .map_err(|e| format!("Could not upload settings: {e}"))?;
        for watch in &watchlist {
            conn.execute(WATCH_UPSERT, params_from_iter(watch_params(watch)))
                .await
                .map_err(|e| format!("Could not upload a watch: {e}"))?;
        }
        Ok(())
    }

    /// Check a Turso URL and token without switching to it.
    pub async fn test_remote(url: &str, token: &str) -> Result<(), String> {
        let database = Builder::new_remote(remote_url(url), token.trim().to_string())
            .build()
            .await
            .map_err(|e| format!("Could not reach Turso: {e}"))?;
        let conn = database.connect().map_err(|e| e.to_string())?;
        let mut rows = conn
            .query("SELECT 1", ())
            .await
            .map_err(|e| format!("Turso rejected the connection: {e}"))?;
        let _ = rows.next().await;
        Ok(())
    }
}

fn remote_url(url: &str) -> String {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("libsql://") {
        format!("https://{rest}")
    } else {
        trimmed.to_string()
    }
}

fn read_config(path: &Path) -> DbConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_config(path: &Path, config: &DbConfig) -> Result<(), String> {
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| format!("Could not save the database settings: {e}"))
}

/// Older builds named the local database publix.db; move it to the current
/// name so an update keeps the existing rows.
fn adopt_legacy_db(dir: &Path, local_path: &Path) {
    if local_path.exists() {
        return;
    }
    let legacy = dir.join("publix.db");
    if !legacy.exists() {
        return;
    }
    if fs::rename(&legacy, local_path).is_err() {
        if fs::copy(&legacy, local_path).is_err() {
            return;
        }
        let _ = fs::remove_file(&legacy);
    }
    // libSQL may leave a write-ahead log and shared-memory file beside the DB.
    for suffix in ["-wal", "-shm"] {
        let from = dir.join(format!("publix.db{suffix}"));
        if from.exists() {
            let _ = fs::rename(&from, dir.join(format!("publix-bogos.db{suffix}")));
        }
    }
}

/// Read the watchlist and settings an older version kept in state.json.
fn legacy_state(dir: &Path) -> (Settings, Vec<WatchItem>) {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Legacy {
        #[serde(default)]
        settings: Settings,
        #[serde(default)]
        watchlist: Vec<WatchItem>,
    }
    let parsed = fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Legacy>(&text).ok())
        .unwrap_or_default();
    (parsed.settings, parsed.watchlist)
}
