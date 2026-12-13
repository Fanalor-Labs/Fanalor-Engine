//! The workspace's own shipped assets — its fonts above all — copied into
//! a test's asset root.

use std::path::Path;

/// The default font the workspace ships, for tests that lay out text.
pub const BUNDLED_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/Ubuntu-Light.ttf"
);

/// Copies [`BUNDLED_FONT`] to `root/relative`, creating its directory.
pub fn copy_bundled_font(root: &Path, relative: &str) {
    let target = root.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).expect("the font's directory writes");
    }
    std::fs::copy(BUNDLED_FONT, target).expect("the bundled font copies");
}

/// The Noto faces the workspace ships beside the default, by asset path:
/// what shaping and fallback tests lay Arabic, Devanagari and Hebrew out in.
pub const NOTO_ARABIC: &str = "fonts/NotoSansArabic-Regular.ttf";
/// See [`NOTO_ARABIC`].
pub const NOTO_DEVANAGARI: &str = "fonts/NotoSansDevanagari-Regular.ttf";
/// See [`NOTO_ARABIC`].
pub const NOTO_HEBREW: &str = "fonts/NotoSansHebrew-Regular.ttf";

/// Copies the workspace's own `assets/<relative>` to `root/<relative>`,
/// creating its directory.
pub fn copy_workspace_asset(root: &Path, relative: &str) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets")
        .join(relative);
    let target = root.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).expect("the asset's directory writes");
    }
    std::fs::copy(&source, target).unwrap_or_else(|e| panic!("{} copies: {e}", source.display()));
}
