//! Petco: a keyword retailer.
//!
//! Petco publishes no deals feed (see `mod.rs`), so an offer only shows up on a
//! product search row. The row belongs to an offer when its `deal_group_ids`
//! name a live promotion; a `price` below `list_price` is a genuine markdown
//! (an autoship saving is not), and that markdown makes the better deal text.
//! Each watchlist term is searched once, the rows outside every deal group are
//! dropped, and the rest are normalized like every other adapter.

use std::collections::HashSet;

use serde_json::Value;

use crate::model::BogoItem;
use crate::text::clean;

/// How many watchlist terms one check searches; every term costs a request.
const MAX_TERMS: usize = 3;
/// The retailer label `post_json` puts in its error messages.
const LABEL: &str = "Petco";

pub async fn fetch(ctx: &super::Ctx<'_>) -> Result<Vec<crate::model::BogoItem>, String> {
    if ctx.terms.is_empty() {
        return Ok(Vec::new());
    }

    let mut items: Vec<BogoItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for term in ctx.terms.iter().take(MAX_TERMS) {
        let term = term.trim();
        if term.is_empty() {
            continue;
        }

        let page = super::post_json(
            ctx.api_key,
            "petco/search",
            serde_json::json!({ "query": term }),
            LABEL,
        )
        .await?;

        for row in super::rows(&page, "products") {
            let title = super::title_of(row);
            if title.is_empty() {
                continue;
            }

            // A product outside every deal group is not an offer.
            let Some(groups) = deal_groups(row) else {
                continue;
            };

            // The row always has an offer here: a group name, a markdown, or
            // both, in which case the markdown is the more useful text.
            let Some(deal) = deal_of(row, &groups) else {
                continue;
            };

            let id = id_of(row);
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }

            let (_, end_date, _, _) = super::rolling_end();
            let bogo = super::is_bogo(&deal) || super::is_bogo(&title);
            let requires_coupon = super::requires_coupon(&deal) || super::requires_coupon(&title);

            items.push(BogoItem {
                id,
                title,
                deal,
                end_date,
                bogo,
                requires_coupon,
                retailer: "petco".into(),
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

/// The row's deal groups as display names, or `None` when the row belongs to
/// no group at all. Only a non-empty array of ids counts as a real promotion.
fn deal_groups(row: &Value) -> Option<Vec<String>> {
    let ids = row.get("deal_group_ids")?.as_array()?;

    let mut labels: Vec<String> = Vec::new();
    for id in ids {
        let Value::String(id) = id else {
            continue;
        };
        let label = group_label(id);
        if label.is_empty() {
            continue;
        }
        if labels.iter().any(|seen| seen.eq_ignore_ascii_case(&label)) {
            continue;
        }
        labels.push(label);
    }

    if labels.is_empty() {
        None
    } else {
        Some(labels)
    }
}

/// The offer text: a genuine markdown when the row is reduced, else the deal
/// groups it belongs to. A row discounted only by its autoship price still
/// carries `price == list_price`, so it is described by its groups, not by the
/// subscription saving.
fn deal_of(row: &Value, groups: &[String]) -> Option<String> {
    if let Some(deal) = markdown(row) {
        return Some(deal);
    }
    let text = groups.join(" \u{00b7} ");
    if text.is_empty() { None } else { Some(text) }
}

/// "Now $19.99, was $22.99" when `price` is really below `list_price`.
fn markdown(row: &Value) -> Option<String> {
    let price = dollars(row, "price");
    let was = dollars(row, "list_price");
    if price <= 0.0 || was <= price {
        return None;
    }
    Some(format!(
        "Now {}, was {}",
        super::money(price * 100.0),
        super::money(was * 100.0)
    ))
}

/// "dry-dog-food-deals" as "Dry Dog Food Deals".
fn group_label(id: &str) -> String {
    let mut label = String::new();
    for word in clean(id).split(|c: char| !c.is_alphanumeric()) {
        let Some(first) = word.chars().next() else {
            continue;
        };
        if !label.is_empty() {
            label.push(' ');
        }
        if word.eq_ignore_ascii_case("bogo") {
            label.push_str("BOGO");
        } else {
            label.push(first.to_uppercase().next().unwrap_or(first));
            label.push_str(&word[first.len_utf8()..]);
        }
    }
    label
}

/// The id a row is deduplicated by: the part number, else the catalog entry,
/// else the product URL. Prefixed so it cannot collide with another retailer's.
fn id_of(row: &Value) -> String {
    let candidates = ["part_number", "cat_entry_id", "url"];
    first_id(candidates.iter().map(|key| value_text(row, *key)))
}

/// The first non-empty candidate, prefixed with the retailer id.
fn first_id(mut values: impl Iterator<Item = String>) -> String {
    match values.find(|value| !value.trim().is_empty()) {
        Some(raw) => format!("petco:{raw}"),
        None => String::new(),
    }
}

/// A string field, or a numeric one as text, cleaned.
fn value_text(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(value)) => clean(value),
        Some(Value::Number(value)) => value.to_string(),
        _ => String::new(),
    }
}

/// One row's price field in dollars, as the docs' samples list it.
fn dollars(row: &Value, key: &str) -> f64 {
    match row.get(key) {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::String(value)) => clean(value)
            .trim_start_matches('$')
            .replace(',', "")
            .parse()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}
