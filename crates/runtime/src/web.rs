//! What only a browser has: the page, its address and the pointer lock.

use render::wgpu;
use winit::window::Window;

/// The graphics interfaces to try, from the page address (see
/// [`crate::page::backends`]).
pub(crate) fn backends() -> wgpu::Backends {
    let query = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    crate::page::backends(&query)
}

/// Whether the page holds the pointer lock.
pub(crate) fn pointer_locked() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.pointer_lock_element())
        .is_some()
}

/// Makes the canvas fill the page; winit then reports its real size.
pub(crate) fn fill_page(window: &Window) {
    use winit::platform::web::WindowExtWebSys;
    if let Some(canvas) = window.canvas() {
        let _ = canvas.set_attribute("style", "width: 100vw; height: 100vh; display: block");
        let _ = canvas.set_attribute("tabindex", "0");
        let _ = canvas.focus();
    }
}

/// The class of the paragraph that shows an error on the page, for the
/// page's style sheet.
const ERROR_CLASS: &str = "exodus3d-error";

/// Writes an error to the browser console, and on the page as a paragraph
/// of class `exodus3d-error`, so that a player sees why nothing runs.
pub(crate) fn report(error: &crate::RunError) {
    let text = error.to_string();
    web_sys::console::error_1(&text.as_str().into());
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if let (Ok(p), Some(body)) = (document.create_element("p"), document.body()) {
        p.set_class_name(ERROR_CLASS);
        p.set_text_content(Some(&text));
        let _ = body.append_child(&p);
    }
}
