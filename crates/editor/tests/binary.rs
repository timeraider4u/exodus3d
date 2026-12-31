//! The `editor` program itself: without a display it says why it cannot
//! open its window and exits with a failure.

use std::process::Command;

#[test]
fn without_a_display_the_editor_says_why_and_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_editor"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .expect("the editor starts");
    assert!(!out.status.success(), "it fails");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("error: "), "it says why: {err}");
    assert!(err.contains("window"), "it names the window: {err}");
}
