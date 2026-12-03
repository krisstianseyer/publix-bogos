use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Product images are cached on disk under a hash of their remote URL, so the
/// webview only downloads an image once, no matter how often it is shown or how
/// often the app restarts.
pub struct ImageCache {
    dir: PathBuf,
    client: reqwest::Client,
}

/// Where the frontend points `<img>` tags. Windows serves custom schemes over
/// `http://<scheme>.localhost`.
pub fn base_url() -> &'static str {
    if cfg!(windows) || cfg!(target_os = "android") {
        "http://publiximg.localhost"
    } else {
        "publiximg://localhost"
    }
}

impl ImageCache {
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        let dir = app
            .path()
            .app_cache_dir()
            .map_err(|e| format!("Could not locate the cache folder: {e}"))?
            .join("images");
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create the image cache folder: {e}"))?;
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(6))
            .build()
            .map_err(|e| format!("Could not create the image client: {e}"))?;
        Ok(Self { dir, client })
    }

    /// The cached bytes for this URL, downloading and saving them on a miss.
    async fn bytes_for(&self, url: &str) -> Option<Vec<u8>> {
        let path = self.path_for(url);
        if let Ok(bytes) = fs::read(&path) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
        let bytes = self.download(url).await?;
        self.store(&path, &bytes);
        Some(bytes)
    }

    fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{}.{}", url_key(url), extension_for(url)))
    }

    fn store(&self, path: &Path, bytes: &[u8]) {
        // Write beside the target and rename, so a half-written file is never served.
        let temp = path.with_extension(format!(
            "{}.tmp{}",
            path.extension().and_then(|ext| ext.to_str()).unwrap_or("img"),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        if fs::write(&temp, bytes).is_ok() && fs::rename(&temp, path).is_err() {
            let _ = fs::remove_file(&temp);
        }
    }

    async fn download(&self, url: &str) -> Option<Vec<u8>> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return None;
        }
        let response = self
            .client
            .get(url)
            .header(
                header::ACCEPT,
                "image/avif,image/webp,image/apng,image/*,*/*;q=0.8",
            )
            .header(header::REFERER, "https://www.publix.com/")
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        if response.content_length().is_some_and(|len| len > MAX_IMAGE_BYTES) {
            return None;
        }
        let bytes = response.bytes().await.ok()?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_IMAGE_BYTES {
            return None;
        }
        // Never cache an error page or anything else that is not an image.
        content_type(&bytes)?;
        Some(bytes.to_vec())
    }
}

/// Serve one image request from the cache, downloading on a miss.
pub async fn serve(cache: &ImageCache, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(url) = query_value(request.uri().query(), "u") else {
        return empty(StatusCode::BAD_REQUEST);
    };
    if url.is_empty() {
        return empty(StatusCode::BAD_REQUEST);
    }
    match cache.bytes_for(&url).await {
        Some(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(
                header::CONTENT_TYPE,
                content_type(&bytes).unwrap_or("application/octet-stream"),
            )
            .header(header::CACHE_CONTROL, "public, max-age=604800")
            .body(bytes)
            .unwrap_or_else(|_| empty(StatusCode::INTERNAL_SERVER_ERROR)),
        None => empty(StatusCode::NOT_FOUND),
    }
}

fn empty(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Vec::new())
        .expect("a valid empty response")
}

fn query_value(query: Option<&str>, key: &str) -> Option<String> {
    for pair in query?.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            return decode(value);
        }
    }
    None
}

/// Percent-decode what `encodeURIComponent` produced on the frontend.
fn decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let high = (bytes[index + 1] as char).to_digit(16)?;
            let low = (bytes[index + 2] as char).to_digit(16)?;
            out.push((high * 16 + low) as u8);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn url_key(url: &str) -> String {
    let digest = Sha256::digest(url.trim().as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn extension_for(url: &str) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let ext = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "jpg",
        "png" => "png",
        "webp" => "webp",
        "gif" => "gif",
        "avif" => "avif",
        "bmp" => "bmp",
        "svg" => "svg",
        _ => "img",
    }
}

/// Identify the image format from its magic bytes.
fn content_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() > 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" {
            return Some("image/avif");
        }
    }
    if bytes.starts_with(b"BM") {
        return Some("image/bmp");
    }
    let start = bytes.iter().position(|byte| !byte.is_ascii_whitespace())?;
    if bytes[start..].starts_with(b"<svg") || bytes[start..].starts_with(b"<?xml") {
        return Some("image/svg+xml");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_an_encoded_url() {
        let encoded = "https%3A%2F%2Fexample.com%2Fa%3Fx%3D1%26y%3D2";
        assert_eq!(
            decode(encoded).as_deref(),
            Some("https://example.com/a?x=1&y=2")
        );
    }

    #[test]
    fn ignores_a_broken_escape() {
        assert_eq!(decode("abc%2"), None);
        assert_eq!(decode("abc%zz"), None);
    }

    #[test]
    fn finds_the_url_in_the_query() {
        assert_eq!(
            query_value(Some("a=1&u=https%3A%2F%2Fx.test%2Fa.jpg"), "u").as_deref(),
            Some("https://x.test/a.jpg")
        );
        assert_eq!(query_value(Some("a=1"), "u"), None);
        assert_eq!(query_value(None, "u"), None);
    }

    #[test]
    fn cache_key_depends_on_the_url() {
        assert_eq!(url_key("https://x.test/a.jpg"), url_key("https://x.test/a.jpg"));
        assert_ne!(url_key("https://x.test/a.jpg"), url_key("https://x.test/b.jpg"));
        assert_eq!(url_key("https://x.test/a.jpg").len(), 64);
    }

    #[test]
    fn keeps_a_safe_extension() {
        assert_eq!(extension_for("https://x.test/a.JPG?w=2"), "jpg");
        assert_eq!(extension_for("https://x.test/a.png#frag"), "png");
        assert_eq!(extension_for("https://x.test/no-extension"), "img");
        assert_eq!(extension_for("https://x.test/a.php"), "img");
    }

    #[test]
    fn sniffs_image_formats() {
        assert_eq!(content_type(&[0xff, 0xd8, 0xff, 0x00]), Some("image/jpeg"));
        assert_eq!(content_type(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(content_type(b"<svg xmlns"), Some("image/svg+xml"));
        assert_eq!(content_type(b"<html><body>nope"), None);
        assert_eq!(content_type(b""), None);
    }
}
