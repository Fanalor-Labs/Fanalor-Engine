//! The level each platform starts at.

use super::GraphicsQuality;

/// A browser says what it runs on by what points at the page: a finger,
/// coarse, on a phone or a tablet; a mouse or a trackpad on a computer, one
/// with a touch screen included, as the question is about the main one.
#[cfg(target_arch = "wasm32")]
pub(super) fn quality() -> GraphicsQuality {
    let fingers = web_sys::window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|query| query.matches());
    if fingers {
        GraphicsQuality::Low
    } else {
        GraphicsQuality::Medium
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn quality() -> GraphicsQuality {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        GraphicsQuality::Low
    } else {
        GraphicsQuality::High
    }
}
