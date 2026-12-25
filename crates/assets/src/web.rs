use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::{AssetError, AssetPath, AssetSource};

/// The HTTP status of a missing file.
const HTTP_NOT_FOUND: u16 = 404;

/// Assets fetched over HTTP in a browser, below a base URL.
///
/// The asset path is appended to the base URL, so `base_url` is usually the
/// folder the page was served from, such as `assets/`.
#[derive(Debug, Clone)]
pub struct WebSource {
    base_url: String,
}

impl WebSource {
    /// Fetches assets from below `base_url`.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
        }
    }

    fn url(&self, path: &AssetPath) -> String {
        let base = self.base_url.trim_end_matches('/');
        if base.is_empty() {
            path.to_string()
        } else {
            format!("{base}/{path}")
        }
    }
}

impl AssetSource for WebSource {
    async fn load(&self, path: &AssetPath) -> Result<Vec<u8>, AssetError> {
        let failed = |what: &str, err: JsValue| AssetError::Read {
            path: path.clone(),
            message: format!("{what}: {err:?}"),
        };
        let window = web_sys::window().ok_or_else(|| AssetError::Read {
            path: path.clone(),
            message: "no browser window to fetch from".to_owned(),
        })?;
        let response = JsFuture::from(window.fetch_with_str(&self.url(path)))
            .await
            .map_err(|err| failed("fetch failed", err))?;
        let response: web_sys::Response = response
            .dyn_into()
            .map_err(|err| failed("fetch gave no response", err))?;
        if response.status() == HTTP_NOT_FOUND {
            return Err(AssetError::NotFound(path.clone()));
        }
        if !response.ok() {
            return Err(AssetError::Read {
                path: path.clone(),
                message: format!("HTTP status {}", response.status()),
            });
        }
        let body = response
            .array_buffer()
            .map_err(|err| failed("cannot read body", err))?;
        let body = JsFuture::from(body)
            .await
            .map_err(|err| failed("cannot read body", err))?;
        Ok(js_sys::Uint8Array::new(&body).to_vec())
    }
}
