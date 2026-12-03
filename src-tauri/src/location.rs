use std::time::Duration;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct IpLocation {
    latitude: f64,
    longitude: f64,
}

/// Rough coordinates from the public IP, used by the desktop store finder.
pub async fn approx() -> Result<(f64, f64), String> {
    let client = reqwest::Client::builder()
        .user_agent("publix-bogos")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))?;
    let response = client
        .get("https://ipapi.co/json/")
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Could not look up your location: {e}"))?;
    if !response.status().is_success() {
        return Err("Could not look up your location. Enter a ZIP code instead.".into());
    }
    let location: IpLocation = response
        .json()
        .await
        .map_err(|_| "Could not look up your location. Enter a ZIP code instead.".to_string())?;
    Ok((location.latitude, location.longitude))
}
