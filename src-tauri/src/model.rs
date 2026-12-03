use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchItem {
    pub id: String,
    pub name: String,
    pub tokens: Vec<String>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AdInfo {
    pub label: String,
    pub start_date: String,
    pub end_date: String,
    pub store_number: String,
    pub fetched_at: String,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    #[serde(flatten)]
    pub item: BogoItem,
    pub matched_watch_ids: Vec<String>,
    pub matched_watch_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub version: String,
    pub settings: Settings,
    pub watchlist: Vec<WatchItem>,
    pub items: Vec<ItemView>,
    pub ad: Option<AdInfo>,
    pub last_checked: Option<String>,
    pub last_checked_label: String,
    pub error: Option<String>,
    pub refreshing: bool,
    pub matches: usize,
}
