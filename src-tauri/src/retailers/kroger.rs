//! Kroger weekly digital deals, through Scavio.
//!
//! One call returns this week's deals list (`deals_week`) and up to 24 deal
//! products in the search-row shape. Only page 1 is served, so there is no
//! paging loop. Rows carry no promotion headline: a store promotion shows up as
//! a `promo_price` against the shelf `price` (with its own `promo_ends_at`), a
//! multi-buy as `nfor`/`nfor_price`, and a digital-coupon deal as the shelf
//! price alone. The deal text is built from those so the cards have a headline.

use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::model::BogoItem;

const RETAILER: &str = "kroger";
const PATH: &str = "kroger/deals";

/// Fetch Kroger's weekly digital deals.
pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<crate::model::BogoItem>, String> {
    let body = super::post_json(
        ctx.api_key,
        PATH,
        serde_json::json!({ "banner": "kroger", "page": 1 }),
        "Kroger",
    )
    .await?;

    // The end date most deal items share; a row's own promo end is preferred.
    let week_ends_at = body
        .get("data")
        .and_then(|data| data.get("deals_week"))
        .and_then(|week| week.get("ends_at"))
        .and_then(|value| value.as_str())
        .unwrap_or_default();

    let now = Utc::now();
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<BogoItem> = Vec::new();

    for row in super::rows(&body, "products") {
        let title = super::title_of(row);
        if title.is_empty() {
            continue;
        }

        let promo_ends_at = row
            .get("promo_ends_at")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let end_date = super::end_stamp(super::first_text(&[
            Some(promo_ends_at),
            Some(week_ends_at),
        ]));
        if end_date.is_empty() {
            // No validity window means no card; the deals week always has one.
            continue;
        }
        if let Ok(end) = DateTime::parse_from_rfc3339(&end_date) {
            if end.with_timezone(&Utc) <= now {
                continue;
            }
        }

        let upc = field(row, "upc");
        let id = if upc.is_empty() {
            format!("{RETAILER}-{title}\u{1f}{end_date}")
        } else {
            format!("{RETAILER}-{upc}")
        };
        if !seen.insert(id.clone()) {
            continue;
        }

        let deal = deal_of(row);
        let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
        let requires_coupon = super::requires_coupon(&deal);
        let mut categories = Vec::new();
        for key in ["commodity", "sub_commodity"] {
            let value = crate::text::clean(
                row.get("category")
                    .and_then(|category| category.get(key))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default(),
            );
            if !value.is_empty() {
                categories.push(value);
            }
        }

        items.push(BogoItem {
            id,
            title,
            brand: field(row, "brand"),
            deal,
            description: field(row, "size"),
            image_url: row
                .get("image")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .trim()
                .to_string(),
            department: crate::text::clean(
                row.get("category")
                    .and_then(|category| category.get("department"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default(),
            ),
            categories,
            start_date: String::new(),
            end_date,
            start_label: String::new(),
            end_label: super::day_label(super::first_text(&[
                Some(promo_ends_at),
                Some(week_ends_at),
            ])),
            sneak_peek: false,
            requires_coupon,
            bogo,
            retailer: RETAILER.into(),
            ..Default::default()
        });
    }

    // Buy-one-get-one offers surface first; the rest follow alphabetically.
    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    Ok(items)
}

/// A cleaned string field of a row, or an empty string.
fn field(row: &serde_json::Value, key: &str) -> String {
    crate::text::clean(
        row.get(key)
            .and_then(|value| value.as_str())
            .unwrap_or_default(),
    )
}

/// Cents, or zero when the field is missing or not a number.
fn cents(row: &serde_json::Value, key: &str) -> f64 {
    row.get(key).and_then(|value| value.as_f64()).unwrap_or(0.0)
}

/// The promotion headline: the multi-buy, the saving, or the coupon deal.
fn deal_of(row: &serde_json::Value) -> String {
    let price = cents(row, "price");
    let promo_price = cents(row, "promo_price");
    let nfor = cents(row, "nfor");
    let nfor_price = cents(row, "nfor_price");

    if nfor >= 2.0 && nfor_price > 0.0 {
        // Two for the price of one is buy one, get one free.
        if nfor == 2.0 && price > 0.0 && nfor_price <= price + 0.5 {
            return "Buy 1 Get 1 FREE".to_string();
        }
        return format!("{} for {}", nfor.round() as i64, super::money(nfor_price));
    }

    if promo_price > 0.0 && price > promo_price + 0.5 {
        return format!("Save {}", super::money(price - promo_price));
    }

    if promo_price > 0.0 {
        return format!("{} this week", super::money(promo_price));
    }

    // The docs: items whose deal is a digital coupon show the shelf price, with
    // the coupon itself in the coupons endpoint.
    "Digital coupon deal".to_string()
}
