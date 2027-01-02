//! Which engines a new project may be made for.
//!
//! What this library writes — the template's code and scenes, the assets
//! copied from the engine — is its own engine's. An engine of another minor
//! need not read it: 0.6 refuses a scene of 0.7's format. Nor need an older
//! patch of the same minor, which lacks what a later one added: the
//! template has called `android_main!` since 0.6.5. So
//! `template/since.txt` says the first engine the template is for, the
//! release it last changed in, and every engine but that one and the later
//! patches of its minor is refused with what to use instead.
//!
//! The file is ahead of the workspace's version while a release is being
//! built: between 0.6.6 and 0.7.0 the version is 0.6.6 and the template
//! 0.7.0's. A test pins it beside a digest of the template, and
//! `cargo xtask release-check` holds it to the release's minor.

use std::cmp::max;
use std::path::Path;

use toml_edit::{DocumentMut, Item};

use super::Engine;
use crate::version::Version;

/// Where an engine's checkout says which engine its template is for. One
/// from before 0.7 has no such file.
const SINCE_FILE: &str = "crates/fanalor-build/template/since.txt";

/// This build's.
const SINCE: &str = include_str!("../../../template/since.txt");

/// The first release a standalone project can be made on (stage 184).
const FIRST: Version = Version {
    major: 0,
    minor: 6,
    patch: 0,
    pre: None,
};

/// A crate every engine a project can be made on has: what tells its
/// checkout from a game's folder, a Cargo workspace with a version too.
const ENGINE_CRATE: &str = "fanalor-core";

/// `text` as a version, without the build metadata it may end in
/// (`0.7.0+studio`), which orders nothing.
fn number(text: &str) -> Option<Version> {
    Version::parse_number(text.split('+').next()?)
}

/// An engine tree as its own files name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tree {
    /// The workspace's version: the last release, until the next one's
    /// pull request.
    version: Version,
    /// The first engine its template is for.
    since: Version,
}

impl Tree {
    /// The one this library was built from.
    pub(super) fn this() -> Self {
        Self {
            version: number(env!("CARGO_PKG_VERSION")).expect("cargo takes semver versions only"),
            since: Version::parse_number(SINCE.trim()).expect("since.txt is X.Y.Z, by a test"),
        }
    }

    /// The one checked out at `root`.
    fn checked_out(root: &Path) -> Result<Self, String> {
        let engine_crate = root.join("crates").join(ENGINE_CRATE).join("Cargo.toml");
        if !engine_crate.is_file() {
            return Err(format!(
                "{} is not the engine's: it has no crate {ENGINE_CRATE} ({} is not there)",
                root.display(),
                engine_crate.display()
            ));
        }
        let manifest = root.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| format!("cannot read the engine's {}: {e}", manifest.display()))?;
        let version = text
            .trim_start_matches('\u{feff}')
            .parse::<DocumentMut>()
            .ok()
            .and_then(|document| {
                let package = document.get("workspace")?.get("package")?;
                number(package.get("version").and_then(Item::as_str)?)
            })
            .ok_or_else(|| {
                format!(
                    "{} gives the engine no version: [workspace.package] has no X.Y.Z",
                    manifest.display()
                )
            })?;
        let file = root.join(SINCE_FILE);
        let since = match std::fs::read_to_string(&file) {
            Ok(text) => Version::parse_number(text.trim())
                .ok_or_else(|| format!("{} holds no version (X.Y.Z)", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => version.clone(),
            Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
        };
        Ok(Self { version, since })
    }

    /// The oldest engine its template is for. Built as a pre-release of
    /// the one the template waits for, that pre-release: it has all the
    /// template uses.
    fn oldest(&self) -> &Version {
        let waited_for = self.version.pre.is_some() && self.version.release() == self.since;
        if waited_for {
            &self.version
        } else {
            &self.since
        }
    }

    /// The release it is, or is on its way to.
    pub(super) fn release(&self) -> &Version {
        max(&self.version, self.oldest())
    }

    /// Whether it is that release, and not a tree on its way there.
    pub(super) fn is_released(&self) -> bool {
        self.version == *self.release()
    }

    /// The engines its template is for, in words.
    fn engines(&self) -> String {
        let oldest = self.oldest();
        format!(
            "{oldest} and the later releases of {}.{}",
            oldest.major, oldest.minor
        )
    }

    /// Why `engine` may not read its template: `None` when it does.
    fn refusal(&self, engine: &Version) -> Option<String> {
        let oldest = self.oldest();
        let same_minor = (engine.major, engine.minor) == (oldest.major, oldest.minor);
        if same_minor && engine >= oldest {
            return None;
        }
        let engines = self.engines();
        if *engine < FIRST {
            return Some(format!(
                "a project of its own needs engine {FIRST} or later, and here it is {engines}"
            ));
        }
        let side = if engine < oldest { "older" } else { "newer" };
        Some(format!(
            "it is {side} than the engines new projects are made for here ({engines}), and may not read one"
        ))
    }

    /// [`super::refuses_engine`], for this tree's template.
    fn refuses(&self, engine: &Engine) -> Result<(), String> {
        match engine {
            Engine::Git { tag, .. } => {
                let version = tag.strip_prefix('v').and_then(number).ok_or_else(|| {
                    format!(
                        "`{tag}` is not a release's tag (vX.Y.Z), so whether that engine reads a new project cannot be told: check it out and take the engine from that folder"
                    )
                })?;
                match self.refusal(&version) {
                    Some(why) if version < FIRST => Err(format!("{tag}: {why}")),
                    Some(why) => Err(format!(
                        "{tag}: {why}. Make the project with {tag}'s own tools: the Fanalor Hub attached to that release, or `cargo xtask new-game` in a checkout of it"
                    )),
                    None => Ok(()),
                }
            }
            Engine::Path(root) => {
                let tree = Self::checked_out(root)?;
                let version = tree.release();
                match self.refusal(version) {
                    Some(why) if *version < FIRST => Err(format!(
                        "the engine in {} is {version}: {why}",
                        root.display()
                    )),
                    Some(why) => Err(format!(
                        "the engine in {} is {version}: {why}. Run that checkout's own `cargo xtask new-game`",
                        root.display()
                    )),
                    None => Ok(()),
                }
            }
        }
    }

    /// Refuses a tree whose release is not out as far as it knows.
    fn released(&self) -> Result<(), String> {
        if self.is_released() {
            return Ok(());
        }
        Err(format!(
            "this is a build from before {}, the release its new projects are for, so there is no tag to pin one to: take the engine from a checkout (`--engine-path <engine>`; in Fanalor Hub, under Advanced), or make the project with the newest release's own tools",
            self.release()
        ))
    }
}

/// Whether [`super::create`] would refuse `engine` for what it reads: a tag
/// or a checkout of another minor than the template is for, or of a patch
/// from before it, or a tag that names no version. The error says what to
/// make the project with instead. A tag is judged by its name alone: this
/// reads no network, and does not know whether it exists.
pub fn refuses_engine(engine: &Engine) -> Result<(), String> {
    Tree::this().refuses(engine)
}

/// The engines new projects are made for, in words: `v0.7.0 and the later
/// releases of 0.7`.
pub fn engines() -> String {
    Tree::this().engines()
}

impl Engine {
    /// [`Engine::release`], refused when this build is from before it: its
    /// template is a release's that was not out.
    pub fn released() -> Result<Self, String> {
        Tree::this().released()?;
        Ok(Self::release())
    }
}

#[cfg(test)]
mod tests;
