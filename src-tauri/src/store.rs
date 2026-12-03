use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Datelike, Duration, Local, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::archive::{self, AdRecord};
use crate::matching;
use crate::model::{AdInfo, AdsInfo, BogoItem, ItemView, Settings, Snapshot, WatchItem};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persisted {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    watchlist: Vec<WatchItem>,
    #[serde(default)]
    notified: BTreeSet<String>,
    /// Older versions kept the current ad here; it now lives in ads.json.
    #[serde(default)]
    items: Vec<BogoItem>,
    #[serde(default)]
    ad: Option<AdInfo>,
    #[serde(default)]
    last_checked: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

struct Inner {
    state: Persisted,
    ads: Vec<AdRecord>,
}

pub struct AppStore {
    inner: Mutex<Inner>,
    path: PathBuf,
    ads_path: PathBuf,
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
        let ads_path = dir.join("ads.json");

        let mut persisted = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Persisted>(&text).unwrap_or_default(),
            Err(_) => Persisted::default(),
        };
        // The Android background worker reads this file, so it must exist from
        // the first launch instead of waiting for the first settings change.
        #[cfg(mobile)]
        if !path.exists() {
            Self::write(&path, &persisted);
        }
        // Watch tokens are derived data; refresh them in case the matcher changed.
        for watch in &mut persisted.watchlist {
            watch.tokens = matching::watch_tokens(&watch.name);
        }

        let mut ads = archive::load(&ads_path);
        // Ads cached by older versions still hold raw HTML entities in their text.
        for record in &mut ads {
            for item in &mut record.items {
                crate::text::clean_item(item);
            }
        }
        // Move an ad written by an older version out of state.json.
        let mut legacy_items = std::mem::take(&mut persisted.items);
        for item in &mut legacy_items {
            crate::text::clean_item(item);
        }
        if let Some(ad) = persisted.ad.take() {
            if !legacy_items.is_empty() {
                archive::upsert(
                    &mut ads,
                    AdRecord {
                        ad,
                        items: legacy_items,
                    },
                );
                archive::save(&ads_path, &ads);
            }
            Self::write(&path, &persisted);
        }

        Ok(Self {
            inner: Mutex::new(Inner {
                state: persisted,
                ads,
            }),
            path,
            ads_path,
            refreshing: AtomicBool::new(false),
        })
    }

    fn write(path: &Path, persisted: &Persisted) {
        if let Ok(text) = serde_json::to_string_pretty(persisted) {
            let _ = fs::write(path, text);
        }
    }

    fn persist_state(&self, inner: &Inner) {
        Self::write(&self.path, &inner.state);
    }

    fn persist_ads(&self, inner: &Inner) {
        archive::save(&self.ads_path, &inner.ads);
    }

    pub fn begin_refresh(&self) -> bool {
        !self.refreshing.swap(true, Ordering::SeqCst)
    }

    pub fn end_refresh(&self) {
        self.refreshing.store(false, Ordering::SeqCst);
    }

    pub fn settings(&self) -> Settings {
        self.inner.lock().unwrap().state.settings.clone()
    }

    /// The cached ad is reused until its end date passes or the store changes.
    pub fn ad_is_current(&self, store_number: &str) -> bool {
        let guard = self.inner.lock().unwrap();
        let Some(record) = archive::current(&guard.ads, store_number) else {
            return false;
        };
        if record.items.is_empty() {
            return false;
        }
        DateTime::parse_from_rfc3339(&record.ad.end_date)
            .map(|end| end.with_timezone(&Utc) > Utc::now())
            .unwrap_or(false)
    }

    pub fn hours_since_check(&self) -> Option<f64> {
        let guard = self.inner.lock().unwrap();
        let stored = guard.state.last_checked.as_ref()?;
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
        next.purge_keep_ads = next.purge_keep_ads.clamp(1, 104);
        next.purge_after_days = next.purge_after_days.clamp(7, 3650);
        if !matches!(next.purge_mode.as_str(), "never" | "count" | "days") {
            next.purge_mode = "never".into();
        }

        let mut guard = self.inner.lock().unwrap();
        let changed = guard.state.settings.store_number != next.store_number;
        guard.state.settings = next;
        self.persist_state(&guard);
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
            .state
            .watchlist
            .iter()
            .any(|w| w.name.eq_ignore_ascii_case(name))
        {
            return Err("That product is already on your watchlist.".into());
        }
        let id = format!(
            "w-{}-{}",
            Utc::now().timestamp_millis(),
            guard.state.watchlist.len()
        );
        guard.state.watchlist.push(WatchItem {
            id,
            name: name.to_string(),
            tokens,
            created_at: Utc::now().to_rfc3339(),
        });
        self.persist_state(&guard);
        Ok(())
    }

    pub fn remove_watch(&self, id: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.state.watchlist.retain(|w| w.id != id);
        self.persist_state(&guard);
    }

    pub fn apply_refresh(&self, items: Vec<BogoItem>, ad: Option<AdInfo>) -> Vec<(String, String)> {
        let mut guard = self.inner.lock().unwrap();
        let settings = guard.state.settings.clone();
        let previous_end = archive::current(&guard.ads, &settings.store_number)
            .map(|record| record.ad.end_date.clone());
        let week_changed = match (&previous_end, &ad) {
            (Some(old), Some(new)) => *old != new.end_date,
            _ => true,
        };
        if week_changed {
            guard.state.notified.clear();
        }

        let watchlist = guard.state.watchlist.clone();
        let mut notes: Vec<(String, String)> = Vec::new();
        for item in &items {
            for watch in &watchlist {
                if matching::matches_item(&watch.tokens, &item.title, &item.brand) {
                    let key = format!("{}|{}", watch.id, item.id);
                    if guard.state.notified.insert(key) {
                        let prefix = if item.bogo { "BOGO" } else { "In the ad" };
                        notes.push((
                            format!("{}: {}", prefix, truncate(&item.title, 80)),
                            format!("{} · matches \"{}\"", item.deal, watch.name),
                        ));
                    }
                }
            }
        }

        if let Some(ad) = ad {
            archive::upsert(&mut guard.ads, AdRecord { ad, items });
            archive::purge(
                &mut guard.ads,
                &settings.purge_mode,
                settings.purge_keep_ads,
                settings.purge_after_days,
                Utc::now(),
            );
            self.persist_ads(&guard);
        }

        guard.state.last_checked = Some(Utc::now().to_rfc3339());
        guard.state.error = None;
        self.persist_state(&guard);
        notes
    }

    pub fn mark_error(&self, message: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.state.error = Some(message.to_string());
        self.persist_state(&guard);
    }

    /// Saved ads, newest ad week first, with the current ad flagged.
    pub fn ads_info(&self) -> AdsInfo {
        let guard = self.inner.lock().unwrap();
        archive::info(
            &self.ads_path,
            &guard.ads,
            &guard.state.settings.store_number,
        )
    }

    /// Apply the saved retention rule right now.
    pub fn purge_ads(&self) -> AdsInfo {
        let mut guard = self.inner.lock().unwrap();
        let settings = guard.state.settings.clone();
        let removed = archive::purge(
            &mut guard.ads,
            &settings.purge_mode,
            settings.purge_keep_ads,
            settings.purge_after_days,
            Utc::now(),
        );
        if removed > 0 {
            self.persist_ads(&guard);
        }
        archive::info(&self.ads_path, &guard.ads, &settings.store_number)
    }

    pub fn snapshot(&self) -> Snapshot {
        let guard = self.inner.lock().unwrap();
        let settings = guard.state.settings.clone();
        let current = archive::current(&guard.ads, &settings.store_number);
        let saved: &[BogoItem] = current
            .map(|record| record.items.as_slice())
            .unwrap_or(&[]);
        let mut matches = 0usize;
        let items: Vec<ItemView> = saved
            .iter()
            .map(|item| {
                let mut ids = Vec::new();
                let mut names = Vec::new();
                for watch in &guard.state.watchlist {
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
            image_base: crate::images::base_url().to_string(),
            settings,
            watchlist: guard.state.watchlist.clone(),
            items,
            ad: current.map(|record| record.ad.clone()),
            last_checked: guard.state.last_checked.clone(),
            last_checked_label: guard
                .state
                .last_checked
                .as_deref()
                .and_then(format_updated)
                .unwrap_or_else(|| "Never".into()),
            error: guard.state.error.clone(),
            refreshing: self.refreshing.load(Ordering::SeqCst),
            matches,
        }
    }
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
}
