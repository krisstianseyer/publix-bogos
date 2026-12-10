//! ALDI: a keyword retailer.
//!
//! ALDI publishes no deals feed and no promotion text (see `mod.rs`), so an
//! offer only shows up on a search row: `on_sale` is true, `was_price` sits
//! above `price`, and `discount_label` names the markdown when there is one.
//! Each watchlist term is searched at the saved store, or at the store nearest
//! the saved ZIP, and every row without the sale flag is dropped.

use std::collections::HashSet;

use serde_json::{json, Map, Value};

use super::Ctx;
use crate::model::BogoItem;
use crate::text::clean;

/// How many watchlist terms one check searches; every term costs a request.
const MAX_TERMS: usize = 3;
/// Rows asked for per term. ALDI search accepts 1-60.
const ROW_COUNT: u32 = 30;

pub async fn fetch(ctx: &Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    if ctx.terms.is_empty() {
        return Ok(Vec::new());
    }

    let (_, end_date, _, _) = super::rolling_end();
    let store = ctx.store.trim();
    let zip = ctx.zip.trim();

    let mut items: Vec<BogoItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for term in ctx.terms.iter().take(MAX_TERMS) {
        let term = term.trim();
        if term.is_empty() {
            continue;
        }

        let mut body = Map::new();
        body.insert("query".into(), json!(term));
        body.insert("limit".into(), json!(ROW_COUNT));
        // Exactly one of the two: a store id prices that store, while a ZIP only
        // picks the nearest one, so sending both would just override the ZIP.
        if !store.is_empty() {
            body.insert("store_id".into(), json!(store));
        } else if !zip.is_empty() {
            body.insert("zip".into(), json!(zip));
        }

        let page =
            super::post_json(ctx.api_key, "aldi/search", Value::Object(body), "ALDI").await?;

        for row in super::rows(&page, "products") {
            // Without the sale flag a row is just a product that happened to
            // match the search; ALDI gives no promotion text to fall back on.
            if !on_sale(row) {
                continue;
            }

            let title = super::title_of(row);
            if title.is_empty() {
                continue;
            }

            let id = clean(super::first_text(&[
                row.get("product_id").and_then(|v| v.as_str()),
                row.get("url").and_then(|v| v.as_str()),
            ]));
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }

            let deal = deal_of(row);
            let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
            let requires_coupon = super::requires_coupon(&deal) || super::requires_coupon(&title);

            items.push(BogoItem {
                id,
                title,
                deal,
                end_date: end_date.clone(),
                requires_coupon,
                bogo,
                retailer: "aldi".into(),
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

/// The offer text: ALDI's own `discount_label` when it publishes one, else the
/// price drop itself. A marked-down row must never end up with empty deal text.
fn deal_of(row: &Value) -> String {
    let label = clean(text(row, "discount_label"));
    if !label.is_empty() {
        return label;
    }

    // ALDI prices are in dollars, while the app formats cents.
    let price = super::money(number(row, "price") * 100.0);
    let was = super::money(number(row, "was_price") * 100.0);
    match (price.is_empty(), was.is_empty()) {
        (false, false) => format!("Now {price}, was {was}"),
        (false, true) => format!("Now {price}"),
        _ => "On sale".to_string(),
    }
}

/// True when the row carries the sale flag, as a JSON flag or its text form.
fn on_sale(row: &Value) -> bool {
    match row.get("on_sale") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => {
            let text = text.trim().to_lowercase();
            text == "true" || text == "1"
        }
        _ => false,
    }
}

/// A string field, or an empty string.
fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    match row.get(key) {
        Some(Value::String(value)) => value.as_str(),
        _ => "",
    }
}

/// A numeric field, accepting a numeric string or "$4.00".
fn number(row: &Value, key: &str) -> f64 {
    match row.get(key) {
        Some(Value::Number(value)) => value.as_f64().unwrap_or(0.0),
        Some(Value::String(value)) => value
            .trim()
            .trim_start_matches('$')
            .replace(',', "")
            .parse()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}
