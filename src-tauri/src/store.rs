use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::archive::{self, AdRecord};
use crate::db::DbInfo;
use crate::matching;
use crate::model::{
    AdInfo, AdsInfo, BogoItem, ItemView, ProductHistory, ProductWeek, Settings, Snapshot, WatchItem,
};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persisted {
    /// Mirrors the database for the Android background worker and older builds.
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    watchlist: Vec<WatchItem>,
    #[serde(default)]
    notified: BTreeSet<String>,
    #[serde(default)]
    last_checked: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

struct Inner {
    state: Persisted,
    ads: Vec<AdRecord>,
}

/// Local, per-device data: the ad archive, notification bookkeeping and a
/// mirror of the database rows for the Android background worker.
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

        let persisted = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Persisted>(&text).unwrap_or_default(),
            Err(_) => Persisted::default(),
        };

        let mut ads = archive::load(&ads_path);
        // Ads cached by older versions still hold raw HTML entities in their
        // text, and predate the other retailers so they carry no retailer id.
        for record in &mut ads {
            if record.ad.retailer.is_empty() {
                record.ad.retailer = "publix".into();
            }
            for item in &mut record.items {
                if item.retailer.is_empty() {
                    item.retailer = "publix".into();
                }
                crate::text::clean_item(item);
            }
        }

        let store = Self {
            inner: Mutex::new(Inner {
                state: persisted,
                ads,
            }),
            path,
            ads_path,
            refreshing: AtomicBool::new(false),
        };
        let guard = store.inner.lock().unwrap();
        store.persist_state(&guard);
        drop(guard);
        Ok(store)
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

    /// Keep the JSON mirror in step with the database rows.
    pub fn save_mirror(&self, settings: &Settings, watchlist: &[WatchItem]) {
        let mut guard = self.inner.lock().unwrap();
        guard.state.settings = settings.clone();
        guard.state.watchlist = watchlist.to_vec();
        self.persist_state(&guard);
    }

    /// The cached offers are reused until every shop's week ends.
    pub fn ads_are_current(&self, settings: &Settings) -> bool {
        let guard = self.inner.lock().unwrap();
        crate::retailers::enabled(settings).iter().all(|spec| {
            let store = crate::retailers::shop_store(settings, spec.id);
            match archive::current(&guard.ads, spec.id, &store) {
                Some(record) if !record.items.is_empty() => {
                    DateTime::parse_from_rfc3339(&record.ad.end_date)
                        .map(|end| end.with_timezone(&Utc) > Utc::now())
                        .unwrap_or(false)
                }
                _ => false,
            }
        })
    }

    pub fn hours_since_check(&self) -> Option<f64> {
        let guard = self.inner.lock().unwrap();
        let stored = guard.state.last_checked.as_ref()?;
        let when = DateTime::parse_from_rfc3339(stored).ok()?;
        Some((Utc::now() - when.with_timezone(&Utc)).num_minutes() as f64 / 60.0)
    }

    /// Local midnight after the saved ad week ends, i.e. when the next ad starts.
    ///
    /// Publix stores ad dates as UTC midnight of the local calendar day, so the
    /// end date is read in local time before rolling over one day.
    pub fn next_ad_start(&self, store_number: &str) -> Option<DateTime<Local>> {
        let guard = self.inner.lock().unwrap();
        let record = archive::current(&guard.ads, "publix", store_number)?;
        let end = DateTime::parse_from_rfc3339(&record.ad.end_date)
            .ok()?
            .with_timezone(&Utc);
        let last_day = end.with_timezone(&Local).date_naive();
        let next = last_day.succ_opt()?.and_hms_opt(0, 0, 0)?;
        Local.from_local_datetime(&next).single()
    }

    /// True once the store's next ad week should have started, which is the only
    /// moment a new ad is worth fetching.
    pub fn ad_started(&self, settings: &Settings) -> bool {
        match self.next_ad_start(&settings.store_number) {
            Some(start) => Local::now() >= start,
            None => true,
        }
    }

    pub fn apply_refresh(
        &self,
        fresh: Vec<(AdInfo, Vec<BogoItem>)>,
        settings: &Settings,
        watchlist: &[WatchItem],
    ) -> Vec<(String, String)> {
        let mut guard = self.inner.lock().unwrap();
        let week_changed = fresh.iter().any(|(ad, _)| {
            archive::current(&guard.ads, archive::retailer_of(ad), &ad.store_number)
                .map(|record| record.ad.end_date != ad.end_date)
                .unwrap_or(true)
        });
        if week_changed {
            guard.state.notified.clear();
        }

        let mut notes: Vec<(String, String)> = Vec::new();
        for (_, items) in &fresh {
            for item in items {
                for watch in watchlist {
                    if matching::matches_watch(watch, &item.title, &item.brand) {
                        let key = format!("{}|{}", watch.id, item.id);
                        if guard.state.notified.insert(key) {
                            let prefix = if item.bogo { "BOGO" } else { "On sale" };
                            let shop = crate::retailers::name(&item.retailer);
                            notes.push((
                                format!("{} at {}: {}", prefix, shop, truncate(&item.title, 70)),
                                format!("{} · matches \"{}\"", item.deal, watch.name),
                            ));
                        }
                    }
                }
            }
        }

        let saved = !fresh.is_empty();
        for (ad, items) in fresh {
            archive::upsert(&mut guard.ads, AdRecord { ad, items });
        }
        if saved {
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

    /// Saved ads, newest ad week first, with each shop's current ad flagged.
    pub fn ads_info(&self) -> AdsInfo {
        let guard = self.inner.lock().unwrap();
        archive::info(&self.ads_path, &guard.ads)
    }

    /// Apply the saved retention rule right now.
    pub fn purge_ads(&self, settings: &Settings) -> AdsInfo {
        let mut guard = self.inner.lock().unwrap();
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
        archive::info(&self.ads_path, &guard.ads)
    }

    /// Normalized titles of every current ad, so older card watches can be
    /// recognized and tightened to their exact product.
    pub fn titles(&self) -> HashSet<String> {
        let guard = self.inner.lock().unwrap();
        guard
            .ads
            .iter()
            .flat_map(|record| record.items.iter())
            .map(|item| matching::watch_tokens(&item.title).join(" "))
            .collect()
    }

    /// Every product the archive has seen, newest week first, one row per
    /// retailer and product so the same item at two stores stays apart.
    pub fn history(&self) -> Vec<ProductHistory> {
        let guard = self.inner.lock().unwrap();
        let mut records: Vec<&AdRecord> = guard.ads.iter().collect();
        records.sort_by_key(|record| date_or_epoch(&record.ad.end_date));

        let mut current_end: HashMap<String, String> = HashMap::new();
        for record in &records {
            current_end.insert(
                archive::retailer_of(&record.ad).to_string(),
                record.ad.end_date.clone(),
            );
        }

        let mut products: HashMap<String, ProductHistory> = HashMap::new();
        for record in records {
            let retailer = archive::retailer_of(&record.ad).to_string();
            for item in &record.items {
                let tokens = matching::watch_tokens(&item.title).join(" ");
                if tokens.is_empty() {
                    continue;
                }
                let key = format!("{retailer}|{tokens}");
                let entry = products.entry(key.clone()).or_insert_with(|| ProductHistory {
                    key,
                    retailer: retailer.clone(),
                    title: item.title.clone(),
                    brand: item.brand.clone(),
                    department: item.department.clone(),
                    image_url: item.image_url.clone(),
                    weeks_seen: 0,
                    in_current: false,
                    current_deal: String::new(),
                    current_saving: String::new(),
                    best_saving: None,
                    weeks: Vec::new(),
                });
                entry.title = item.title.clone();
                if !item.brand.is_empty() {
                    entry.brand = item.brand.clone();
                }
                if !item.department.is_empty() {
                    entry.department = item.department.clone();
                }
                if !item.image_url.is_empty() {
                    entry.image_url = item.image_url.clone();
                }

                if let Some(week) = entry.weeks.first_mut() {
                    if week.end_date == record.ad.end_date {
                        // The ad can list one product on several pages; keep
                        // the strongest offer for that week.
                        if item.bogo && !week.bogo {
                            week.deal = item.deal.clone();
                            week.saving = item.additional_info.clone();
                            week.bogo = true;
                        }
                        continue;
                    }
                }
                entry.weeks.insert(
                    0,
                    ProductWeek {
                        retailer: retailer.clone(),
                        label: record.ad.label.clone(),
                        end_date: record.ad.end_date.clone(),
                        deal: item.deal.clone(),
                        saving: item.additional_info.clone(),
                        bogo: item.bogo,
                    },
                );
            }
        }

        let mut list: Vec<ProductHistory> = products.into_values().collect();
        for product in &mut list {
            product.weeks_seen = product.weeks.len();
            if let Some(current) = current_end.get(&product.retailer) {
                if let Some(week) = product.weeks.iter().find(|week| &week.end_date == current) {
                    product.in_current = true;
                    product.current_deal = week.deal.clone();
                    product.current_saving = week.saving.clone();
                }
            }
            product.best_saving = product
                .weeks
                .iter()
                .filter(|week| saving_amount(&week.saving) > 0.0)
                .max_by(|a, b| saving_amount(&a.saving).total_cmp(&saving_amount(&b.saving)))
                .map(|week| week.saving.clone());
        }
        list.sort_by(|a, b| {
            b.weeks
                .first()
                .map(|week| date_or_epoch(&week.end_date))
                .cmp(&a.weeks.first().map(|week| date_or_epoch(&week.end_date)))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        list
    }

    pub fn snapshot(
        &self,
        settings: &Settings,
        watchlist: &[WatchItem],
        db: DbInfo,
    ) -> Snapshot {
        let guard = self.inner.lock().unwrap();
        let mut ads: Vec<AdInfo> = Vec::new();
        let mut items: Vec<ItemView> = Vec::new();
        let mut matches = 0usize;

        for spec in crate::retailers::enabled(settings) {
            let store = crate::retailers::shop_store(settings, spec.id);
            let Some(record) = archive::current(&guard.ads, spec.id, &store) else {
                continue;
            };
            ads.push(record.ad.clone());
            for item in &record.items {
                let mut ids = Vec::new();
                let mut names = Vec::new();
                for watch in watchlist {
                    if matching::matches_watch(watch, &item.title, &item.brand) {
                        ids.push(watch.id.clone());
                        names.push(watch.name.clone());
                    }
                }
                if !ids.is_empty() {
                    matches += 1;
                }
                items.push(ItemView {
                    item: item.clone(),
                    matched_watch_ids: ids,
                    matched_watch_names: names,
                });
            }
        }

        Snapshot {
            version: env!("CARGO_PKG_VERSION").to_string(),
            image_base: crate::images::base_url().to_string(),
            settings: settings.clone(),
            watchlist: watchlist.to_vec(),
            items,
            ads,
            retailers: crate::retailers::info_list(settings),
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
            db,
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

fn date_or_epoch(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.with_timezone(&Utc))
        .unwrap_or_else(|_| DateTime::<Utc>::from_timestamp(0, 0).expect("a valid epoch timestamp"))
}

/// The dollar figure in a line like "SAVE UP TO $9.79".
fn saving_amount(text: &str) -> f64 {
    let Some(start) = text.find('$') else {
        return 0.0;
    };
    let mut value = String::new();
    for ch in text[start + 1..].chars() {
        if ch.is_ascii_digit() || (ch == '.' && !value.contains('.')) {
            value.push(ch);
        } else {
            break;
        }
    }
    value.parse::<f64>().unwrap_or(0.0)
}

/// The ad week is the most common end date across the offers.
pub fn build_ad(items: &[BogoItem], retailer: &str, store: &str) -> Option<AdInfo> {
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
        retailer: if retailer.is_empty() {
            "publix".into()
        } else {
            retailer.to_string()
        },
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
        let ad = build_ad(&items, "publix", "1009").unwrap();
        assert_eq!(ad.label, "Dec 3 – Dec 9");
    }

    #[test]
    fn ad_is_none_without_items() {
        assert!(build_ad(&[], "publix", "1009").is_none());
    }
}
