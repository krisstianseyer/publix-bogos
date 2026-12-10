//! Walgreens, read out of search rows.
//!
//! Walgreens publishes no deals feed, so offers only show up on product search
//! rows: a promotion string ("Buy 1, Get 1 50% OFF"), a coupon, or a loyalty
//! message. The watchlist terms are searched and every row without one of
//! those offers is dropped.

/// One row's text field, cleaned of HTML entities and extra whitespace.
fn text(row: &serde_json::Value, key: &str) -> String {
    crate::text::clean(row.get(key).and_then(|value| value.as_str()).unwrap_or(""))
}

/// One row's price field in dollars, as the docs' samples list it.
fn dollars(row: &serde_json::Value, key: &str) -> Option<f64> {
    match row.get(key)? {
        serde_json::Value::Number(number) => number.as_f64(),
        serde_json::Value::String(value) => value
            .trim()
            .trim_start_matches('$')
            .replace(',', "")
            .parse()
            .ok(),
        _ => None,
    }
}

/// The product id a row is deduplicated by, falling back to SKU then UPC.
fn row_id(row: &serde_json::Value) -> String {
    for key in ["product_id", "sku_id", "upc"] {
        match row.get(key) {
            Some(serde_json::Value::String(value)) if !value.trim().is_empty() => {
                return value.trim().to_string();
            }
            Some(serde_json::Value::Number(value)) => return value.to_string(),
            _ => {}
        }
    }
    String::new()
}

/// Search the watchlist and keep the rows that carry an offer.
pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<crate::model::BogoItem>, String> {
    let mut items: Vec<crate::model::BogoItem> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for term in ctx.terms.iter().take(3) {
        let query = term.trim();
        if query.is_empty() {
            continue;
        }

        let mut body = serde_json::json!({ "query": query, "limit": 20 });
        if !ctx.store.trim().is_empty() {
            body["store_id"] = serde_json::Value::String(ctx.store.trim().to_string());
        }
        let response = super::post_json(ctx.api_key, "walgreens/search", body, "Walgreens").await?;

        for row in super::rows(&response, "products") {
            let title = super::title_of(row);
            if title.is_empty() {
                continue;
            }

            // A row is an offer only when it carries a promotion, a coupon or
            // a loyalty message; the sale price alone does not make one.
            let promotion = text(row, "promotion");
            let coupon = text(row, "coupon");
            let loyalty = text(row, "loyalty_message");
            let offer = super::first_text(&[
                Some(promotion.as_str()),
                Some(coupon.as_str()),
                Some(loyalty.as_str()),
            ]);
            if offer.is_empty() {
                continue;
            }

            let raw_id = row_id(row);
            let id = if raw_id.is_empty() {
                format!(
                    "walgreens:{}|{}",
                    title.to_lowercase(),
                    offer.to_lowercase()
                )
            } else {
                format!("walgreens:{raw_id}")
            };
            if !seen.insert(id.clone()) {
                continue;
            }

            // The docs' samples name the regular price `price`; `regular_price`
            // is accepted as well when an endpoint sends it.
            let sale = dollars(row, "sale_price");
            let regular = dollars(row, "regular_price").or_else(|| dollars(row, "price"));
            let price = match (sale, regular) {
                (Some(sale), Some(regular)) if sale > 0.0 && regular > 0.0 => format!(
                    "{} (reg. {})",
                    super::money(sale * 100.0),
                    super::money(regular * 100.0)
                ),
                _ => String::new(),
            };
            let deal = if price.is_empty() {
                offer.to_string()
            } else {
                format!("{offer} \u{00b7} {price}")
            };

            let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
            let requires_coupon = super::requires_coupon(&deal);
            let (_, end_date, _, _) = super::rolling_end();

            items.push(crate::model::BogoItem {
                id,
                title,
                deal,
                end_date,
                bogo,
                requires_coupon,
                retailer: "walgreens".into(),
                ..Default::default()
            });
        }
    }

    items.sort_by(|a, b| {
        b.bogo
            .cmp(&a.bogo)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    Ok(items)
}
