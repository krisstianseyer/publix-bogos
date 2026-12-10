//! Optional weekly-ad source: the Scavio Publix API.
//!
//! Compared with Publix's own feed this costs one Scavio credit per call, but
//! returns parsed deal types and prices. The app only uses it when a key is set
//! in Settings; otherwise it reads Publix directly (see `api.rs`).

use std::collections::HashSet;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::Deserialize;

use crate::api::{is_bogo, requires_coupon};
use crate::model::BogoItem;
use crate::text;

const ENDPOINT: &str = "https://api.scavio.dev/api/v1/publix/weekly-ad";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    data: Data,
}

#[derive(Debug, Deserialize, Default)]
struct Data {
    #[serde(default)]
    ad: Ad,
    #[serde(default)]
    items: Vec<RawItem>,
}

#[derive(Debug, Deserialize, Default)]
struct Ad {
    #[serde(default)]
    start_date: String,
    #[serde(default)]
    end_date: String,
}

#[derive(Debug, Deserialize, Default)]
struct RawItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    brand: Option<String>,
    #[serde(default)]
    department: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    savings_text: Option<String>,
    #[serde(default)]
    additional_savings: Option<String>,
    #[serde(default)]
    save_up_to: Option<String>,
    #[serde(default)]
    deal_type: Option<String>,
    #[serde(default)]
    fine_print: Option<String>,
    #[serde(default)]
    promotion: Option<String>,
    #[serde(default)]
    valid_from: Option<String>,
    #[serde(default)]
    valid_to: Option<String>,
    #[serde(default)]
    image: Option<String>,
}

fn parse_day(value: &str) -> Option<NaiveDate> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .or_else(|| DateTime::parse_from_rfc3339(value).ok().map(|d| d.date_naive()))
}

fn stamp(date: NaiveDate, end: bool) -> String {
    if end {
        format!("{}T23:59:59Z", date.format("%Y-%m-%d"))
    } else {
        format!("{}T00:00:00Z", date.format("%Y-%m-%d"))
    }
}

fn day_label(date: NaiveDate) -> String {
    format!("{}/{}", date.month(), date.day())
}

fn is_bogo_type(deal_type: Option<&str>) -> bool {
    deal_type
        .map(|kind| {
            let kind = kind.to_ascii_lowercase();
            kind == "bogo" || kind == "b1g1" || kind.contains("bogo")
        })
        .unwrap_or(false)
}

fn to_item(raw: &RawItem, ad_start: Option<NaiveDate>, ad_end: Option<NaiveDate>) -> Option<BogoItem> {
    let title = text::clean(raw.title.as_deref().unwrap_or_default());
    if title.is_empty() {
        return None;
    }
    let start = parse_day(raw.valid_from.as_deref().unwrap_or_default()).or(ad_start)?;
    let end = parse_day(raw.valid_to.as_deref().unwrap_or_default()).or(ad_end)?;
    let deal = text::clean(raw.savings_text.as_deref().unwrap_or_default());
    let bogo = is_bogo(&deal) || is_bogo(&title) || is_bogo_type(raw.deal_type.as_deref());
    let additional = raw
        .save_up_to
        .clone()
        .or_else(|| raw.fine_print.clone())
        .or_else(|| raw.additional_savings.clone())
        .unwrap_or_default();
    let promotion = raw.promotion.clone().unwrap_or_default();

    Some(BogoItem {
        id: if raw.id.is_empty() {
            format!("{}|{}", title, stamp(end, true))
        } else {
            raw.id.clone()
        },
        brand: text::clean(raw.brand.as_deref().unwrap_or_default()),
        deal: deal.clone(),
        description: text::clean(raw.description.as_deref().unwrap_or_default()),
        additional_info: text::clean(&additional),
        start_date: stamp(start, false),
        end_date: stamp(end, true),
        start_label: day_label(start),
        end_label: day_label(end),
        image_url: raw.image.clone().unwrap_or_default(),
        department: text::clean(raw.department.as_deref().unwrap_or_default()),
        categories: raw.categories.clone(),
        sneak_peek: promotion.to_ascii_lowercase().contains("sneak"),
        requires_coupon: requires_coupon(&deal),
        bogo,
        retailer: "publix".into(),
        title,
    })
}

fn map_items(data: Data) -> Vec<BogoItem> {
    let ad_start = parse_day(&data.ad.start_date);
    let ad_end = parse_day(&data.ad.end_date);
    let now = Utc::now();
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<BogoItem> = Vec::new();

    for raw in &data.items {
        let Some(item) = to_item(raw, ad_start, ad_end) else {
            continue;
        };
        match DateTime::parse_from_rfc3339(&item.end_date) {
            Ok(end) if end.with_timezone(&Utc) < now - chrono::Duration::hours(12) => continue,
            Ok(_) => {}
            Err(_) => continue,
        }
        let key = format!(
            "{}|{}|{}",
            item.title.to_lowercase(),
            item.deal.to_lowercase(),
            item.end_date
        );
        if !seen.insert(key) {
            continue;
        }
        items.push(item);
    }

    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    items
}

/// Fetch one store's current weekly ad through Scavio.
pub async fn fetch_weekly_ad(api_key: &str, store: &str) -> Result<Vec<BogoItem>, String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err("No Scavio API key is saved.".into());
    }
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))?;

    let response = client
        .post(ENDPOINT)
        .bearer_auth(api_key)
        .header("accept", "application/json")
        .json(&serde_json::json!({ "store_id": store }))
        .send()
        .await
        .map_err(|e| format!("Could not reach Scavio: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => "Scavio rejected the API key. Check it in Settings.".to_string(),
            402 => "Scavio credits are used up. Top up, or clear the key to read Publix directly."
                .to_string(),
            429 => "Scavio is rate limiting this app. The next check will try again.".to_string(),
            _ => {
                let body = response.text().await.unwrap_or_default();
                let snippet: String = body.chars().take(160).collect();
                format!("Scavio returned HTTP {status}. {snippet}")
            }
        });
    }

    let envelope: Envelope = response
        .json()
        .await
        .map_err(|e| format!("Unexpected response from Scavio: {e}"))?;
    let items = map_items(envelope.data);
    if items.is_empty() {
        return Err(format!(
            "Scavio returned no ad items for store {store}. Check the store number in Settings."
        ));
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{
      "data": {
        "store": { "id": 886, "name": "The Paramount on Lake Eola" },
        "ad": { "start_date": "2026-12-10", "end_date": "2026-12-16" },
        "total": 3,
        "items": [
          {
            "id": "a714b82e-d20e-4d89-a4db-e05d8f69b06b",
            "title": "Butterball Ground Turkey",
            "description": "93% Lean, 16-oz tray",
            "brand": "Butterball",
            "department": "Meat",
            "categories": ["meat"],
            "savings_text": "2 for $9.00",
            "save_up_to": "Save Up To $6.50 on 2",
            "deal_type": "multi",
            "valid_from": "2026-12-10",
            "valid_to": "2026-12-16",
            "image": "https://images.publixcdn.com/pct/images/products/275000/276852-600x600-A.jpg"
          },
          {
            "id": "087ed7db-930c-4a49-bf50-78e6898271a1",
            "title": "La Banderita Flour Tortillas",
            "description": "Soft Taco, 10-ct. 16-oz bag",
            "brand": "La Banderita",
            "department": null,
            "categories": ["grocery", "bread"],
            "savings_text": "Buy 1 Get 1 FREE",
            "save_up_to": null,
            "deal_type": "bogo",
            "valid_from": "2026-12-10",
            "valid_to": "2026-12-16",
            "image": "https://images.publixcdn.com/x.jpg"
          },
          {
            "id": "11111111-1111-1111-1111-111111111111",
            "title": "Chips &amp; Salsa",
            "brand": "Test",
            "department": "Snacks",
            "categories": [],
            "savings_text": "Buy Any 1 Get 1 Free WITH MFR DIGITAL COUPON",
            "deal_type": "bogo",
            "promotion": "Weekly Ad",
            "valid_to": "2026-12-16",
            "image": ""
          }
        ]
      }
    }"#;

    fn items() -> Vec<BogoItem> {
        let envelope: Envelope = serde_json::from_str(BODY).unwrap();
        map_items(envelope.data)
    }

    #[test]
    fn bogo_deals_sort_first() {
        let items = items();
        assert_eq!(items.len(), 3);
        assert!(items[0].bogo && items[1].bogo);
        assert!(!items[2].bogo);
    }

    #[test]
    fn maps_dates_and_labels() {
        let items = items();
        let bogo = &items[0];
        assert_eq!(bogo.end_date, "2026-12-16T23:59:59Z");
        assert_eq!(bogo.end_label, "12/16");
        // A missing valid_from falls back to the ad start date.
        assert_eq!(bogo.start_date, "2026-12-10T00:00:00Z");
        assert_eq!(bogo.start_label, "12/10");
    }

    #[test]
    fn keeps_deal_details() {
        let items = items();
        let multi = items.iter().find(|i| i.title.contains("Turkey")).unwrap();
        assert_eq!(multi.deal, "2 for $9.00");
        assert_eq!(multi.additional_info, "Save Up To $6.50 on 2");
        let coupon = items.iter().find(|i| i.title.contains("Chips")).unwrap();
        assert!(coupon.requires_coupon);
        assert_eq!(coupon.title, "Chips & Salsa");
    }

    #[test]
    fn drops_expired_items() {
        let body = r#"{"data":{"ad":{"start_date":"2020-01-01","end_date":"2020-01-07"},
            "items":[{"id":"x","title":"Old","savings_text":"Buy 1 Get 1 FREE",
            "valid_from":"2020-01-01","valid_to":"2020-01-07"}]}}"#;
        let envelope: Envelope = serde_json::from_str(body).unwrap();
        assert!(map_items(envelope.data).is_empty());
    }
}
