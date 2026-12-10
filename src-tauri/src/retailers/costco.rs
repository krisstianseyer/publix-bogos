//! Costco, through Scavio.
//!
//! The monthly member coupon book is the natural feed: one call returns every
//! offer with its item number, the amount off, the final price, the warehouse
//! or online scope and the book's own valid dates. That is a whole month of
//! offers for one request, which is why it is read first.
//!
//! The deals feed is only read when the coupon book cannot carry the list on
//! its own — it came back empty, already expired, or failed. A fetch therefore
//! costs one Scavio call, or two in the thin week between books.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};

use crate::model::BogoItem;
use crate::text::clean;

use super::{
    Ctx, day_label, end_stamp, is_bogo, money, post_json, requires_coupon, rolling_end, rows,
    title_of,
};

const COUPONS: &str = "costco/coupons";
const DEALS: &str = "costco/deals";
/// The retailer label `post_json` puts in its error messages.
const LABEL: &str = "Costco";
/// The id this adapter writes into `BogoItem::retailer`, and its id prefix.
const ID: &str = "costco";

/// Fetch Costco's current member offers.
pub async fn fetch(ctx: &Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    let (roll_start, roll_end, roll_start_label, roll_end_label) = rolling_end();
    let mut items: Vec<BogoItem> = Vec::new();
    let mut failure: Option<String> = None;

    // The coupon book is US only and takes no parameters, so the warehouse is
    // not sent here; the deals feed carries it instead.
    match post_json(ctx.api_key, COUPONS, json!({}), LABEL).await {
        Ok(book) => {
            let data = book.get("data").cloned().unwrap_or(Value::Null);
            let from = clean(field(&data, "valid_from"));
            let to = clean(field(&data, "valid_to"));

            let mut start = end_stamp(&from);
            let mut end = end_stamp(&to);
            let mut start_label = day_label(&from);
            let mut end_label = day_label(&to);
            // A book with unreadable dates still has offers worth showing, so
            // fall back to the rolling week rather than dropping everything.
            if start.is_empty() {
                start = roll_start.clone();
            }
            if end.is_empty() {
                end = roll_end.clone();
            }
            if start_label.is_empty() {
                start_label = roll_start_label.clone();
            }
            if end_label.is_empty() {
                end_label = roll_end_label.clone();
            }

            for row in rows(&book, "coupons") {
                if let Some(item) = coupon_item(row, &start, &end, &start_label, &end_label) {
                    items.push(item);
                }
            }
        }
        Err(error) => failure = Some(error),
    }

    // One extra call at most. The coupon book alone is complete, so the deals
    // feed is only used when the book gave us nothing: between books, after the
    // book expired, or when the call itself failed.
    if items.is_empty() {
        let mut body = json!({ "type": "on_sale", "page_size": 120 });
        let store = ctx.store.trim();
        if !store.is_empty() {
            body["warehouse_id"] = json!(store);
        }
        match post_json(ctx.api_key, DEALS, body, LABEL).await {
            Ok(deals) => {
                // Deal rows carry no validity window, so they get the rolling
                // week, normalised exactly like the coupon book's dates.
                let start = end_stamp(&roll_start);
                let end = end_stamp(&roll_end);
                for row in rows(&deals, "results") {
                    if let Some(item) =
                        deal_item(row, &start, &end, &roll_start_label, &roll_end_label)
                    {
                        items.push(item);
                    }
                }
            }
            Err(error) => {
                // The coupon book's error is the more useful one when both
                // calls failed, e.g. a missing key or spent credits.
                return Err(failure.unwrap_or(error));
            }
        }
    }

    let now = Utc::now();
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| !past_end(&item.end_date, now) && seen.insert(item.id.clone()));
    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    if items.is_empty() {
        if let Some(error) = failure {
            return Err(error);
        }
        return Err("Costco returned no offers for the current coupon book.".to_string());
    }

    Ok(items)
}

/// One coupon book row. `title` and `deal` are required, so a row without them
/// is dropped rather than shown blank.
fn coupon_item(
    row: &Value,
    start: &str,
    end: &str,
    start_label: &str,
    end_label: &str,
) -> Option<BogoItem> {
    let title = title_of(row);
    if title.is_empty() {
        return None;
    }

    let discount = row.get("discount").cloned().unwrap_or(Value::Null);
    let amount = number(&discount, "amount_off");
    let final_price = number(&discount, "final_price");
    let discount_text = clean(field(&discount, "text"));
    let details = clean(field(row, "details"));
    let terms = clean(field(row, "terms"));
    let limits = clean(field(row, "limits"));
    let scope = clean(field(row, "applies_to"));

    let deal = if amount > 0.0 && final_price > 0.0 {
        format!(
            "{} off, now {}",
            money(amount * 100.0),
            money(final_price * 100.0)
        )
    } else if !discount_text.is_empty() {
        discount_text.clone()
    } else if amount > 0.0 {
        format!("{} off", money(amount * 100.0))
    } else if final_price > 0.0 {
        format!("Now {}", money(final_price * 100.0))
    } else {
        return None;
    };

    let mut extra: Vec<String> = Vec::new();
    if !scope.is_empty() {
        extra.push(format!("Applies to {scope}."));
    }
    if !limits.is_empty() {
        extra.push(limits);
    }
    if !terms.is_empty() {
        extra.push(terms);
    }

    let haystack = format!("{title} {discount_text} {details}");
    Some(BogoItem {
        id: format!("{ID}-{}", item_key(row, &title)),
        title: title.clone(),
        deal,
        description: details,
        additional_info: extra.join(" "),
        start_date: start.to_string(),
        end_date: end.to_string(),
        start_label: start_label.to_string(),
        end_label: end_label.to_string(),
        bogo: is_bogo(&haystack),
        // The whole book is member coupons.
        requires_coupon: true,
        retailer: ID.to_string(),
        ..Default::default()
    })
}

/// One row of a deals feed. Those rows carry no validity window, so they are
/// given the rolling week.
fn deal_item(
    row: &Value,
    start: &str,
    end: &str,
    start_label: &str,
    end_label: &str,
) -> Option<BogoItem> {
    let title = title_of(row);
    if title.is_empty() {
        return None;
    }

    let price = number(row, "price");
    let original = number(row, "original_price");
    let deal = if price > 0.0 && original > price {
        format!(
            "{} off, now {}",
            money((original - price) * 100.0),
            money(price * 100.0)
        )
    } else if price > 0.0 {
        format!("Now {}", money(price * 100.0))
    } else {
        return None;
    };

    let brand = clean(field(row, "brand"));
    let image_url = clean(field(row, "image"));
    let categories: Vec<String> = row
        .get("categories")
        .and_then(|value| value.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|value| value.as_str())
                .map(clean)
                .filter(|category| !category.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let haystack = format!("{title} {brand} {deal}");
    Some(BogoItem {
        id: format!("{ID}-{}", item_key(row, &title)),
        title,
        brand,
        deal,
        start_date: start.to_string(),
        end_date: end.to_string(),
        start_label: start_label.to_string(),
        end_label: end_label.to_string(),
        image_url,
        categories,
        bogo: is_bogo(&haystack),
        requires_coupon: requires_coupon(&haystack),
        retailer: ID.to_string(),
        ..Default::default()
    })
}

/// The id an offer is deduplicated on: the shelf item number, then the
/// costco.com product id, then the title.
fn item_key(row: &Value, title: &str) -> String {
    let item_number = clean(field(row, "item_number"));
    if !item_number.is_empty() {
        return item_number;
    }
    let product_id = clean(field(row, "product_id"));
    if !product_id.is_empty() {
        return product_id;
    }
    title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// True when an RFC 3339 end stamp is already behind us.
fn past_end(end: &str, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(end)
        .map(|stamp| stamp.with_timezone(&Utc) < now)
        .unwrap_or(false)
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

/// A JSON number, which is what the money fields are.
fn number(value: &Value, key: &str) -> f64 {
    value
        .get(key)
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0)
}
