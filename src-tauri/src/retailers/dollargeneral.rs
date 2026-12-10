//! Dollar General's on-sale list, through Scavio.
//!
//! One call prices the catalogue at a single store, 24 products per page. The
//! first page is the one the app reads: later pages are the same event ranked
//! lower, and every page costs a credit.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::model::BogoItem;
use crate::text::clean;

/// A JSON number, or a numeric string, as a float.
fn number(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => clean(text)
            .trim_start_matches('$')
            .replace(',', "")
            .parse()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

/// The price line: the sale price with its was-price, or the clearance price.
fn deal_of(price: f64, was: f64) -> String {
    let now = super::money(price * 100.0);
    let before = super::money(was * 100.0);
    if now.is_empty() {
        String::new()
    } else if !before.is_empty() && was > price {
        format!("{now} (was {before})")
    } else {
        format!("{now} clearance")
    }
}

pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    let store = ctx.store.trim();
    if store.is_empty() {
        return Err("Dollar General needs a store number. Set it in Settings.".into());
    }

    let body = super::post_json(
        ctx.api_key,
        "dollargeneral/deals",
        serde_json::json!({ "store_id": store, "type": "on_sale", "page": 1 }),
        "Dollar General",
    )
    .await?;

    // The feed publishes no validity window, so the offers run out the week.
    let (_, end_date, _, end_label) = super::rolling_end();
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<BogoItem> = Vec::new();

    for row in super::rows(&body, "products") {
        let title = super::title_of(row);
        if title.is_empty() {
            continue;
        }
        let id = clean(
            row.get("upc")
                .and_then(|value| value.as_str())
                .unwrap_or(""),
        );
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let deal = deal_of(number(row.get("price")), number(row.get("original_price")));
        if deal.is_empty() {
            continue;
        }
        let on_hand = number(row.get("available_quantity"));
        let text = format!("{title} {deal}");
        items.push(BogoItem {
            id,
            bogo: super::is_bogo(&deal) || super::is_bogo(&title),
            requires_coupon: super::requires_coupon(&text),
            title: title.clone(),
            deal: deal.clone(),
            additional_info: if on_hand > 0.0 {
                format!("{on_hand:.0} on hand at this store")
            } else {
                String::new()
            },
            end_date: end_date.clone(),
            end_label: end_label.clone(),
            retailer: "dollargeneral".into(),
            ..Default::default()
        });
    }

    // Rows are stamped to the end of the running week: anything already past
    // that stamp is dropped rather than shown as a live offer.
    items.retain(|item| {
        DateTime::parse_from_rfc3339(&item.end_date)
            .map(|end| end >= Utc::now())
            .unwrap_or(true)
    });

    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(items)
}
