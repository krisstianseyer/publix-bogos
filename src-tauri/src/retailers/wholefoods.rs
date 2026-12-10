//! Whole Foods Market, through Scavio's deals endpoint.
//!
//! `POST /api/v1/wholefoods/deals` returns every product on sale at one store
//! in `data.products`. Each row carries the store's regular, sale and Prime
//! member price in dollars, the multi-buy quantities, the sale window, the
//! ASIN, brand and image. The store id is a 5-digit Whole Foods store number
//! and the endpoint has a default, but the app asks for it because prices are
//! set per store.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};

use crate::model::BogoItem;

/// Every item on sale at one Whole Foods store.
pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    let store = ctx.store.trim();
    if store.is_empty() {
        return Err("Whole Foods needs a store id. Set it in Settings.".to_string());
    }

    let body = super::post_json(
        ctx.api_key,
        "wholefoods/deals",
        serde_json::json!({ "store_id": store, "limit": 60 }),
        "Whole Foods",
    )
    .await?;

    let mut items: Vec<BogoItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for row in super::rows(&body, "products") {
        let title = super::title_of(row);
        if title.is_empty() {
            continue;
        }

        let id = id_of(row);
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }

        let end_raw = text(row, "sale_end_date");
        if expired(&end_raw) {
            continue;
        }

        let start_raw = text(row, "sale_start_date");
        let mut start_date = start_stamp(&start_raw);
        let mut start_label = super::day_label(&start_raw);
        let mut end_date = super::end_stamp(&end_raw);
        let mut end_label = super::day_label(&end_raw);
        // A deal with no printed window is given the usual rolling week.
        if end_date.is_empty() {
            let (roll_start, roll_end, roll_start_label, roll_end_label) = super::rolling_end();
            if start_date.is_empty() {
                start_date = roll_start;
                start_label = roll_start_label;
            }
            end_date = roll_end;
            end_label = roll_end_label;
        }

        let brand = text(row, "brand");
        let deal = deal_of(row);
        let haystack = [title.as_str(), brand.as_str(), deal.as_str()].join(" ");
        let bogo = super::is_bogo(&haystack);
        let requires_coupon = super::requires_coupon(&haystack);

        items.push(BogoItem {
            id,
            title,
            brand,
            deal,
            start_date,
            end_date,
            start_label,
            end_label,
            image_url: text(row, "image"),
            bogo,
            requires_coupon,
            retailer: "wholefoods".into(),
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

/// The row's stable id: ASIN first, then the slug or URL the row also carries.
fn id_of(row: &serde_json::Value) -> String {
    let id = super::first_text(&[
        row.get("asin").and_then(|value| value.as_str()),
        row.get("slug").and_then(|value| value.as_str()),
        row.get("url").and_then(|value| value.as_str()),
        row.get("name").and_then(|value| value.as_str()),
    ]);
    crate::text::clean(id)
}

/// One text field, cleaned.
fn text(row: &serde_json::Value, key: &str) -> String {
    crate::text::clean(row.get(key).and_then(|value| value.as_str()).unwrap_or(""))
}

/// A price in cents. The endpoint prints dollars (`7.29`), and an absent shelf
/// price arrives as null, so both number and numeric string are accepted.
fn price(row: &serde_json::Value, key: &str) -> Option<f64> {
    let value = row.get(key)?;
    let dollars = match value {
        serde_json::Value::Number(number) => number.as_f64()?,
        serde_json::Value::String(text) => text.trim().trim_start_matches('$').parse().ok()?,
        _ => return None,
    };
    if dollars.is_finite() && dollars > 0.0 {
        Some((dollars * 100.0).round())
    } else {
        None
    }
}

/// A multi-buy quantity, defaulting to one.
fn quantity(row: &serde_json::Value, key: &str) -> u64 {
    row.get(key)
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_f64().map(|number| number.max(0.0) as u64))
        })
        .filter(|quantity| *quantity > 1)
        .unwrap_or(1)
}

/// "3 for $12.23", "$5.69" or "$3.99/lb".
fn price_text(cents: f64, quantity: u64, unit: &str) -> String {
    if quantity > 1 {
        format!("{quantity} for {}", super::money(cents))
    } else {
        with_unit(super::money(cents), unit)
    }
}

/// The regular price, shown per item when the sale is a multi-buy.
fn regular_text(cents: f64, quantity: u64, unit: &str) -> String {
    if quantity > 1 {
        format!("{} each", super::money(cents))
    } else {
        with_unit(super::money(cents), unit)
    }
}

fn with_unit(price: String, unit: &str) -> String {
    if price.is_empty() || unit.is_empty() {
        price
    } else {
        format!("{price}/{unit}")
    }
}

/// "Save $1.60: $7.29 → $5.69", "Prime $3.32/lb", or "On sale" as a floor.
fn deal_of(row: &serde_json::Value) -> String {
    let regular = price(row, "regular_price");
    let sale = price(row, "sale_price");
    let prime = price(row, "prime_price");
    let unit = text(row, "price_unit");
    let sale_quantity = quantity(row, "sale_quantity");
    let prime_quantity = quantity(row, "prime_quantity");

    let mut parts: Vec<String> = Vec::new();

    if let (Some(regular), Some(sale)) = (regular, sale) {
        let full = regular * sale_quantity as f64;
        if sale < full {
            let saving = super::money(full - sale);
            let regular_price = regular_text(regular, sale_quantity, &unit);
            let sale_price = price_text(sale, sale_quantity, &unit);
            if saving.is_empty() {
                parts.push(format!("{regular_price} → {sale_price}"));
            } else {
                parts.push(format!("Save {saving}: {regular_price} → {sale_price}"));
            }
        } else {
            parts.push(price_text(sale, sale_quantity, &unit));
        }
    } else if let Some(sale) = sale {
        parts.push(price_text(sale, sale_quantity, &unit));
    }

    if let Some(prime) = prime {
        let cheaper = match sale.or(regular) {
            Some(reference) => prime < reference,
            None => true,
        };
        if cheaper {
            parts.push(if prime_quantity > 1 {
                format!("Prime {prime_quantity} for {}", super::money(prime))
            } else {
                format!("Prime {}", with_unit(super::money(prime), &unit))
            });
        }
    }

    if parts.is_empty() {
        return match regular {
            Some(regular) => with_unit(super::money(regular), &unit),
            None => "On sale".to_string(),
        };
    }

    parts.join(" · ")
}

/// True when the printed sale window has already closed.
fn expired(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    if let Ok(stamp) = DateTime::parse_from_rfc3339(value) {
        return stamp.with_timezone(&Utc) < Utc::now();
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return date < Utc::now().date_naive();
    }
    false
}

/// A start-of-day stamp for a date, or the RFC 3339 stamp as is.
fn start_stamp(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return format!("{}T00:00:00Z", date.format("%Y-%m-%d"));
    }
    if let Ok(stamp) = DateTime::parse_from_rfc3339(value) {
        return stamp.with_timezone(&Utc).to_rfc3339();
    }
    String::new()
}
