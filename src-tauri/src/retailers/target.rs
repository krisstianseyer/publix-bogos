//! Target, read out of its search rows.
//!
//! Target publishes no deals, coupon or flyer feed, so there is no list of
//! offers to walk. Instead the watchlist is searched, and each returned product
//! carries what the app needs: `on_sale`, `save_amount`, `save_percent`,
//! `regular_price` and the `promotions` array. Only rows that are really
//! discounted are kept, one promotion message or markdown per item.

use serde_json::{json, Map, Value};

use crate::model::BogoItem;

/// Watchlist terms searched in one check; each term costs a Scavio credit.
const TERM_LIMIT: usize = 3;
/// Rows asked for per term. Target search accepts 1-28.
const ROW_COUNT: u32 = 24;

/// Fetch Target's current offers for the saved watchlist.
pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<crate::model::BogoItem>, String> {
    if ctx.terms.is_empty() {
        return Ok(Vec::new());
    }

    let mut items: Vec<BogoItem> = Vec::new();
    let mut last_error: Option<String> = None;

    for term in ctx.terms.iter().take(TERM_LIMIT) {
        let mut body = Map::new();
        body.insert("keyword".to_string(), json!(term));
        body.insert("count".to_string(), json!(ROW_COUNT));
        // Prices only differ per store when the user saved one; without a
        // store Target falls back to the online default.
        if !ctx.store.is_empty() {
            body.insert("store_id".to_string(), json!(ctx.store));
        }

        let response =
            match super::post_json(ctx.api_key, "target/search", Value::Object(body), "Target")
                .await
            {
                Ok(response) => response,
                Err(error) => {
                    last_error = Some(error);
                    continue;
                }
            };

        for row in super::rows(&response, "products") {
            let Some(item) = item_of(row) else {
                continue;
            };
            if items.iter().any(|existing| existing.id == item.id) {
                continue;
            }
            items.push(item);
        }
    }

    // Every term failed: report the first reason instead of an empty ad.
    if items.is_empty() {
        if let Some(error) = last_error {
            return Err(error);
        }
    }

    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(items)
}

/// One search row as an item, or `None` when it is not an offer.
fn item_of(row: &Value) -> Option<BogoItem> {
    if !discounted(row) {
        return None;
    }

    let title = super::title_of(row);
    if title.is_empty() {
        return None;
    }

    let id = id_of(row, &title);
    if id.is_empty() {
        return None;
    }

    let deal = deal_of(row);
    if deal.is_empty() {
        return None;
    }

    let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
    let coupon = super::requires_coupon(&deal) || super::requires_coupon(&title);
    let (start_date, end_date, start_label, end_label) = super::rolling_end();

    Some(BogoItem {
        id,
        title,
        brand: crate::text::clean(text(row, "brand")),
        deal,
        description: crate::text::clean(text(row, "description")),
        start_date,
        end_date,
        start_label,
        end_label,
        image_url: crate::text::clean(text(row, "image")),
        requires_coupon: coupon,
        bogo,
        retailer: "target".into(),
        ..Default::default()
    })
}

/// True when the row is on sale, promoted, or carries a real markdown.
fn discounted(row: &Value) -> bool {
    truthy(row.get("on_sale")) || !promotions(row).is_empty() || number(row, "save_amount") > 0.0
}

/// The row's promotions, usually Target Circle offers.
fn promotions(row: &Value) -> &[Value] {
    row.get("promotions")
        .and_then(Value::as_array)
        .map(|list| list.as_slice())
        .unwrap_or(&[])
}

/// The offer text: the first promotion message, else the markdown.
fn deal_of(row: &Value) -> String {
    if let Some(promotion) = promotions(row).first() {
        let message = crate::text::clean(text(promotion, "message"));
        if !message.is_empty() {
            let lower = message.to_lowercase();
            let circle = truthy(promotion.get("circle_offer")) || lower.contains("circle");
            if circle && !lower.contains("circle") {
                return format!("Target Circle offer: {message}");
            }
            return message;
        }
    }

    let amount = super::money(number(row, "save_amount") * 100.0);
    let regular = super::money(number(row, "regular_price") * 100.0);
    if !amount.is_empty() && !regular.is_empty() {
        return format!("Save {amount}, was {regular}");
    }
    if !amount.is_empty() {
        return format!("Save {amount}");
    }

    let percent = number(row, "save_percent");
    if percent > 0.0 {
        return format!("Save {:.0}%", percent);
    }

    // A discounted row always needs deal text, even when Target publishes none.
    if discounted(row) {
        return "On sale".to_string();
    }

    String::new()
}

/// A stable id for the item: the TCIN, else the URL, else the title.
fn id_of(row: &Value, title: &str) -> String {
    let tcin = value_text(row, "tcin");
    if !tcin.is_empty() {
        return tcin;
    }
    let url = value_text(row, "url");
    if !url.is_empty() {
        return url;
    }
    title.trim().to_lowercase().replace(' ', "-")
}

/// A string field, or an empty string.
fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    match row.get(key) {
        Some(Value::String(value)) => value.as_str(),
        _ => "",
    }
}

/// A string field as an owned string, so numeric TCINs still work.
fn value_text(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(value)) => value.trim().to_string(),
        Some(Value::Number(value)) => value.to_string(),
        _ => String::new(),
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

/// True for `true`, a non-empty string, or a positive number.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => !text.trim().is_empty() && text.trim() != "false",
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) > 0.0,
        _ => false,
    }
}
