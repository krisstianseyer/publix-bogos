//! The Android background worker's way into the retailer readers.
//!
//! WorkManager runs the worker in the app's own process, so the Kotlin side
//! calls back into Rust instead of carrying a second copy of every adapter:
//! one background check reads the same shops with the same code the app uses.

use crate::model::{BogoItem, Settings, WatchItem};
use crate::retailers::{self, Ctx, Kind};
use jni::objects::{JClass, JString};

/// What one check found, plus the retailers that could not be read.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    items: Vec<BogoItem>,
    errors: Vec<String>,
    /// Retailer id to display name, so the worker keeps no list of its own.
    shops: std::collections::BTreeMap<&'static str, &'static str>,
}

/// Every enabled retailer, read exactly the way `perform_refresh` reads them.
pub async fn check(settings: &Settings, watchlist: &[WatchItem]) -> CheckResult {
    let key = settings.scavio_api_key.trim().to_string();
    let zip = settings.postal_code.trim().to_string();
    let terms = retailers::search_terms(watchlist, 3);
    let mut items: Vec<BogoItem> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for spec in retailers::enabled(settings) {
        let shop = retailers::shop_store(settings, spec.id);
        let result = if spec.kind == Kind::Publix {
            if key.is_empty() {
                crate::api::fetch_weekly_ad(&settings.store_number).await
            } else {
                crate::scavio::fetch_weekly_ad(&key, &settings.store_number).await
            }
        } else {
            let ctx = Ctx {
                api_key: &key,
                store: &shop,
                zip: &zip,
                terms: &terms,
            };
            retailers::fetch(spec, &ctx).await
        };
        match result {
            Ok(list) => items.extend(list),
            Err(message) => errors.push(message),
        }
    }

    CheckResult {
        items,
        errors,
        shops: retailers::ALL
            .iter()
            .map(|spec| (spec.id, spec.name))
            .collect(),
    }
}

const EMPTY: &str = "{\"items\":[],\"errors\":[]}";

fn read(settings: &str, watchlist: &str) -> CheckResult {
    let settings: Settings = serde_json::from_str(settings).unwrap_or_default();
    let watchlist: Vec<WatchItem> = serde_json::from_str(watchlist).unwrap_or_default();
    tauri::async_runtime::block_on(check(&settings, &watchlist))
}

/// Called by `NativeCheck.fetchAll` in the Android worker. Returns the offers as
/// JSON so the Kotlin side only has to match them against the watchlist.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_krisstian_publixbogos_NativeCheck_fetchAll(
    mut env: jni::JNIEnv<'_>,
    _class: JClass<'_>,
    settings: JString<'_>,
    watchlist: JString<'_>,
) -> jni::sys::jstring {
    let settings = env
        .get_string(&settings)
        .map(String::from)
        .unwrap_or_default();
    let watchlist = env
        .get_string(&watchlist)
        .map(String::from)
        .unwrap_or_default();
    let body = serde_json::to_string(&read(&settings, &watchlist)).unwrap_or_else(|_| EMPTY.into());
    env.new_string(body)
        .map(|text| text.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
