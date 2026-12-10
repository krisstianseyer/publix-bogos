use std::cmp::Reverse;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::model::{AdInfo, AdSummary, AdsInfo, BogoItem};

/// One saved weekly ad: the ad header plus every product it listed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdRecord {
    pub ad: AdInfo,
    pub items: Vec<BogoItem>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct AdsFile {
    #[serde(default)]
    ads: Vec<AdRecord>,
}

pub fn load(path: &Path) -> Vec<AdRecord> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<AdsFile>(&text).ok())
        .map(|file| file.ads)
        .unwrap_or_default()
}

pub fn save(path: &Path, ads: &[AdRecord]) {
    let file = AdsFile {
        ads: ads.to_vec(),
    };
    if let Ok(text) = serde_json::to_string(&file) {
        let _ = fs::write(path, text);
    }
}

fn epoch() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(0, 0).expect("a valid epoch timestamp")
}

fn parse(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date| date.with_timezone(&Utc))
}

fn end_key(record: &AdRecord) -> DateTime<Utc> {
    parse(&record.ad.end_date)
        .or_else(|| parse(&record.ad.fetched_at))
        .unwrap_or_else(epoch)
}

/// Publix ads archived before other retailers existed carry no id.
pub fn retailer_of(ad: &AdInfo) -> &str {
    if ad.retailer.is_empty() {
        "publix"
    } else {
        &ad.retailer
    }
}

fn same_shop(a: &AdInfo, b: &AdInfo) -> bool {
    retailer_of(a) == retailer_of(b) && a.store_number == b.store_number
}

fn record_id(record: &AdRecord) -> String {
    format!(
        "{}|{}|{}",
        retailer_of(&record.ad),
        record.ad.store_number,
        record.ad.end_date
    )
}

/// Replace the saved copy of the same ad week, or add it to the archive.
pub fn upsert(ads: &mut Vec<AdRecord>, record: AdRecord) {
    if let Some(slot) = ads.iter_mut().find(|saved| {
        same_shop(&saved.ad, &record.ad) && saved.ad.end_date == record.ad.end_date
    }) {
        *slot = record;
    } else {
        ads.push(record);
    }
}

/// The ad the app is currently showing: the latest fetch for one shop.
pub fn current<'a>(ads: &'a [AdRecord], retailer: &str, store: &str) -> Option<&'a AdRecord> {
    let want = if retailer.is_empty() {
        "publix"
    } else {
        retailer
    };
    ads.iter()
        .filter(|record| retailer_of(&record.ad) == want && record.ad.store_number == store)
        .max_by_key(|record| parse(&record.ad.fetched_at).unwrap_or_else(epoch))
}

/// Apply the retention rule. The newest fetch is never removed.
pub fn purge(
    ads: &mut Vec<AdRecord>,
    mode: &str,
    keep: u32,
    days: u32,
    now: DateTime<Utc>,
) -> usize {
    if ads.is_empty() || mode == "never" {
        return 0;
    }
    let protected = ads
        .iter()
        .enumerate()
        .max_by_key(|(_, record)| parse(&record.ad.fetched_at).unwrap_or_else(epoch))
        .map(|(index, _)| index);
    let before = ads.len();

    match mode {
        "count" => {
            let keep = keep.max(1) as usize;
            let mut order: Vec<usize> = (0..ads.len()).collect();
            order.sort_by_key(|&index| Reverse(end_key(&ads[index])));
            let mut drop = vec![true; ads.len()];
            for &index in order.iter().take(keep) {
                drop[index] = false;
            }
            if let Some(index) = protected {
                drop[index] = false;
            }
            let mut index = 0;
            ads.retain(|_| {
                let keep = !drop[index];
                index += 1;
                keep
            });
        }
        "days" => {
            let cutoff = now - Duration::days(days.max(1) as i64);
            let mut index = 0;
            ads.retain(|record| {
                let keep = end_key(record) >= cutoff || Some(index) == protected;
                index += 1;
                keep
            });
        }
        _ => return 0,
    }

    before - ads.len()
}

pub fn summaries(ads: &[AdRecord]) -> Vec<AdSummary> {
    let latest = |record: &AdRecord| {
        ads.iter()
            .filter(|other| same_shop(&other.ad, &record.ad))
            .max_by_key(|other| parse(&other.ad.fetched_at).unwrap_or_else(epoch))
            .map(record_id)
    };
    let mut list: Vec<AdSummary> = ads
        .iter()
        .map(|record| AdSummary {
            id: record_id(record),
            retailer: retailer_of(&record.ad).to_string(),
            label: record.ad.label.clone(),
            store_number: record.ad.store_number.clone(),
            end_date: record.ad.end_date.clone(),
            fetched_at: record.ad.fetched_at.clone(),
            total: record.items.len(),
            bytes: serde_json::to_vec(record)
                .map(|value| value.len() as u64)
                .unwrap_or(0),
            current: latest(record).as_ref() == Some(&record_id(record)),
        })
        .collect();
    list.sort_by_key(|summary| Reverse(parse(&summary.end_date).unwrap_or_else(epoch)));
    list
}

pub fn info(path: &Path, ads: &[AdRecord]) -> AdsInfo {
    AdsInfo {
        count: ads.len(),
        total_bytes: fs::metadata(path).map(|meta| meta.len()).unwrap_or(0),
        file_path: path.display().to_string(),
        ads: summaries(ads),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(store: &str, end: &str, fetched: &str) -> AdRecord {
        AdRecord {
            ad: AdInfo {
                end_date: end.into(),
                store_number: store.into(),
                fetched_at: fetched.into(),
                ..Default::default()
            },
            items: vec![BogoItem::default()],
        }
    }

    fn at(value: &str) -> DateTime<Utc> {
        parse(value).unwrap()
    }

    #[test]
    fn upsert_replaces_the_same_ad_week() {
        let mut ads = vec![record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z")];
        let mut fresh = record("1009", "2026-12-09T23:59:59Z", "2026-12-05T00:00:00Z");
        fresh.items.push(BogoItem::default());
        upsert(&mut ads, fresh);
        assert_eq!(ads.len(), 1);
        assert_eq!(ads[0].items.len(), 2);
    }

    #[test]
    fn upsert_keeps_other_stores_and_weeks() {
        let mut ads = vec![record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z")];
        upsert(&mut ads, record("1009", "2026-12-16T23:59:59Z", "2026-12-11T00:00:00Z"));
        upsert(&mut ads, record("1234", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"));
        assert_eq!(ads.len(), 3);
    }

    #[test]
    fn current_is_the_latest_fetch_for_that_store() {
        let ads = vec![
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
            record("1009", "2026-12-16T23:59:59Z", "2026-12-11T00:00:00Z"),
            record("1234", "2026-12-09T23:59:59Z", "2026-12-20T00:00:00Z"),
        ];
        assert_eq!(
            current(&ads, "publix", "1009").map(record_id).unwrap(),
            "publix|1009|2026-12-16T23:59:59Z"
        );
        assert!(current(&ads, "publix", "5555").is_none());
    }

    #[test]
    fn purge_never_keeps_everything() {
        let mut ads = vec![
            record("1009", "2026-12-02T23:59:59Z", "2026-11-27T00:00:00Z"),
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
        ];
        let removed = purge(&mut ads, "never", 1, 1, at("2026-12-10T00:00:00Z"));
        assert_eq!(removed, 0);
        assert_eq!(ads.len(), 2);
    }

    #[test]
    fn purge_count_keeps_the_newest_ads() {
        let mut ads = vec![
            record("1009", "2026-11-25T23:59:59Z", "2026-11-20T00:00:00Z"),
            record("1009", "2026-12-02T23:59:59Z", "2026-11-27T00:00:00Z"),
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
        ];
        let removed = purge(&mut ads, "count", 2, 0, at("2026-12-10T00:00:00Z"));
        assert_eq!(removed, 1);
        assert_eq!(ads.len(), 2);
        assert!(ads
            .iter()
            .all(|record| record.ad.end_date != "2026-11-25T23:59:59Z"));
    }

    #[test]
    fn purge_count_never_drops_the_current_ad() {
        let mut ads = vec![
            record("1009", "2026-10-01T23:59:59Z", "2026-12-20T00:00:00Z"),
            record("1009", "2026-12-02T23:59:59Z", "2026-11-27T00:00:00Z"),
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
        ];
        let removed = purge(&mut ads, "count", 1, 0, at("2026-12-21T00:00:00Z"));
        assert_eq!(removed, 1);
        assert_eq!(ads.len(), 2);
        assert!(ads
            .iter()
            .any(|record| record.ad.fetched_at == "2026-12-20T00:00:00Z"));
    }

    #[test]
    fn purge_days_removes_only_old_ads() {
        let mut ads = vec![
            record("1009", "2026-10-01T23:59:59Z", "2026-09-26T00:00:00Z"),
            record("1009", "2026-12-02T23:59:59Z", "2026-11-27T00:00:00Z"),
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
        ];
        let removed = purge(&mut ads, "days", 0, 30, at("2026-12-10T00:00:00Z"));
        assert_eq!(removed, 1);
        assert_eq!(ads.len(), 2);
    }

    #[test]
    fn summaries_flag_the_current_ad() {
        let ads = vec![
            record("1009", "2026-12-02T23:59:59Z", "2026-11-27T00:00:00Z"),
            record("1009", "2026-12-09T23:59:59Z", "2026-12-04T00:00:00Z"),
        ];
        let list = summaries(&ads);
        assert_eq!(list.len(), 2);
        assert!(list[0].current);
        assert!(!list[1].current);
    }
}
