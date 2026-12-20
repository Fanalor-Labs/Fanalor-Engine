//! Projects on disk for the crate's tests.

use std::path::Path;

/// Writes a standalone project's files into `folder`, as 184's generator
/// writes them in shape: a root manifest naming two engine crates by
/// `engine_line`, `game/build.ron` naming the game `game`, and the
/// editor crate `<game>-editor`.
pub(crate) fn write_project(folder: &Path, game: &str, engine_line: &str) {
    let write = |path: &str, text: &str| {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("in a folder")).expect("folder");
        std::fs::write(path, text).expect("write");
    };
    write(
        "Cargo.toml",
        &format!(
            "[workspace]\nresolver = \"2\"\nmembers = [\"game\", \"editor\"]\n\n[workspace.dependencies]\nfanalor-core = {engine_line}\nfanalor-editor = {engine_line}\n"
        ),
    );
    write(
        "game/build.ron",
        &format!("(version: 1, name: \"My Game\", game: (package: \"{game}\"))"),
    );
    write(
        "editor/Cargo.toml",
        &format!("[package]\nname = \"{game}-editor\"\nversion = \"0.1.0\"\n"),
    );
}

/// `folder` as a `file://` URL that TOML and git both read on every
/// platform: `/` separators, and `file:///C:/…` for a Windows drive. A
/// URL written with `\` would be read by TOML as escapes (`\U…`, `\n…`).
pub(crate) fn file_url(folder: &Path) -> String {
    let path = folder.display().to_string().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}
