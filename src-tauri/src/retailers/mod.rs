//! The store list.
//!
//! Publix is read straight from its own savings feed (see `api.rs`) and is the
//! only retailer that works without a Scavio key. Every other retailer is read
//! through Scavio, in one of two shapes:
//!
//! * `Kind::Feed` — the retailer publishes a deals, coupon or flyer endpoint, so
//!   one call returns the whole list of offers.
//! * `Kind::Keyword` — the retailer publishes no deals feed; offers only show up
//!   on search rows (a promotion string, a coupon, a struck-through price), so
//!   the app searches the watchlist and keeps the rows that carry an offer.
//!
//! Each adapter lives in its own module and returns normalized `BogoItem`s with
//! `retailer` set, so the rest of the app does not care where an offer came from.

use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, Utc};

use crate::model::{BogoItem, Settings};

pub mod aldi;
pub mod costco;
pub mod cvs;
pub mod dollargeneral;
pub mod kroger;
pub mod petco;
pub mod petsmart;
pub mod target;
pub mod walgreens;
pub mod walmart;
pub mod wholefoods;

/// How a retailer publishes its offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Publix: its own weekly-ad feed, or the Scavio Publix weekly ad.
    Publix,
    /// A deals/coupons/flyer endpoint returns the whole list.
    Feed,
    /// No deals feed: offers are picked out of search rows.
    Keyword,
}

/// What the retailer needs to price an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreHint {
    /// No store in the request.
    None,
    /// A store number, warehouse or ZIP is accepted; the endpoint has a default.
    Optional,
    /// The request is refused without a store number.
    Required,
}

pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub store: StoreHint,
    /// One line for the Settings screen.
    pub note: &'static str,
}

/// Every retailer the app knows about, Publix first.
pub const ALL: &[Spec] = &[
    Spec {
        id: "publix",
        name: "Publix",
        kind: Kind::Publix,
        store: StoreHint::Required,
        note: "Reads Publix's own weekly ad. Works without a Scavio key.",
    },
    Spec {
        id: "kroger",
        name: "Kroger",
        kind: Kind::Feed,
        store: StoreHint::None,
        note: "Weekly digital deals (Kroger, QFC, Fred Meyer, Jay C).",
    },
    Spec {
        id: "costco",
        name: "Costco",
        kind: Kind::Feed,
        store: StoreHint::Optional,
        note: "Member savings and warehouse deals, by warehouse number.",
    },
    Spec {
        id: "dollargeneral",
        name: "Dollar General",
        kind: Kind::Feed,
        store: StoreHint::Required,
        note: "Everything on sale at one store; a store number is required.",
    },
    Spec {
        id: "wholefoods",
        name: "Whole Foods Market",
        kind: Kind::Feed,
        store: StoreHint::Required,
        note: "Every sale item at one store, with Prime prices.",
    },
    Spec {
        id: "petsmart",
        name: "PetSmart",
        kind: Kind::Feed,
        store: StoreHint::Optional,
        note: "The Sale section, every real markdown flagged.",
    },
    Spec {
        id: "petco",
        name: "Petco",
        kind: Kind::Keyword,
        store: StoreHint::None,
        note: "Deal groups on search rows; searched from your watchlist.",
    },
    Spec {
        id: "walgreens",
        name: "Walgreens",
        kind: Kind::Keyword,
        store: StoreHint::Optional,
        note: "Promotions and coupons on search rows, e.g. Buy 1 Get 1 50% off.",
    },
    Spec {
        id: "cvs",
        name: "CVS",
        kind: Kind::Keyword,
        store: StoreHint::Optional,
        note: "Promotions, ExtraBucks and manufacturer coupons on search rows.",
    },
    Spec {
        id: "target",
        name: "Target",
        kind: Kind::Keyword,
        store: StoreHint::Optional,
        note: "Target Circle offers and sale prices on search rows.",
    },
    Spec {
        id: "walmart",
        name: "Walmart",
        kind: Kind::Keyword,
        store: StoreHint::Optional,
        note: "Rollbacks and clearance: a struck-through price on search rows.",
    },
    Spec {
        id: "aldi",
        name: "ALDI",
        kind: Kind::Keyword,
        store: StoreHint::Optional,
        note: "Sale flags on search rows; no promotion text is published.",
    },
];

pub fn spec(id: &str) -> Option<&'static Spec> {
    ALL.iter().find(|spec| spec.id == id)
}

pub fn name(id: &str) -> &'static str {
    spec(id).map(|spec| spec.name).unwrap_or("Store")
}

/// The settings' store text for a retailer, or an empty string.
pub fn store_of(settings: &Settings, id: &str) -> String {
    settings
        .retailers
        .iter()
        .find(|config| config.id == id && config.enabled)
        .map(|config| config.store_id.trim().to_string())
        .unwrap_or_default()
}

/// Retailers to check, Publix first, in registry order.
pub fn enabled(settings: &Settings) -> Vec<&'static Spec> {
    ALL.iter()
        .filter(|spec| match spec.kind {
            Kind::Publix => true,
            _ => settings
                .retailers
                .iter()
                .any(|config| config.enabled && config.id == spec.id),
        })
        .collect()
}

/// A watchlist entry turned into a search term. Longer names are preferred so
/// "Ben & Jerry's ice cream" is not reduced to "Ben".
pub fn search_terms(watchlist: &[crate::model::WatchItem], limit: usize) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for watch in watchlist {
        let name = watch.name.trim().to_string();
        if name.chars().filter(|c| c.is_alphanumeric()).count() < 3 {
            continue;
        }
        if terms.iter().any(|term| term.eq_ignore_ascii_case(&name)) {
            continue;
        }
        terms.push(name);
    }
    terms.sort_by_key(|term| std::cmp::Reverse(term.len()));
    terms.truncate(limit);
    terms
}

/// The call context one adapter needs.
pub struct Ctx<'a> {
    pub api_key: &'a str,
    /// Store number, warehouse id or ZIP the user saved for this retailer.
    pub store: &'a str,
    /// The saved ZIP code, for endpoints that accept one instead of a store.
    pub zip: &'a str,
    /// Watchlist terms, for the keyword-driven retailers.
    pub terms: &'a [String],
}

impl Ctx<'_> {
    /// The store text, or the saved ZIP when the retailer takes one.
    #[allow(dead_code)]
    pub fn store_or_zip(&self) -> &str {
        if self.store.is_empty() {
            self.zip
        } else {
            self.store
        }
    }
}

/// The store text the archive keys this retailer's offers by.
pub fn shop_store(settings: &Settings, id: &str) -> String {
    if id == "publix" {
        return settings.store_number.clone();
    }
    let saved = store_of(settings, id);
    if !saved.is_empty() {
        return saved;
    }
    let zip = settings.postal_code.trim();
    if zip.is_empty() {
        "home".into()
    } else {
        zip.to_string()
    }
}

/// Every retailer as the Settings screen draws it.
pub fn info_list(settings: &Settings) -> Vec<crate::model::RetailerInfo> {
    ALL.iter()
        .map(|spec| {
            let config = settings.retailers.iter().find(|config| config.id == spec.id);
            crate::model::RetailerInfo {
                id: spec.id.into(),
                name: spec.name.into(),
                kind: match spec.kind {
                    Kind::Publix => "publix",
                    Kind::Feed => "feed",
                    Kind::Keyword => "keyword",
                }
                .into(),
                store_hint: match spec.store {
                    StoreHint::None => "none",
                    StoreHint::Optional => "optional",
                    StoreHint::Required => "required",
                }
                .into(),
                note: spec.note.into(),
                enabled: spec.kind == Kind::Publix
                    || config.map(|config| config.enabled).unwrap_or(false),
                store_id: shop_store(settings, spec.id),
                store_label: config
                    .map(|config| config.store_label.clone())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

/// Fetch one retailer's current offers.
pub async fn fetch(spec: &Spec, ctx: &Ctx<'_>) -> Result<Vec<BogoItem>, String> {
    match spec.id {
        "kroger" => kroger::fetch(ctx).await,
        "costco" => costco::fetch(ctx).await,
        "dollargeneral" => dollargeneral::fetch(ctx).await,
        "wholefoods" => wholefoods::fetch(ctx).await,
        "petsmart" => petsmart::fetch(ctx).await,
        "petco" => petco::fetch(ctx).await,
        "walgreens" => walgreens::fetch(ctx).await,
        "cvs" => cvs::fetch(ctx).await,
        "target" => target::fetch(ctx).await,
        "walmart" => walmart::fetch(ctx).await,
        "aldi" => aldi::fetch(ctx).await,
        _ => Err(format!("{} has no reader yet.", spec.name)),
    }
}

// --- Shared helpers used by the adapters ---------------------------------

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// A Scavio POST that returns the parsed body, or a friendly error.
pub async fn post_json(
    api_key: &str,
    path: &str,
    body: serde_json::Value,
    retailer: &str,
) -> Result<serde_json::Value, String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err(format!(
            "{retailer} needs a Scavio API key. Add one in Settings."
        ));
    }
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))?;
    let response = client
        .post(format!("https://api.scavio.dev/api/v1/{path}"))
        .bearer_auth(api_key)
        .header("accept", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Could not reach Scavio for {retailer}: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => "Scavio rejected the API key. Check it in Settings.".to_string(),
            402 => format!("Scavio credits are used up, so {retailer} could not be checked."),
            429 => format!("Scavio is rate limiting {retailer}. The next check will try again."),
            _ => {
                let body = response.text().await.unwrap_or_default();
                let snippet: String = body.chars().take(160).collect();
                format!("{retailer} returned HTTP {status}. {snippet}")
            }
        });
    }

    response
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("Unexpected response from {retailer}: {e}"))
}

/// First non-empty string among the candidates.
pub fn first_text<'a>(values: &[Option<&'a str>]) -> &'a str {
    values
        .iter()
        .flatten()
        .copied()
        .find(|value| !value.trim().is_empty())
        .unwrap_or("")
}

/// Cents to "$1.23", or an empty string.
pub fn money(cents: f64) -> String {
    if cents <= 0.0 {
        String::new()
    } else {
        format!("${:.2}", cents / 100.0)
    }
}

/// "2026-12-16" or an RFC 3339 stamp as a UTC end-of-day stamp.
pub fn end_stamp(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return format!("{}T23:59:59Z", date.format("%Y-%m-%d"));
    }
    if let Ok(stamp) = DateTime::parse_from_rfc3339(value) {
        return stamp.with_timezone(&Utc).to_rfc3339();
    }
    String::new()
}

/// "12/16" for a date, or an empty string.
pub fn day_label(value: &str) -> String {
    let value = value.trim();
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return format!("{}/{}", date.month(), date.day());
    }
    if let Ok(stamp) = DateTime::parse_from_rfc3339(value) {
        let stamp = stamp.with_timezone(&Utc);
        return format!("{}/{}", stamp.month(), stamp.day());
    }
    String::new()
}

/// Search rows carry no validity window, so they are given a rolling week.
pub fn rolling_end() -> (String, String, String, String) {
    let now = Utc::now();
    let start = now.date_naive();
    let end = start + chrono::Duration::days(7);
    (
        format!("{}T00:00:00Z", start.format("%Y-%m-%d")),
        format!("{}T23:59:59Z", end.format("%Y-%m-%d")),
        format!("{}/{}", start.month(), start.day()),
        format!("{}/{}", end.month(), end.day()),
    )
}

/// Read `data.<key>` as an array of objects, or an empty list.
pub fn rows<'a>(body: &'a serde_json::Value, key: &str) -> &'a [serde_json::Value] {
    body.get("data")
        .and_then(|data| data.get(key))
        .and_then(|value| value.as_array())
        .map(|list| list.as_slice())
        .unwrap_or(&[])
}

/// The item title: a few endpoints name it `title`, most name it `name`.
pub fn title_of(row: &serde_json::Value) -> String {
    let text = crate::text::clean(
        first_text(&[
            row.get("title").and_then(|v| v.as_str()),
            row.get("name").and_then(|v| v.as_str()),
            row.get("product_name").and_then(|v| v.as_str()),
        ]),
    );
    text
}

/// True when the text says buy-one-get-one-free.
pub fn is_bogo(text: &str) -> bool {
    crate::api::is_bogo(text)
}

pub fn requires_coupon(text: &str) -> bool {
    crate::api::requires_coupon(text)
}
