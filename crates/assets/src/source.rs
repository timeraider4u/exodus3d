use crate::{AssetError, AssetPath};

/// Somewhere assets can be loaded from.
///
/// The future returned by [`load`](Self::load) is not required to be `Send`,
/// because browser futures are not. Engine code drives it on its own loop.
#[allow(async_fn_in_trait)]
pub trait AssetSource {
    /// Loads the whole asset at `path`.
    async fn load(&self, path: &AssetPath) -> Result<Vec<u8>, AssetError>;
}
