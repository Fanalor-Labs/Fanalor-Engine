//! `cargo xtask new-game <name> --standalone <dir>`: a game in a workspace
//! of its own, taking the engine as a dependency — by its release's git
//! tag, or by a path to a checkout (`--engine-path`, for CI and engine
//! work).
//!
//! ```text
//! <dir>/
//!   Cargo.toml          the workspace: the engine's crates and the
//!                       third-party ones at the engine's versions, its profiles
//!   Cargo.lock          the engine's, so the game starts on its versions
//!   game/               the game, as `games/<name>` in the engine's workspace
//!   editor/             `<name>-editor`, the engine's editor built here: the
//!                       stamp accepts a library built in its own workspace only
//!   xtask/              `<name>-xtask`: `cargo xtask` dist, pack, pack-atlas,
//!                       migrate
//!   mcp/                `<name>-mcp`, the MCP server `.mcp.json` names
//!   .cargo/config.toml  the xtask alias; git fetches with the system's git
//!   .github/workflows/ci.yml, README.md, CLAUDE.md, .gitignore
//! ```
//!
//! Fyrox's shape (`fyrox-template` writes `game`, `editor` and `executor`
//! beside each other): Rust has no stable ABI, so the editor that loads a
//! game's library is built with it. A library function ([`create`]), so a
//! project manager makes the same workspace as `cargo xtask new-game`.

mod folder;
mod format;
mod lock;
mod made_for;
mod manifest;

use std::path::{Path, PathBuf};

pub use folder::{absolute, outside};
pub(super) use lock::ENGINE_LOCK;
pub use lock::{reseed_lock, reseed_lock_from};
pub use made_for::{engines, refuses_engine};

use super::{copy_assets, write, Dimension, Names, Taken};

/// Where a standalone game takes the engine from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    /// A git repository at a tag: a release, as a game ships against.
    Git {
        /// The repository: `https://github.com/…`.
        url: String,
        /// The tag: `v0.6.0`.
        tag: String,
    },
    /// A checkout of the engine on this machine, its root: CI, and a game
    /// developed beside an engine change.
    Path(PathBuf),
}

impl Engine {
    /// This engine's release: its repository at [`release_tag`].
    pub fn release() -> Self {
        Self::Git {
            url: env!("CARGO_PKG_REPOSITORY").to_owned(),
            tag: release_tag(),
        }
    }

    /// This engine with a path made absolute ([`absolute`]), so the
    /// workspace builds from wherever it is opened.
    fn absolute(&self) -> Result<Self, String> {
        Ok(match self {
            Self::Git { .. } => self.clone(),
            Self::Path(root) => Self::Path(absolute(root)?),
        })
    }
}

/// The tag the release this library is from is published under,
/// `v<version>` (docs/RELEASE.md). Built on the way to a release, once the
/// template is that one's, it is the release's to come, which has no tag
/// yet: [`Engine::released`] refuses it.
pub fn release_tag() -> String {
    let this = made_for::Tree::this();
    if this.is_released() {
        // As written: a fork's may end in build metadata.
        format!("v{}", env!("CARGO_PKG_VERSION"))
    } else {
        this.release().tag()
    }
}

/// The workspace's own files, beside the game, and where each goes. The
/// root `Cargo.toml` is [`manifest::root`]'s.
const WORKSPACE: [(&str, &str); 13] = [
    (
        "README.md",
        include_str!("../../template/standalone/README.md.tpl"),
    ),
    (
        "CLAUDE.md",
        include_str!("../../template/standalone/CLAUDE.md.tpl"),
    ),
    (
        ".gitignore",
        include_str!("../../template/standalone/gitignore.tpl"),
    ),
    (
        ".cargo/config.toml",
        include_str!("../../template/standalone/cargo-config.toml.tpl"),
    ),
    (
        ".mcp.json",
        include_str!("../../template/standalone/mcp.json.tpl"),
    ),
    (
        ".github/workflows/ci.yml",
        include_str!("../../template/standalone/ci.yml.tpl"),
    ),
    (
        "editor/Cargo.toml",
        include_str!("../../template/standalone/editor/Cargo.toml.tpl"),
    ),
    (
        "editor/src/main.rs",
        include_str!("../../template/standalone/editor/main.rs.tpl"),
    ),
    (
        "editor/tests/play.rs",
        include_str!("../../template/standalone/editor/play.rs.tpl"),
    ),
    (
        "xtask/Cargo.toml",
        include_str!("../../template/standalone/xtask/Cargo.toml.tpl"),
    ),
    (
        "xtask/src/main.rs",
        include_str!("../../template/standalone/xtask/main.rs.tpl"),
    ),
    (
        "mcp/Cargo.toml",
        include_str!("../../template/standalone/mcp/Cargo.toml.tpl"),
    ),
    (
        "mcp/src/main.rs",
        include_str!("../../template/standalone/mcp/main.rs.tpl"),
    ),
];

/// The game's README: the in-workspace one's commands name the engine's
/// workspace; the workspace's README has this one's.
const GAME_README: &str = include_str!("../../template/standalone/game-README.md.tpl");

/// The folder the game is in, and what its `build.ron` and `main.rs` say
/// `dist` is given.
const GAME_DIR: &str = "game";

/// The workspace's members beside the game, each its folder and the
/// suffix of its package: `editor/` is `<game>-editor` ([`member_package`]).
///
/// Named after the game so that no two games' workspaces have a package of
/// the same name: cargo keys a member's build files by its name and its
/// path in the workspace, so a build directory shared between projects
/// (`build.build-dir`) would rebuild same-named members back and forth, and
/// on Windows a running editor's executable, hard-linked from that
/// directory, would keep another project's `editor` from being linked.
pub const MEMBERS: [&str; 3] = ["editor", "xtask", "mcp"];

/// The package (and binary) of `member`, one of [`MEMBERS`], in the game
/// `names` describes: `my-game` and `editor` give `my-game-editor`.
pub fn member_package(names: &Names, member: &str) -> String {
    format!("{}-{member}", names.package)
}

/// Whether `create` would refuse the game `names` describes for its name:
/// a name the workspace's dependencies take ([`Taken::standalone`]), one
/// whose member packages ([`member_package`]) one of them takes —
/// `fanalor` would make its editor `fanalor-editor` — or one whose type the
/// dimension's template code uses. The error says what takes it. For a
/// project manager to check a name before it asks for a folder.
pub fn refuses(names: &Names, dimension: Dimension) -> Result<(), String> {
    let taken = Taken::standalone();
    taken.refuses(&names.package)?;
    for member in MEMBERS {
        let package = member_package(names, member);
        taken.refuses(&package).map_err(|e| {
            format!(
                "`{}`'s {member} would be the package `{package}`: {e}",
                names.package
            )
        })?;
    }
    dimension.refuses(names)
}

/// Writes the game `names` describes, from `dimension`'s defaults, as a
/// workspace of its own at `dir`, taking the engine from `engine` (a
/// relative path made absolute), and formats its Rust as `cargo fmt`
/// would (best effort, logged). Its `Cargo.lock` is the engine's: this
/// release's, or a checkout's own; for another tag none is written, and
/// cargo resolves afresh (logged). Refuses, writing nothing, a folder that
/// is there already or inside the engine's checkout ([`outside`]), a name
/// [`refuses`] refuses, an engine that may not read what it writes
/// ([`refuses_engine`]), and an engine path with no engine crate where the
/// workspace needs one.
pub fn create(
    dir: &Path,
    names: &Names,
    dimension: Dimension,
    engine: &Engine,
) -> Result<PathBuf, String> {
    if dir.exists() {
        return Err(format!("{} is there already", dir.display()));
    }
    let engine = &engine.absolute()?;
    if let Engine::Path(root) = engine {
        outside(dir, root)?;
    }
    refuses(names, dimension)?;
    refuses_engine(engine)?;
    let root = manifest::root(&manifests(dimension), engine)?;
    let engine_lock = lock::of(engine)?;
    let owned = placeholders(dimension, engine);
    let extra: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();

    write(&dir.join("Cargo.toml"), &names.fill(&root.text, &extra))?;
    match engine_lock {
        Some(lock) => write(&dir.join("Cargo.lock"), &lock)?,
        None => log::warn!(
            "no Cargo.lock for {}: this build of fanalor-build carries {}'s; cargo resolves the game's dependencies afresh",
            dir.display(),
            release_tag()
        ),
    }
    let mut rust = Vec::new();
    for (path, template) in WORKSPACE {
        let file = dir.join(path);
        write(&file, &names.fill(template, &extra))?;
        rust.extend(Some(file).filter(|f| format::is_rust(f)));
    }
    let game = dir.join(GAME_DIR);
    for (path, template) in dimension.files() {
        let template = if path == "README.md" {
            GAME_README
        } else {
            template
        };
        let file = game.join(path);
        write(&file, &names.fill(template, &extra))?;
        rust.extend(Some(file).filter(|f| format::is_rust(f)));
    }
    copy_assets(&game, dimension)?;
    format::files(&rust, &root.edition);
    Ok(dir.to_path_buf())
}

/// Every member's manifest template: what the root's dependencies are
/// read from.
fn manifests(dimension: Dimension) -> Vec<&'static str> {
    dimension
        .files()
        .chain(WORKSPACE)
        .filter(|(path, _)| path.ends_with("Cargo.toml"))
        .map(|(_, text)| text)
        .collect()
}

/// The placeholders a standalone workspace's templates have beyond the
/// names.
fn placeholders(dimension: Dimension, engine: &Engine) -> Vec<(&'static str, String)> {
    let (walk, transform) = match dimension {
        Dimension::D2 => ("move_right", fanalor_scene::Transform2D::NAME),
        Dimension::D3 => ("move_up", fanalor_scene::Transform3D::NAME),
    };
    // The step names no release: the game is pinned to the tag it was made
    // on and moved later by rewriting the pins, not this text, so a release
    // named here would go stale.
    let (kind, pin, step) = match engine {
        Engine::Git { tag, .. } => (
            "tag",
            format!("`tag = \"{tag}\"`"),
            "In the root `Cargo.toml`, change the `tag` on every `fanalor-*` line to the new release's (`tag = \"vX.Y.Z\"`): they move together".to_owned(),
        ),
        Engine::Path(root) => (
            "path",
            "the engine's `path`".to_owned(),
            format!(
                "Check the new release out in the engine's checkout (`git checkout vX.Y.Z` in `{}`): every `fanalor-*` line of the root `Cargo.toml` names its crate there by its path",
                folder::toml_path(root)
            ),
        ),
    };
    let version = match engine {
        Engine::Git { tag, .. } => tag.trim_start_matches('v'),
        Engine::Path(_) => env!("CARGO_PKG_VERSION"),
    };
    vec![
        ("{{game_dir}}", GAME_DIR.to_owned()),
        ("{{walk}}", walk.to_owned()),
        ("{{transform}}", transform.to_owned()),
        ("{{engine_kind}}", kind.to_owned()),
        ("{{engine_pin}}", pin),
        ("{{engine_move}}", step),
        ("{{engine_url}}", env!("CARGO_PKG_REPOSITORY").to_owned()),
        ("{{engine_version}}", version.to_owned()),
    ]
}

/// What to do next, for the terminal.
pub fn next_steps(dir: &Path, names: &Names) -> String {
    let package = &names.package;
    format!(
        "made {}\n\n  cd {}\n  cargo run -p {package}\n  cargo build -p {package}-editor -p {package}\n  cargo run -p {package}-editor -- --game game/build.ron scenes/main.ron\n  cargo xtask dist",
        dir.display(),
        dir.display()
    )
}

#[cfg(test)]
mod tests;
