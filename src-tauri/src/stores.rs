use std::time::Duration;

use serde::Deserialize;

use crate::model::StoreResult;

const STORES_URL: &str = "https://services.publix.com/storelocator/api/v1/stores";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_RESULTS: usize = 25;

#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    stores: Vec<RawStore>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStore {
    #[serde(default)]
    store_number: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    address: Option<RawAddress>,
    #[serde(default)]
    distance: Option<f64>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RawAddress {
    #[serde(default)]
    street_address: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    zip: String,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))
}

async fn fetch(request: reqwest::RequestBuilder) -> Result<Vec<StoreResult>, String> {
    let response = request
        .header("accept", "application/json")
        .header("referer", "https://www.publix.com/")
        .send()
        .await
        .map_err(|e| format!("Could not reach the Publix store locator: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "The Publix store locator returned HTTP {}.",
            response.status()
        ));
    }
    let envelope: Envelope = response
        .json()
        .await
        .map_err(|e| format!("Unexpected store list from Publix: {e}"))?;
    let mut results: Vec<StoreResult> = envelope
        .stores
        .into_iter()
        .filter_map(|store| {
            if store.store_number.is_empty() {
                return None;
            }
            let address = store.address.unwrap_or_default();
            Some(StoreResult {
                store_number: store.store_number,
                name: store.name,
                street: address.street_address,
                city: address.city,
                state: address.state,
                zip: address.zip,
                distance: store.distance,
            })
        })
        .collect();
    results.sort_by(|a, b| {
        a.distance
            .unwrap_or(f64::MAX)
            .partial_cmp(&b.distance.unwrap_or(f64::MAX))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    results.truncate(MAX_RESULTS);
    Ok(results)
}

/// A five-digit ZIP code, or "City, ST".
pub async fn search(query: &str) -> Result<Vec<StoreResult>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Enter a ZIP code or a city and state.".into());
    }
    let client = client()?;
    if query.len() == 5 && query.chars().all(|c| c.is_ascii_digit()) {
        return fetch(
            client
                .get(STORES_URL)
                .query(&[("zip", query), ("radius", "25")]),
        )
        .await;
    }

    let (city, state) = query
        .split_once(',')
        .map(|(city, state)| (city.trim(), state.trim()))
        .filter(|(city, state)| !city.is_empty() && !state.is_empty())
        .ok_or("Enter a ZIP code, or a city and state like “Orlando, FL”.")?;
    if state.len() != 2 {
        return Err("Use a two-letter state code, like “Orlando, FL”.".into());
    }
    let mut results = fetch(
        client
            .get(STORES_URL)
            .query(&[("city", city), ("state", state), ("radius", "25")]),
    )
    .await?;
    if results.is_empty() {
        // Publix spans several states; a bare city name may sit in another one.
        results = fetch(
            client
                .get(STORES_URL)
                .query(&[("city", city), ("radius", "25")]),
        )
        .await
        .unwrap_or_default();
    }
    if results.is_empty() {
        return Err(format!("No Publix stores found near {city}, {state}."));
    }
    Ok(results)
}

/// Stores around a set of coordinates, nearest first.
pub async fn nearby(latitude: f64, longitude: f64) -> Result<Vec<StoreResult>, String> {
    let client = client()?;
    let results = fetch(
        client.get(STORES_URL).query(&[
            ("latitude", latitude.to_string()),
            ("longitude", longitude.to_string()),
            ("radius", "25".to_string()),
        ]),
    )
    .await?;
    if results.is_empty() {
        return Err("No Publix stores near your location.".into());
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the live Publix store locator"]
    async fn finds_stores_by_zip_and_city() {
        let by_zip = search("32801").await.unwrap();
        assert!(!by_zip.is_empty());
        assert!(by_zip.iter().all(|store| !store.store_number.is_empty()));
        let by_city = search("Orlando, FL").await.unwrap();
        assert!(!by_city.is_empty());
    }
}
