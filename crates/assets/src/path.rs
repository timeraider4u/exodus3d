use std::fmt;

use crate::AssetError;

/// A checked, relative path to an asset, such as `textures/stone.png`.
///
/// Segments are separated by `/`, and each one uses only ASCII letters,
/// digits, `.`, `_` and `-`, so the same name works on every file system and
/// in a URL without escaping. A path can never leave its source: absolute
/// paths, empty segments, `.` and `..` are rejected.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetPath(String);

impl AssetPath {
    /// Checks `path` and wraps it.
    pub fn new(path: &str) -> Result<Self, AssetError> {
        let invalid = |reason| AssetError::InvalidPath {
            path: path.to_owned(),
            reason,
        };
        if path.is_empty() {
            return Err(invalid("the path is empty"));
        }
        if path.starts_with('/') {
            return Err(invalid("the path must be relative"));
        }
        for segment in path.split('/') {
            match segment {
                "" => return Err(invalid("the path has an empty segment")),
                "." | ".." => return Err(invalid("`.` and `..` are not allowed")),
                _ => {}
            }
            let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
            if !segment.chars().all(allowed) {
                return Err(invalid(
                    "only ASCII letters, digits, `.`, `_`, `-` and `/` are allowed",
                ));
            }
        }
        Ok(Self(path.to_owned()))
    }

    /// The path as text, with `/` separators.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path's segments, in order.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// The text after the last `.` in the file name, if there is one.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        let name = self.segments().last()?;
        name.rsplit_once('.')
            .map(|(_, ext)| ext)
            .filter(|ext| !ext.is_empty())
    }
}

impl fmt::Display for AssetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<&str> for AssetPath {
    type Error = AssetError;

    fn try_from(path: &str) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_relative_paths() {
        for ok in [
            "a.png",
            "levels/arena-1/map.glb",
            "x/y_z/.hidden",
            "UPPER/lower.Ext",
        ] {
            assert_eq!(AssetPath::new(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn rejects_paths_that_could_escape_or_differ() {
        for bad in [
            "",
            "/abs",
            "a//b",
            "a/",
            "./a",
            "a/../b",
            "..",
            "a\\b",
            "C:/x",
            "with space",
            "ümlaut",
            "a/b?c",
            "%2e%2e",
        ] {
            assert!(AssetPath::new(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn extension_of_file_name_only() {
        assert_eq!(
            AssetPath::new("a.b/c.png").unwrap().extension(),
            Some("png")
        );
        assert_eq!(AssetPath::new("a.b/c").unwrap().extension(), None);
        assert_eq!(AssetPath::new("c.").unwrap().extension(), None);
    }
}
