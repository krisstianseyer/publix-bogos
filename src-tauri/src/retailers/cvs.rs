//! CVS: a keyword retailer.
//!
//! CVS publishes no deals feed (see `mod.rs`), so an offer only shows up on a
//! search row: a `promotion` string ("Buy 1 Get 1 50% off"), or a manufacturer
//! coupon / ExtraBucks entry. Each watchlist term is searched, the rows without
//! any offer are dropped, and the rest are normalized like every other adapter.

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

    let mut items: Vec<BogoItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for term in ctx.terms.iter().take(MAX_TERMS) {
        let term = term.trim();
        if term.is_empty() {
            continue;
        }

        let mut body = json!({ "query": term, "limit": 20 });
        if let Some(object) = body.as_object_mut() {
            if !store.is_empty() {
                object.insert("store_id".into(), json!(store));
            }
        }

        let page = super::post_json(ctx.api_key, "cvs/search", body, "CVS").await?;

        for row in super::rows(&page, "products") {
            let id = clean(super::first_text(&[
                row.get("product_id").and_then(|v| v.as_str()),
                row.get("sku_id").and_then(|v| v.as_str()),
            ]));
            if id.is_empty() {
                continue;
            }

            // A row is only an ad when it carries an offer; without one it is
            // just a product that happened to match the search.
            let Some(deal) = offer_of(row) else {
                continue;
            };

            let title = super::title_of(row);
            if title.is_empty() {
                continue;
            }

            if !seen.insert(id.clone()) {
                continue;
            }

            let image_url = clean(row.get("image").and_then(|v| v.as_str()).unwrap_or(""));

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
                image_url,
                requires_coupon,
                bogo,
                retailer: "cvs".into(),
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

/// The offer text on one search row: the promotion, else the first coupon's
/// description and value. `None` when the row carries neither.
fn offer_of(row: &serde_json::Value) -> Option<String> {
    let promotion = clean(super::first_text(&[
        row.get("promotion").and_then(|v| v.as_str()),
        row.get("promo").and_then(|v| v.as_str()),
    ]));
    if !promotion.is_empty() {
        return Some(promotion);
    }

    let coupon = row
        .get("coupons")
        .and_then(|v| v.as_array())
        .and_then(|list| list.first())?;

    let description = clean(
        coupon
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    );
    let value = coupon_value(coupon);

    let text = match (description.is_empty(), value.is_empty()) {
        (false, false) => format!("{description} · {value}"),
        (false, true) => description,
        (true, false) => value,
        (true, true) => String::new(),
    };

    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// A coupon's value as text: usually "$3.00" or "20% off" already, and a bare
/// number otherwise, which CVS prices in dollars.
fn coupon_value(coupon: &serde_json::Value) -> String {
    match coupon.get("value") {
        Some(serde_json::Value::String(text)) => clean(text),
        Some(serde_json::Value::Number(number)) => match number.as_f64() {
            Some(dollars) if dollars > 0.0 => format!("${dollars:.2}"),
            _ => String::new(),
        },
        _ => String::new(),
    }
}
