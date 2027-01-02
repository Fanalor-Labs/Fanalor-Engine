//! `cargo xtask new-game <name>`: a game crate in this workspace's
//! `games/`, ready to play, to open in the editor, and to package — or,
//! with `--standalone`, a workspace of its own ([`standalone`]).
//!
//! A game and the editor that plays it must be built from one workspace —
//! cargo hashes a path dependency by its path from the workspace's root,
//! and the engine's types with it — or the editor's stamp refuses the
//! game's library (`fanalor_core::game::stamp`). In the engine's
//! workspace, `games/*` is a member glob, so the new crate builds at once
//! beside the editor; a standalone one builds the editor in its own.

mod engine_assets;
mod reserved;
pub mod standalone;
mod taken;
mod title;

use std::path::{Path, PathBuf};

pub use taken::Taken;

/// Which defaults a new game starts from: a 2D scene and a game walking
/// and jumping a character seen from the side, or a 3D scene and a game
/// walking a character under a camera rig. Only the defaults: nothing in
/// the game records which it was made with, so a 2D game may add 3D
/// scenes and a 3D game 2D ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dimension {
    /// `cargo xtask new-game NAME`.
    #[default]
    D2,
    /// `cargo xtask new-game NAME --3d`.
    D3,
}

/// The template's text files both dimensions share, and where each goes in
/// the new crate.
const SHARED: [(&str, &str); 6] = [
    ("Cargo.toml", include_str!("../template/Cargo.toml.tpl")),
    ("src/main.rs", include_str!("../template/main.rs.tpl")),
    ("src/start.rs", include_str!("../template/start.rs.tpl")),
    ("tests/lobby.rs", include_str!("../template/lobby.rs.tpl")),
    ("build.ron", include_str!("../template/build.ron.tpl")),
    ("README.md", include_str!("../template/README.md.tpl")),
];

/// The 2D defaults: a game walking and jumping a side-view character, its
/// scene, and its test.
const TEMPLATE_2D: [(&str, &str); 3] = [
    ("src/lib.rs", include_str!("../template/lib.rs.tpl")),
    ("tests/plugin.rs", include_str!("../template/plugin.rs.tpl")),
    (
        "assets/scenes/main.ron",
        include_str!("../template/main.ron.tpl"),
    ),
];

/// The 3D defaults: a game walking a character where the camera looks, its
/// scene and its test; the input map with the look actions, the render
/// settings drawing bodies between their steps, and the editor opening in
/// the 3D view.
const TEMPLATE_3D: [(&str, &str); 6] = [
    ("src/lib.rs", include_str!("../template/3d/lib.rs.tpl")),
    (
        "tests/plugin.rs",
        include_str!("../template/3d/plugin.rs.tpl"),
    ),
    (
        "assets/scenes/main.ron",
        include_str!("../template/3d/main.ron.tpl"),
    ),
    (
        "assets/default.input.ron",
        include_str!("../template/3d/default.input.ron.tpl"),
    ),
    (
        "assets/default.render.ron",
        include_str!("../template/3d/default.render.ron.tpl"),
    ),
    ("editor.ron", include_str!("../template/3d/editor.ron.tpl")),
];

/// The engine's own assets every game starts with: the sorting layers and
/// audio buses the loop reads by convention, the default font and its
/// licence, and the options and lobby screens (`fanalor_core::options`,
/// `fanalor_core::lobby`) to open from a menu.
const COPIED: [&str; 6] = [
    "default.layers.ron",
    "default.buses.ron",
    "fonts/Ubuntu-Light.ttf",
    "fonts/UFL.txt",
    "prefabs/options.prefab.ron",
    "prefabs/lobby.prefab.ron",
];

/// The engine's assets a 2D game adds: its input map, and a texture for the
/// player. (A 3D game's input map is the template's, with look actions.)
const COPIED_2D: [&str; 2] = ["default.input.ron", "sprites/checker.png"];

/// The engine's assets a 3D game adds: the 2D game's texture, unused by the
/// 3D scene, so a 2D scene made from the 2D game's — its first scene as it
/// is, a menu — finds its sprite in a 3D game too, 710 bytes; and a ground of
/// layers to lay under a level (stage 189), which the scene does not name.
const COPIED_3D: [&str; 8] = [
    "sprites/checker.png",
    "materials/ground.material.ron",
    "materials/ground.wgsl",
    "textures/ground/earth.png",
    "textures/ground/grass.png",
    "textures/ground/rock.png",
    "textures/ground/sand.png",
    "textures/ground/weights.png",
];

impl Dimension {
    /// The text files a game of this dimension is made of.
    fn files(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let own: &[(&str, &str)] = match self {
            Self::D2 => &TEMPLATE_2D,
            Self::D3 => &TEMPLATE_3D,
        };
        SHARED.into_iter().chain(own.iter().copied())
    }

    /// Refuses a game whose type would collide with a name the code beside
    /// it spells — an import, the template's own `Player`, the prelude's
    /// `Default` ([`reserved`]).
    fn refuses(self, names: &Names) -> Result<(), String> {
        let reserved = reserved::reserved(self.files().map(|(_, text)| text));
        if !reserved.contains(names.type_name.as_str()) {
            return Ok(());
        }
        let (package, type_name) = (&names.package, &names.type_name);
        let dimension = match self {
            Self::D2 => "2D",
            Self::D3 => "3D",
        };
        Err(format!(
            "`{package}` would call the game's type `{type_name}`, a name the {dimension} template's code already uses; choose another name"
        ))
    }

    /// The engine's assets copied into a game of this dimension.
    fn copied(self) -> impl Iterator<Item = &'static str> {
        let own: &[&str] = match self {
            Self::D2 => &COPIED_2D,
            Self::D3 => &COPIED_3D,
        };
        COPIED.into_iter().chain(own.iter().copied())
    }
}

/// What a new game is called, three ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    /// The package: `my-game`.
    pub package: String,
    /// The crate as Rust names it: `my_game`.
    pub krate: String,
    /// The game's type: `MyGame`.
    pub type_name: String,
    /// What the window and the build are called: `My Game`, or as given.
    pub title: String,
}

impl Names {
    /// Checks `package` is a name cargo and Rust both take, and derives the
    /// rest from it.
    pub fn new(package: &str, title: Option<&str>) -> Result<Self, String> {
        let starts_well = package
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase());
        let well_formed = package
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !starts_well || !well_formed || package.ends_with('-') || package.contains("--") {
            return Err(format!(
                "`{package}` is not a game name: lowercase letters, digits and single dashes, starting with a letter"
            ));
        }
        if let Some(title) = title {
            title::refuses(title)?;
        }
        let words: Vec<&str> = package.split('-').collect();
        let capital = |word: &str| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        };
        // Whether the template's code already uses it is the dimension's
        // to say (`Dimension::refuses`, from `create`).
        let type_name: String = words.iter().map(|w| capital(w)).collect();
        Ok(Self {
            krate: package.replace('-', "_"),
            title: title.map_or_else(
                || {
                    words
                        .iter()
                        .map(|w| capital(w))
                        .collect::<Vec<_>>()
                        .join(" ")
                },
                str::to_owned,
            ),
            package: package.to_owned(),
            type_name,
        })
    }

    /// `template` with the names in, and each of `extra`'s placeholders
    /// (`{{game_dir}}`, …) replaced by its text first. The title is
    /// `{{title_literal}}` inside a Rust, RON or TOML string literal,
    /// escaped for it, and `{{title}}` as it is everywhere else — comments
    /// and Markdown — which [`title::refuses`] keeps to one line with no
    /// placeholder in it.
    fn fill(&self, template: &str, extra: &[(&str, &str)]) -> String {
        let template = extra
            .iter()
            .fold(template.to_owned(), |text, (placeholder, value)| {
                text.replace(placeholder, value)
            });
        template
            .replace("{{package}}", &self.package)
            .replace("{{crate}}", &self.krate)
            .replace("{{type}}", &self.type_name)
            .replace("{{title_literal}}", &escape(&self.title))
            .replace("{{title}}", &self.title)
    }
}

/// `title` as it can stand inside a Rust and a RON string literal.
fn escape(title: &str) -> String {
    title.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Writes the game `names` describes into `workspace/games/<package>`, from
/// `dimension`'s defaults, with the engine's starting assets. Refuses, before writing anything, a name `taken`
/// holds ([`Taken::read`]), rather than writing a game that breaks the
/// workspace; a name whose type the template's code already uses, rather
/// than writing a game that does not compile; and a folder that is there
/// already, rather than writing over a game.
pub fn create(
    workspace: &Path,
    names: &Names,
    dimension: Dimension,
    taken: &Taken,
) -> Result<PathBuf, String> {
    let dir = free_folder(workspace, names)?;
    taken.refuses(&names.package)?;
    dimension.refuses(names)?;
    let game_dir = format!("games/{}", names.package);
    for (path, template) in dimension.files() {
        write(
            &dir.join(path),
            &names.fill(template, &[("{{game_dir}}", &game_dir)]),
        )?;
    }
    copy_assets(&dir, dimension)?;
    Ok(dir)
}

/// Writes the engine's assets `dimension` starts with into `game/assets`.
fn copy_assets(game: &Path, dimension: Dimension) -> Result<(), String> {
    for path in dimension.copied() {
        let bytes = engine_assets::bytes(path)
            .ok_or_else(|| format!("the engine's {path} is not built into the template"))?;
        write_bytes(&game.join("assets").join(path), bytes)?;
    }
    Ok(())
}

/// Where the game `names` describes goes, `workspace/games/<package>`,
/// unless something is there already. Asked before [`Taken::read`] too: a
/// folder in `games/` with no `Cargo.toml` is a member cargo cannot load,
/// and this says why better than `cargo metadata`'s failure would.
pub fn free_folder(workspace: &Path, names: &Names) -> Result<PathBuf, String> {
    let dir = workspace.join("games").join(&names.package);
    if dir.exists() {
        return Err(format!("{} is there already", dir.display()));
    }
    Ok(dir)
}

fn create_parent(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(parent) => std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display())),
        None => Ok(()),
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    write_bytes(path, text.as_bytes())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    create_parent(path)?;
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// What to do next, for the terminal.
pub fn next_steps(names: &Names) -> String {
    let package = &names.package;
    format!(
        "made games/{package}\n\n  cargo run -p {package}\n  cargo build -p fanalor-editor -p {package}\n  cargo run -p fanalor-editor -- --game games/{package}/build.ron scenes/main.ron"
    )
}

#[cfg(test)]
mod tests;
