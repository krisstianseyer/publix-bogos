//! PetSmart's Sale section, through Scavio.
//!
//! One call returns up to 40 products from the Sale section, in the same shape
//! as search, with the current sale events alongside. Higher pages are the same
//! sale ranked lower and every call costs a credit, so the first page is the one
//! the app reads.
//!
//! The Sale section is not only markdowns: it also lists points and Autoship
//! promotions at full price, which carry `on_sale: false` and no higher
//! `original_price`. Those rows are dropped, so every item left is a real price
//! cut.

use std::collections::HashSet;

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

/// True when PetSmart flags the row as reduced and the was-price backs it up.
fn marked_down(row: &Value) -> bool {
    let on_sale = row
        .get("on_sale")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let price = number(row.get("price"));
    let was = number(row.get("original_price"));
    on_sale && price > 0.0 && was > price
}

pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    let store = ctx.store.trim();
    // The store is optional: without one the national prices are read.
    let mut body = serde_json::json!({ "limit": 40 });
    if !store.is_empty() {
        body["store_id"] = Value::String(store.to_string());
    }

    let answer = super::post_json(ctx.api_key, "petsmart/deals", body, "PetSmart").await?;

    // The Sale section publishes no validity window per product, so the offers
    // run out the week.
    let (_, end_date, _, end_label) = super::rolling_end();
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<BogoItem> = Vec::new();

    for row in super::rows(&answer, "products") {
        // Points and Autoship promos sit at full price: skip them.
        if !marked_down(row) {
            continue;
        }
        let title = super::title_of(row);
        if title.is_empty() {
            continue;
        }
        let sku = clean(
            row.get("sku")
                .and_then(|value| value.as_str())
                .unwrap_or(""),
        );
        let id = if sku.is_empty() {
            format!("petsmart:{}", title.to_lowercase())
        } else {
            sku
        };
        if !seen.insert(id.clone()) {
            continue;
        }

        let now = super::money(number(row.get("price")) * 100.0);
        let was = super::money(number(row.get("original_price")) * 100.0);
        if now.is_empty() || was.is_empty() {
            continue;
        }
        let deal = format!("{now}, was {was}");
        let text = format!("{title} {deal}");
        let in_stock = row
            .get("in_stock_at_store")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);

        items.push(BogoItem {
            id,
            bogo: super::is_bogo(&deal) || super::is_bogo(&title),
            requires_coupon: super::requires_coupon(&text),
            title,
            deal,
            additional_info: if in_stock {
                "In stock at this store".into()
            } else {
                String::new()
            },
            end_date: end_date.clone(),
            end_label: end_label.clone(),
            retailer: "petsmart".into(),
            ..Default::default()
        });
    }

    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(items)
}
