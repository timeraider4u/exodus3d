//! The page address's say in how a game runs in a browser.

use render::wgpu;

/// The query field that picks the graphics interface, as in
/// `index.html?backend=webgl2`.
const BACKEND_FIELD: &str = "backend";

/// The graphics interfaces to try for a page address's query, such as
/// `?backend=webgl2`. `webgl2` or `webgpu` keeps to one, which helps to
/// test both in one browser. Without it WebGPU is used where the browser
/// has it, and WebGL2 elsewhere.
pub(crate) fn backends(query: &str) -> wgpu::Backends {
    match query_value(query, BACKEND_FIELD).as_deref() {
        Some("webgl2") => wgpu::Backends::GL,
        Some("webgpu") => wgpu::Backends::BROWSER_WEBGPU,
        _ => wgpu::Backends::GL | wgpu::Backends::BROWSER_WEBGPU,
    }
}

/// The value of `field` in a query such as `?a=1&backend=webgl2`, in
/// lower case.
fn query_value(query: &str, field: &str) -> Option<String> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == field)
        .map(|(_, value)| value.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_found_by_name() {
        assert_eq!(
            query_value("?a=1&backend=WebGL2", "backend").as_deref(),
            Some("webgl2")
        );
        assert_eq!(query_value("?backend", "backend"), None);
        assert_eq!(query_value("", "backend"), None);
    }

    #[test]
    fn the_query_picks_the_backend() {
        assert_eq!(backends("?backend=webgl2"), wgpu::Backends::GL);
        assert_eq!(backends("?backend=webgpu"), wgpu::Backends::BROWSER_WEBGPU);
        let both = wgpu::Backends::GL | wgpu::Backends::BROWSER_WEBGPU;
        assert_eq!(backends("?backend=vulkan"), both);
        assert_eq!(backends(""), both);
    }
}
