//! Walmart: a keyword retailer.
//!
//! Walmart publishes no deals feed (see `mod.rs`), so an offer only shows up on
//! a search row: `price` against the struck-through `price_strikethrough` it
//! replaced. Each watchlist term is searched, the rows without a real price cut
//! are dropped, and the rest are normalized like every other adapter.
//!
//! The search response documents no rollback flag, so the deal text is the
//! price pair alone.

use std::collections::HashSet;

use serde_json::json;

use super::Ctx;
use crate::model::BogoItem;
use crate::text::clean;

/// How many watchlist terms one check searches; every term costs a request.
const MAX_TERMS: usize = 3;

pub async fn fetch(ctx: &Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    if ctx.terms.is_empty() {
        return Ok(Vec::new());
    }

    let (start_date, end_date, start_label, end_label) = super::rolling_end();
    let store = ctx.store.trim();
    let zip = ctx.zip.trim();

    let mut items: Vec<BogoItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for term in ctx.terms.iter().take(MAX_TERMS) {
        let term = term.trim();
        if term.is_empty() {
            continue;
        }

        let mut body = json!({ "query": term });
        // The docs require the store and its ZIP together, so neither is sent
        // unless the user saved both; without them Walmart prices online.
        if let Some(object) = body.as_object_mut() {
            if !store.is_empty() && !zip.is_empty() {
                object.insert("store_id".into(), json!(store));
                object.insert("delivery_zip".into(), json!(zip));
            }
        }

        let page = super::post_json(ctx.api_key, "walmart/search", body, "Walmart").await?;

        for row in super::rows(&page, "products") {
            // A row is only an ad when a struck-through price still sits above
            // the current one; without both there is no markdown to show.
            let (Some(price), Some(was)) = (
                dollars(row.get("price")),
                dollars(row.get("price_strikethrough")),
            ) else {
                continue;
            };
            if was <= price {
                continue;
            }

            let id = clean(row.get("id").and_then(|v| v.as_str()).unwrap_or(""));
            if id.is_empty() {
                continue;
            }

            let title = super::title_of(row);
            if title.is_empty() {
                continue;
            }

            if !seen.insert(id.clone()) {
                continue;
            }

            let deal = format!(
                "Now {}, was {}",
                super::money(price * 100.0),
                super::money(was * 100.0)
            );

            let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
            let requires_coupon = super::requires_coupon(&deal) || super::requires_coupon(&title);

            items.push(BogoItem {
                id,
                title,
                deal,
                start_date: start_date.clone(),
                end_date: end_date.clone(),
                start_label: start_label.clone(),
                end_label: end_label.clone(),
                requires_coupon,
                bogo,
                retailer: "walmart".into(),
                ..Default::default()
            });
        }
    }

    // BOGO first, then title A→Z, so the list reads like the other retailers'.
    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(items)
}

/// A documented dollar amount, whether sent as a number or as a string.
/// `None` for an absent, empty or non-positive value.
fn dollars(value: Option<&serde_json::Value>) -> Option<f64> {
    let amount = match value? {
        serde_json::Value::Number(number) => number.as_f64()?,
        serde_json::Value::String(text) => text
            .trim()
            .trim_start_matches('$')
            .trim()
            .parse::<f64>()
            .ok()?,
        _ => return None,
    };
    if amount > 0.0 {
        Some(amount)
    } else {
        None
    }
}
