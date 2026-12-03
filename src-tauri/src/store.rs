use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Datelike, Duration, Local, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::matching;
use crate::model::{AdInfo, BogoItem, ItemView, Settings, Snapshot, WatchItem};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persisted {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    watchlist: Vec<WatchItem>,
    #[serde(default)]
    notified: BTreeSet<String>,
    #[serde(default)]
    items: Vec<BogoItem>,
    #[serde(default)]
    ad: Option<AdInfo>,
    #[serde(default)]
    last_checked: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

pub struct AppStore {
    inner: Mutex<Persisted>,
    path: PathBuf,
    refreshing: AtomicBool,
}

impl AppStore {
    pub fn load(app: &AppHandle) -> Result<Self, String> {
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("Could not locate the config folder: {e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create the config folder: {e}"))?;
        let path = dir.join("state.json");

        let mut persisted = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Persisted>(&text).unwrap_or_default(),
            Err(_) => Persisted::default(),
        };
        // Watch tokens are derived data; refresh them in case the matcher changed.
        for watch in &mut persisted.watchlist {
            watch.tokens = matching::watch_tokens(&watch.name);
        }

        Ok(Self {
            inner: Mutex::new(persisted),
            path,
            refreshing: AtomicBool::new(false),
        })
    }

    fn write(path: &Path, persisted: &Persisted) {
        if let Ok(text) = serde_json::to_string_pretty(persisted) {
            let _ = fs::write(path, text);
        }
    }

    fn persist(&self, persisted: &Persisted) {
        Self::write(&self.path, persisted);
    }

    pub fn begin_refresh(&self) -> bool {
        !self.refreshing.swap(true, Ordering::SeqCst)
    }

    pub fn end_refresh(&self) {
        self.refreshing.store(false, Ordering::SeqCst);
    }

    pub fn settings(&self) -> Settings {
        self.inner.lock().unwrap().settings.clone()
    }

    /// The cached ad is reused until its end date passes or the store changes.
    pub fn ad_is_current(&self, store_number: &str) -> bool {
        let guard = self.inner.lock().unwrap();
        ad_still_current(
            guard.ad.as_ref(),
            !guard.items.is_empty(),
            store_number,
            Utc::now(),
        )
    }

    pub fn hours_since_check(&self) -> Option<f64> {
        let guard = self.inner.lock().unwrap();
        let stored = guard.last_checked.as_ref()?;
        let when = DateTime::parse_from_rfc3339(stored).ok()?;
        Some((Utc::now() - when.with_timezone(&Utc)).num_minutes() as f64 / 60.0)
    }

    pub fn save_settings(&self, settings: Settings) -> Result<bool, String> {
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

        let mut guard = self.inner.lock().unwrap();
        let changed = guard.settings.store_number != next.store_number;
        guard.settings = next;
        self.persist(&guard);
        Ok(changed)
    }

    pub fn add_watch(&self, name: &str) -> Result<(), String> {
        let name = name.trim();
        let tokens = matching::watch_tokens(name);
        if tokens.is_empty() {
            return Err("Enter a product name with at least two letters.".into());
        }
        let mut guard = self.inner.lock().unwrap();
        if guard
            .watchlist
            .iter()
            .any(|w| w.name.eq_ignore_ascii_case(name))
        {
            return Err("That product is already on your watchlist.".into());
        }
        let id = format!(
            "w-{}-{}",
            Utc::now().timestamp_millis(),
            guard.watchlist.len()
        );
        guard.watchlist.push(WatchItem {
            id,
            name: name.to_string(),
            tokens,
            created_at: Utc::now().to_rfc3339(),
        });
        self.persist(&guard);
        Ok(())
    }

    pub fn remove_watch(&self, id: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.watchlist.retain(|w| w.id != id);
        self.persist(&guard);
    }

    pub fn apply_refresh(&self, items: Vec<BogoItem>, ad: Option<AdInfo>) -> Vec<(String, String)> {
        let mut guard = self.inner.lock().unwrap();
        let week_changed = match (&guard.ad, &ad) {
            (Some(old), Some(new)) => old.end_date != new.end_date,
            _ => true,
        };
        if week_changed {
            guard.notified.clear();
        }
        guard.items = items;
        guard.ad = ad;
        guard.last_checked = Some(Utc::now().to_rfc3339());
        guard.error = None;

        let watchlist = guard.watchlist.clone();
        let items = std::mem::take(&mut guard.items);
        let mut notes: Vec<(String, String)> = Vec::new();
        for item in &items {
            for watch in &watchlist {
                if matching::matches_item(&watch.tokens, &item.title, &item.brand) {
                    let key = format!("{}|{}", watch.id, item.id);
                    if guard.notified.insert(key) {
                        let prefix = if item.bogo { "BOGO" } else { "In the ad" };
                        notes.push((
                            format!("{}: {}", prefix, truncate(&item.title, 80)),
                            format!("{} · matches \"{}\"", item.deal, watch.name),
                        ));
                    }
                }
            }
        }
        guard.items = items;
        self.persist(&guard);
        notes
    }

    pub fn mark_error(&self, message: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.error = Some(message.to_string());
        self.persist(&guard);
    }

    pub fn snapshot(&self) -> Snapshot {
        let guard = self.inner.lock().unwrap();
        let settings = guard.settings.clone();
        let mut matches = 0usize;
        let items: Vec<ItemView> = guard
            .items
            .iter()
            .map(|item| {
                let mut ids = Vec::new();
                let mut names = Vec::new();
                for watch in &guard.watchlist {
                    if matching::matches_item(&watch.tokens, &item.title, &item.brand) {
                        ids.push(watch.id.clone());
                        names.push(watch.name.clone());
                    }
                }
                if !ids.is_empty() {
                    matches += 1;
                }
                ItemView {
                    item: item.clone(),
                    matched_watch_ids: ids,
                    matched_watch_names: names,
                }
            })
            .collect();

        Snapshot {
            version: env!("CARGO_PKG_VERSION").to_string(),
            settings,
            watchlist: guard.watchlist.clone(),
            items,
            ad: guard.ad.clone(),
            last_checked: guard.last_checked.clone(),
            last_checked_label: guard
                .last_checked
                .as_deref()
                .and_then(format_updated)
                .unwrap_or_else(|| "Never".into()),
            error: guard.error.clone(),
            refreshing: self.refreshing.load(Ordering::SeqCst),
            matches,
        }
    }
}

/// A cached ad stays authoritative until its end date passes.
fn ad_still_current(
    ad: Option<&AdInfo>,
    has_items: bool,
    store: &str,
    now: DateTime<Utc>,
) -> bool {
    let Some(ad) = ad else { return false };
    if !has_items || ad.store_number != store {
        return false;
    }
    DateTime::parse_from_rfc3339(&ad.end_date)
        .map(|end| end.with_timezone(&Utc) > now)
        .unwrap_or(false)
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn format_updated(value: &str) -> Option<String> {
    let when = DateTime::parse_from_rfc3339(value).ok()?;
    Some(when.with_timezone(&Local).format("%b %d, %I:%M %p").to_string())
}

fn day_label(date: DateTime<Utc>) -> String {
    format!("{} {}", date.format("%b"), date.day())
}

/// The ad week is the most common end date across the offers.
pub fn build_ad(items: &[BogoItem], store: &str) -> Option<AdInfo> {
    use std::collections::HashMap;

    let mut counts: HashMap<i64, usize> = HashMap::new();
    let mut ends: HashMap<i64, DateTime<Utc>> = HashMap::new();
    for item in items {
        if let Ok(end) = DateTime::parse_from_rfc3339(&item.end_date) {
            let end = end.with_timezone(&Utc);
            let key = end.timestamp();
            *counts.entry(key).or_default() += 1;
            ends.entry(key).or_insert(end);
        }
    }
    let (key, _) = counts.iter().max_by_key(|(_, count)| **count)?;
    let end = *ends.get(key)?;
    let start = end - Duration::days(6);
    Some(AdInfo {
        label: format!("{} – {}", day_label(start), day_label(end)),
        start_date: start.to_rfc3339(),
        end_date: end.to_rfc3339(),
        store_number: store.to_string(),
        fetched_at: Utc::now().to_rfc3339(),
        total: items.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(end: &str, title: &str) -> BogoItem {
        BogoItem {
            id: title.to_string(),
            title: title.to_string(),
            end_date: end.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn ad_uses_most_common_end_date() {
        let items = vec![
            item("2026-12-09T23:59:59Z", "A"),
            item("2026-12-09T23:59:59Z", "B"),
            item("2026-12-16T23:59:59Z", "C"),
        ];
        let ad = build_ad(&items, "1009").unwrap();
        assert_eq!(ad.label, "Dec 3 – Dec 9");
    }

    #[test]
    fn ad_is_none_without_items() {
        assert!(build_ad(&[], "1009").is_none());
    }

    fn ad_until(end: &str) -> AdInfo {
        AdInfo {
            end_date: end.to_string(),
            store_number: "1009".into(),
            ..Default::default()
        }
    }

    fn at(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(value).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn cached_ad_is_reused_until_it_ends() {
        let ad = ad_until("2026-12-09T23:59:59Z");
        assert!(ad_still_current(
            Some(&ad),
            true,
            "1009",
            at("2026-12-05T12:00:00Z")
        ));
    }

    #[test]
    fn cached_ad_is_not_reused_after_it_ends() {
        let ad = ad_until("2026-12-09T23:59:59Z");
        assert!(!ad_still_current(
            Some(&ad),
            true,
            "1009",
            at("2026-12-10T00:00:00Z")
        ));
    }

    #[test]
    fn cached_ad_is_not_reused_for_another_store_or_no_items() {
        let ad = ad_until("2026-12-09T23:59:59Z");
        let now = at("2026-12-05T12:00:00Z");
        assert!(!ad_still_current(Some(&ad), true, "1234", now));
        assert!(!ad_still_current(Some(&ad), false, "1009", now));
        assert!(!ad_still_current(None, true, "1009", now));
    }
}
