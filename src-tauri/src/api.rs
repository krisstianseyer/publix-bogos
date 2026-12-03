use std::collections::HashSet;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::model::BogoItem;

const SAVINGS_URL: &str = "https://services.publix.com/api/v4/savings?smImg=235&enImg=368&fallbackImg=false&isMobile=false&page=1&pageSize=0&includePersonalizedDeals=false&includeSneakPeekForAnon=true&languageID=1&getSavingType=weeklyAd&isWeb=true";

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(rename = "Savings", default)]
    savings: Vec<RawSaving>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSaving {
    #[serde(default)]
    id: String,
    #[serde(default)]
    savings: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    brand: Option<String>,
    #[serde(default)]
    department: Option<String>,
    #[serde(default)]
    image_url: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default, rename = "wa_startDate")]
    wa_start_date: Option<String>,
    #[serde(default, rename = "wa_endDate")]
    wa_end_date: Option<String>,
    #[serde(default, rename = "wa_startDateFormatted")]
    wa_start_date_formatted: Option<String>,
    #[serde(default, rename = "wa_endDateFormatted")]
    wa_end_date_formatted: Option<String>,
    #[serde(default)]
    is_sneak_peek: bool,
    #[serde(default)]
    additional_deal_info: Option<String>,
}

fn normalize(text: &str) -> String {
    let lowered = text.to_lowercase().replace('&', " and ");
    let mut out = String::with_capacity(lowered.len());
    let mut last_space = false;
    for c in lowered.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// True when the deal text describes a buy-one-get-one-free offer.
pub fn is_bogo(text: &str) -> bool {
    let n = normalize(text);
    let padded = format!(" {n} ");
    if padded.contains(" bogo ") || padded.contains(" b1g1 ") {
        return true;
    }
    let compact: Vec<&str> = n
        .split_whitespace()
        .filter(|word| *word != "and" && *word != "any")
        .collect();
    let joined = format!(" {} ", compact.join(" "));
    joined.contains(" buy 1 get 1 free ") || joined.contains(" buy one get one free ")
}

pub fn requires_coupon(text: &str) -> bool {
    normalize(text).contains("coupon")
}

fn parse_date(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// Fetch the weekly ad and keep every in-date product listed for the store.
pub async fn fetch_weekly_ad(store: &str) -> Result<Vec<BogoItem>, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))?;

    let response = client
        .get(SAVINGS_URL)
        .header("accept", "application/json, text/plain, */*")
        .header("referer", "https://www.publix.com/")
        .header("publixstore", store)
        .send()
        .await
        .map_err(|e| format!("Could not reach Publix: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Publix returned HTTP {} for store {store}. Check the store number in Settings.",
            response.status()
        ));
    }

    let envelope: Envelope = response
        .json()
        .await
        .map_err(|e| format!("Unexpected response from Publix: {e}"))?;

    if envelope.savings.is_empty() {
        return Err(format!(
            "Publix returned no ad data for store {store}. Double-check the store number in Settings."
        ));
    }

    let now = Utc::now();
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<BogoItem> = Vec::new();

    for raw in envelope.savings {
        let title = clean_text(raw.title.unwrap_or_default());
        if title.is_empty() {
            continue;
        }
        let deal = clean_text(raw.savings);
        let bogo = is_bogo(&deal) || is_bogo(&title);
        let end_date = raw.wa_end_date.clone().unwrap_or_default();
        match parse_date(&end_date) {
            Some(end) if end < now - chrono::Duration::hours(12) => continue,
            Some(_) => {}
            None => continue,
        }

        let key = format!(
            "{}|{}|{}",
            title.to_lowercase(),
            deal.to_lowercase(),
            end_date
        );
        if !seen.insert(key) {
            continue;
        }

        items.push(BogoItem {
            id: if raw.id.is_empty() {
                format!("{}\u{1f}{}", title, end_date)
            } else {
                raw.id
            },
            title,
            brand: clean_text(raw.brand.unwrap_or_default()),
            deal: deal.clone(),
            description: clean_text(raw.description.unwrap_or_default()),
            additional_info: clean_text(raw.additional_deal_info.unwrap_or_default()),
            start_date: raw.wa_start_date.unwrap_or_default(),
            end_date,
            start_label: raw.wa_start_date_formatted.unwrap_or_default(),
            end_label: raw.wa_end_date_formatted.unwrap_or_default(),
            image_url: raw.image_url.unwrap_or_default(),
            department: clean_text(raw.department.unwrap_or_default()),
            categories: raw.categories,
            sneak_peek: raw.is_sneak_peek,
            requires_coupon: requires_coupon(&deal),
            bogo,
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

fn clean_text(value: String) -> String {
    value
        .replace("&#13;&#10;", " ")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&ndash;", "–")
        .replace("&mdash;", "—")
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_plain_bogo() {
        assert!(is_bogo("Buy 1 Get 1 FREE"));
        assert!(is_bogo("Buy One Get One Free"));
        assert!(is_bogo("Weekend BOGO"));
    }

    #[test]
    fn detects_coupon_bogo_variants() {
        assert!(is_bogo(
            "Buy Any 1 & Get Any 1 Free WITH MFR DIGITAL COUPON"
        ));
        assert!(is_bogo("Buy Any 1 and Get 1 Free WITH MFR DIGITAL COUPON"));
        assert!(is_bogo("Buy Any 1 Get Any 1 Free WITH MFR DIGITAL COUPON"));
    }

    #[test]
    fn ignores_other_multibuy_deals() {
        assert!(!is_bogo("Buy 2 Get 1 Free"));
        assert!(!is_bogo("Buy 1 Get 1 50% Off"));
        assert!(!is_bogo("Sale Price $8.99"));
    }

    #[test]
    fn coupon_deals_are_flagged() {
        assert!(requires_coupon("Buy 1 Get 1 FREE WITH DIGITAL COUPON"));
        assert!(!requires_coupon("Buy 1 Get 1 FREE"));
    }

    #[test]
    fn cleanup_decodes_entities() {
        assert_eq!(
            clean_text("Walker&#39;s &amp; Co&ndash;".to_string()),
            "Walker's & Co–"
        );
    }
}

