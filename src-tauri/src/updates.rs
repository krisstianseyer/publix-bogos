use std::time::Duration;

use serde::Deserialize;

use crate::model::UpdateInfo;

const REPO: &str = "krisstianseyer/publix-bogos";

#[derive(Debug, Deserialize)]
struct Release {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
}

/// Compare dotted versions, ignoring pre-release suffixes.
fn newer(latest: &str, current: &str) -> bool {
    let parse = |value: &str| -> Vec<u32> {
        value
            .trim()
            .trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let latest = parse(latest);
    let current = parse(current);
    for index in 0..latest.len().max(current.len()) {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

/// Newest published release, for the "update available" hint.
pub async fn latest() -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .user_agent("publix-bogos")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Could not create the HTTP client: {e}"))?;
    let response = client
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "GitHub returned HTTP {}. Try again later.",
            response.status()
        ));
    }
    let release: Release = response
        .json()
        .await
        .map_err(|e| format!("Unexpected answer from GitHub: {e}"))?;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let latest = release.tag_name.trim_start_matches('v').to_string();
    Ok(UpdateInfo {
        available: newer(&latest, &current),
        latest,
        current,
        url: release.html_url,
        notes: release.body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("1.6.0", "1.5.0"));
        assert!(newer("v1.10.0", "1.9.9"));
        assert!(!newer("1.5.0", "1.5.0"));
        assert!(!newer("1.4.9", "1.5.0"));
    }
}
