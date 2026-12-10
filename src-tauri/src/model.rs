use serde::{Deserialize, Serialize};

fn default_purge_mode() -> String {
    "never".into()
}

fn default_purge_keep_ads() -> u32 {
    12
}

fn default_purge_after_days() -> u32 {
    90
}

fn default_ad_display() -> String {
    "cards".into()
}

fn default_ad_columns() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub store_number: String,
    pub check_interval_hours: u32,
    pub notifications_enabled: bool,
    pub close_to_tray: bool,
    pub auto_check: bool,
    pub theme: String,
    pub accent: String,
    pub font_family: String,
    pub font_size: u32,
    pub zoom: f32,
    #[serde(default = "default_purge_mode")]
    pub purge_mode: String,
    #[serde(default = "default_purge_keep_ads")]
    pub purge_keep_ads: u32,
    #[serde(default = "default_purge_after_days")]
    pub purge_after_days: u32,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_update_interval")]
    pub update_interval_hours: u32,
    #[serde(default = "default_ad_display")]
    pub ad_display: String,
    #[serde(default = "default_ad_columns")]
    pub ad_columns: u32,
    /// Optional Scavio key. Publix works without it; the other retailers do not.
    #[serde(default)]
    pub scavio_api_key: String,
    /// Postal code, used to price the retailers that work from one.
    #[serde(default)]
    pub postal_code: String,
    /// One row per retailer beyond Publix; Publix keeps `store_number`.
    #[serde(default)]
    pub retailers: Vec<RetailerConfig>,
}

/// A retailer the user turned on, with the store it is read from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetailerConfig {
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    /// Store number, warehouse id or ZIP, as that retailer's endpoint wants it.
    #[serde(default)]
    pub store_id: String,
    /// Human label for the store, when the app resolved one.
    #[serde(default)]
    pub store_label: String,
}

fn default_true() -> bool {
    true
}

fn default_update_interval() -> u32 {
    24
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            store_number: "1009".into(),
            check_interval_hours: 6,
            notifications_enabled: true,
            close_to_tray: true,
            auto_check: true,
            theme: "system".into(),
            accent: "auto".into(),
            font_family: "Verdana".into(),
            font_size: 14,
            zoom: 1.0,
            purge_mode: default_purge_mode(),
            purge_keep_ads: default_purge_keep_ads(),
            purge_after_days: default_purge_after_days(),
            auto_update: true,
            update_interval_hours: default_update_interval(),
            ad_display: default_ad_display(),
            ad_columns: default_ad_columns(),
            scavio_api_key: String::new(),
            postal_code: String::new(),
            retailers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BogoItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub brand: String,
    pub deal: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub additional_info: String,
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    #[serde(default)]
    pub start_label: String,
    #[serde(default)]
    pub end_label: String,
    #[serde(default)]
    pub image_url: String,
    #[serde(default)]
    pub department: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub sneak_peek: bool,
    #[serde(default)]
    pub requires_coupon: bool,
    #[serde(default)]
    pub bogo: bool,
    /// Retailer id this offer came from: "publix", "kroger", and so on.
    #[serde(default)]
    pub retailer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchItem {
    pub id: String,
    pub name: String,
    /// "product" follows one exact ad card; "keywords" matches any ad item.
    #[serde(default = "default_watch_kind")]
    pub kind: String,
    pub tokens: Vec<String>,
    #[serde(default)]
    pub created_at: String,
}

fn default_watch_kind() -> String {
    "keywords".into()
}

/// One saved ad week in which a product appeared.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductWeek {
    pub retailer: String,
    pub label: String,
    pub end_date: String,
    pub deal: String,
    pub saving: String,
    pub bogo: bool,
}

/// Everything the archive remembers about one product, newest week first.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductHistory {
    pub key: String,
    pub retailer: String,
    pub title: String,
    pub brand: String,
    pub department: String,
    pub image_url: String,
    pub weeks_seen: usize,
    pub in_current: bool,
    pub current_deal: String,
    pub current_saving: String,
    pub best_saving: Option<String>,
    pub weeks: Vec<ProductWeek>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AdInfo {
    /// Empty in ads archived before retailers existed, which means Publix.
    #[serde(default)]
    pub retailer: String,
    pub label: String,
    pub start_date: String,
    pub end_date: String,
    pub store_number: String,
    pub fetched_at: String,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdSummary {
    pub id: String,
    pub retailer: String,
    pub label: String,
    pub store_number: String,
    pub end_date: String,
    pub fetched_at: String,
    pub total: usize,
    pub bytes: u64,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdsInfo {
    pub count: usize,
    pub total_bytes: u64,
    pub file_path: String,
    pub ads: Vec<AdSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    #[serde(flatten)]
    pub item: BogoItem,
    pub matched_watch_ids: Vec<String>,
    pub matched_watch_names: Vec<String>,
}

/// A retailer as the frontend draws it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetailerInfo {
    pub id: String,
    pub name: String,
    /// "publix", "feed" or "keyword".
    pub kind: String,
    /// "none", "optional" or "required".
    pub store_hint: String,
    pub note: String,
    pub enabled: bool,
    pub store_id: String,
    pub store_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub version: String,
    /// Base URL the frontend uses to reach the local image cache.
    pub image_base: String,
    pub settings: Settings,
    pub watchlist: Vec<WatchItem>,
    pub items: Vec<ItemView>,
    /// Every current ad, one per retailer that returned offers.
    pub ads: Vec<AdInfo>,
    pub retailers: Vec<RetailerInfo>,
    pub last_checked: Option<String>,
    pub last_checked_label: String,
    pub error: Option<String>,
    pub refreshing: bool,
    pub matches: usize,
    pub db: crate::db::DbInfo,
}

/// A Publix store offered by the store finder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreResult {
    pub store_number: String,
    pub name: String,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub distance: Option<f64>,
}

/// Newest release on GitHub, used by the update check.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub url: String,
    pub notes: String,
}
