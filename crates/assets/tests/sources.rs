//! Loading through the public interface, as an engine crate would.

use assets::{AssetError, AssetPath, AssetSource, DiskSource, MemorySource};
use pollster::block_on;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

/// Engine code is written against the trait, not a concrete source.
async fn load_text(source: &impl AssetSource, at: &str) -> Result<String, AssetError> {
    let bytes = source.load(&path(at)).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[test]
fn memory_source_serves_and_reports_missing() {
    let source = MemorySource::new().with(path("a/b.txt"), "hello");
    assert_eq!(block_on(load_text(&source, "a/b.txt")).unwrap(), "hello");
    assert_eq!(
        block_on(source.load(&path("a/c.txt"))),
        Err(AssetError::NotFound(path("a/c.txt")))
    );
}

#[test]
fn disk_source_reads_below_its_root() {
    let root = std::env::temp_dir().join(format!("assets-test-{}", std::process::id()));
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub").join("x.bin"), [1u8, 2, 3]).unwrap();

    let source = DiskSource::new(&root);
    let loaded = block_on(source.load(&path("sub/x.bin")));
    let missing = block_on(source.load(&path("sub/none.bin")));
    std::fs::remove_dir_all(&root).unwrap();

    assert_eq!(loaded.unwrap(), vec![1, 2, 3]);
    assert_eq!(missing, Err(AssetError::NotFound(path("sub/none.bin"))));
}
