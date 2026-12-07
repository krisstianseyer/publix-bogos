use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Where the Publix BOGOs API lives. Set `PUBLIX_API_URL` at build time to point
/// a release at the deployed origin; the fallback is the local dev server.
pub const DEFAULT_API_URL: &str = "http://127.0.0.1:27620";

pub fn api_base() -> String {
    option_env!("PUBLIX_API_URL")
        .unwrap_or(DEFAULT_API_URL)
        .trim_end_matches('/')
        .to_string()
}

/// What the UI needs to know about the signed-in account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    pub signed_in: bool,
    pub username: String,
    pub plan: String,
    pub verified: bool,
    pub api_url: String,
    pub error: Option<String>,
}

impl AccountStatus {
    fn signed_out(api_url: String) -> Self {
        Self {
            signed_in: false,
            username: String::new(),
            plan: "free".into(),
            verified: false,
            api_url,
            error: None,
        }
    }

    pub fn is_pro(&self) -> bool {
        self.plan == "pro"
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    token: String,
    username: String,
    plan: String,
    verified: bool,
}

/// A watchlist row as the server stores it (Pro accounts only).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteWatch {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub tokens: Vec<String>,
    /// Only product watches carry this today; keyword watches leave it empty.
    /// Kept so a future local schema can pin product watches by Publix id.
    #[allow(dead_code)]
    #[serde(default)]
    pub external_item_id: Option<String>,
}

#[derive(Deserialize)]
struct LoginResponse {
    token: String,
    user: RemoteUser,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteUser {
    username: String,
    #[serde(default)]
    primary_email_verified: bool,
}

#[derive(Deserialize)]
struct SubscriptionResponse {
    subscription: Subscription,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Subscription {
    plan_code: String,
}

#[derive(Deserialize)]
struct WatchlistResponse {
    watchlist: Vec<RemoteWatch>,
}

/// Account state for the whole app: the bearer token lives in a small JSON file
/// next to the database, never in the webview.
pub struct AccountHandle {
    inner: Mutex<Stored>,
    path: PathBuf,
    client: reqwest::Client,
    base: String,
}

impl AccountHandle {
    pub fn open(app: &tauri::AppHandle) -> Result<Self, String> {
        use tauri::Manager;
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("Could not locate the app folder: {e}"))?;
        Self::at(dir, api_base())
    }

    /// Constructor with explicit storage dir and API base, used by `open` and by
    /// the contract test that talks to a locally running server.
    pub fn at(dir: PathBuf, base: String) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create the app folder: {e}"))?;
        let path = dir.join("account.json");
        let stored = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Stored>(&raw).ok())
            .unwrap_or_default();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("PublixBOGOs/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("Could not create the HTTP client: {e}"))?;
        Ok(Self {
            inner: Mutex::new(stored),
            path,
            client,
            base: base.trim_end_matches('/').to_string(),
        })
    }

    fn save(&self, stored: &Stored) {
        if let Ok(raw) = serde_json::to_string_pretty(stored) {
            let _ = fs::write(&self.path, raw);
        }
    }

    fn token(&self) -> String {
        self.inner.lock().map(|s| s.token.clone()).unwrap_or_default()
    }

    fn stored(&self) -> Stored {
        self.inner.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn status(&self) -> AccountStatus {
        let s = self.stored();
        if s.token.is_empty() {
            return AccountStatus::signed_out(self.base.clone());
        }
        AccountStatus {
            signed_in: true,
            username: s.username.clone(),
            plan: s.plan.clone(),
            verified: s.verified,
            api_url: self.base.clone(),
            error: None,
        }
    }

    pub fn is_pro(&self) -> bool {
        self.status().is_pro()
    }

    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<reqwest::Response, String> {
        let mut req = self
            .client
            .request(method, format!("{}{}", self.base, path))
            .header("accept", "application/json");
        let token = self.token();
        if !token.is_empty() {
            req = req.bearer_auth(token);
        }
        if let Some(body) = body {
            req = req.json(&body);
        }
        req.send()
            .await
            .map_err(|e| format!("Could not reach the Publix BOGOs service: {e}"))
    }

    /// Pull the plan from the server; safe to call on start and after checkout.
    async fn refresh_plan(&self) -> Result<String, String> {
        let res = self.request(reqwest::Method::GET, "/api/billing/subscription", None).await?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("Your session expired. Sign in again.".into());
        }
        if !res.status().is_success() {
            return Err(format!("The service returned HTTP {}", res.status()));
        }
        let body: SubscriptionResponse = res
            .json()
            .await
            .map_err(|e| format!("Unexpected response from the service: {e}"))?;
        let plan = body.subscription.plan_code;
        let mut stored = self.stored();
        stored.plan = plan.clone();
        self.save(&stored);
        *self.inner.lock().map_err(|_| "Account state unavailable".to_string())? = stored;
        Ok(plan)
    }

    pub async fn login(&self, username: String, password: String) -> Result<AccountStatus, String> {
        let username = username.trim().to_string();
        if username.is_empty() || password.is_empty() {
            return Err("Enter your username and password.".into());
        }
        let res = self
            .request(
                reqwest::Method::POST,
                "/api/auth/native-login",
                Some(serde_json::json!({ "username": username, "password": password })),
            )
            .await?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("That username and password do not match.".into());
        }
        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(describe_error(status.as_u16(), &text));
        }
        let body: LoginResponse = res
            .json()
            .await
            .map_err(|e| format!("Unexpected response from the service: {e}"))?;

        let stored = Stored {
            token: body.token,
            username: body.user.username,
            plan: "free".into(),
            verified: body.user.primary_email_verified,
        };
        self.save(&stored);
        *self.inner.lock().map_err(|_| "Account state unavailable".to_string())? = stored;
        // A failure here only costs the plan badge, not the sign-in.
        let _ = self.refresh_plan().await;
        Ok(self.status())
    }

    pub async fn logout(&self) -> AccountStatus {
        if !self.token().is_empty() {
            let _ = self.request(reqwest::Method::POST, "/api/auth/logout", None).await;
        }
        let stored = Stored::default();
        self.save(&stored);
        if let Ok(mut guard) = self.inner.lock() {
            *guard = stored;
        }
        let _ = fs::remove_file(&self.path);
        AccountStatus::signed_out(self.base.clone())
    }

    pub async fn refresh(&self) -> AccountStatus {
        if !self.status().signed_in {
            return self.status();
        }
        match self.refresh_plan().await {
            Ok(_) => self.status(),
            Err(e) => {
                let mut status = self.status();
                status.error = Some(e);
                status
            }
        }
    }

    pub async fn watchlist(&self) -> Result<Vec<RemoteWatch>, String> {
        let res = self.request(reqwest::Method::GET, "/api/watchlist", None).await?;
        if res.status() == reqwest::StatusCode::FORBIDDEN {
            return Err("Alerts and sync are a Pro feature.".into());
        }
        if !res.status().is_success() {
            return Err(format!("The service returned HTTP {}", res.status()));
        }
        let body: WatchlistResponse = res
            .json()
            .await
            .map_err(|e| format!("Unexpected response from the service: {e}"))?;
        Ok(body.watchlist)
    }

    pub async fn add_watch(
        &self,
        name: &str,
        kind: &str,
        external_id: Option<&str>,
    ) -> Result<(), String> {
        let res = self
            .request(
                reqwest::Method::POST,
                "/api/watchlist",
                Some(serde_json::json!({
                    "name": name,
                    "kind": kind,
                    "externalItemId": external_id,
                })),
            )
            .await?;
        if res.status().is_success() {
            return Ok(());
        }
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        Err(describe_error(status.as_u16(), &text))
    }

    pub async fn remove_watch(&self, remote_id: &str) -> Result<(), String> {
        let res = self
            .request(reqwest::Method::DELETE, &format!("/api/watchlist/{remote_id}"), None)
            .await?;
        if res.status().is_success() || res.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(());
        }
        Err(format!("The service returned HTTP {}", res.status()))
    }

    /// One-time adoption of the device watchlist when the account is new to Pro.
    pub async fn import(&self, entries: Vec<serde_json::Value>) -> Result<(), String> {
        let res = self
            .request(
                reqwest::Method::POST,
                "/api/watchlist/import",
                Some(serde_json::json!({ "entries": entries })),
            )
            .await?;
        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(describe_error(status.as_u16(), &text));
        }
        // The body carries imported/skipped counts; the UI does not need them yet.
        Ok(())
    }
}

/// Turn an API error body into something worth showing in a dialog.
fn describe_error(status: u16, body: &str) -> String {
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string));
    match message {
        Some(m) => m,
        None => format!("The service returned HTTP {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract test against a locally running API (`pnpm dev`). Ignored so the
    /// normal suite stays hermetic; run it by hand after changing either side:
    ///   $env:PUBLIX_TEST_USER / $env:PUBLIX_TEST_PASS then
    ///   cargo test native_login -- --ignored
    #[test]
    #[ignore]
    fn native_login_and_watchlist_round_trip() {
        let user = std::env::var("PUBLIX_TEST_USER").expect("PUBLIX_TEST_USER");
        let pass = std::env::var("PUBLIX_TEST_PASS").expect("PUBLIX_TEST_PASS");
        let dir = std::env::temp_dir().join(format!("publix-account-test-{}", std::process::id()));
        tauri::async_runtime::block_on(async {
            let handle =
                AccountHandle::at(dir.clone(), "http://127.0.0.1:27620".into()).expect("handle");
            let status = handle.login(user, pass).await.expect("login");
            assert!(status.signed_in, "expected a signed-in account");
            assert!(status.is_pro(), "test account must be Pro, got {}", status.plan);
            let list = handle.watchlist().await.expect("watchlist");
            println!(
                "signed in as {} with {} synced watches",
                status.username,
                list.len()
            );
            let out = handle.logout().await;
            assert!(!out.signed_in);
            let _ = std::fs::remove_dir_all(dir);
        });
    }
}