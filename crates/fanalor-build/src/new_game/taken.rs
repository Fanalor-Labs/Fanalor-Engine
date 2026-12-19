//! The names a new game cannot take: those the workspace already uses, and
//! those cargo, Windows or Rust forbid — Rust's keywords and its built-in
//! library's crates.
//!
//! A game is a package of this workspace (`games/*` is a member glob), so
//! its name is the package's, its library's (`my_game`), its binary's
//! (`my-game`) and its folder's (`games/my-game`), and some names break
//! more than the game:
//!
//! - two packages of one name: cargo refuses every command in the
//!   workspace;
//! - a binary another package has: both are written to one file, one over
//!   the other (cargo warns it "may become a hard error");
//! - a game named after a dependency its binary also links (`log`): two
//!   crates of one name there, and it does not build (E0464);
//! - any package the workspace depends on (`glam`): `cargo run -p glam`,
//!   the next step the task prints, cannot tell the two apart;
//! - a binary called after cargo's build directories (`deps`): cargo
//!   refuses the manifest, and with it every command in the workspace;
//! - a Windows device name (`con`): no folder or file of that name can be
//!   made there;
//! - a Rust keyword (`fn`, `self`, `gen`): the game's binary and tests name
//!   its library by it (`use fn::…`), and do not build;
//! - a crate of Rust's built-in library (`std`, `test`): the game's library
//!   stands for it in its binary and tests, which do not build.
//!
//! So a name is refused if a member package, library or binary uses it
//! (`cargo metadata`), a package in `Cargo.lock`, a dependency the
//! template's `Cargo.toml` gives every game ([`manifest`]), or a name cargo,
//! Windows or Rust forbids ([`forbidden`]).
//!
//! Names are compared as cargo and Rust fold them: lowercase, `-` as `_`.
//! A library's name is its package's with `_`, so a package `my_game`
//! would be a library `my_game` as `my-game`'s is; and a binary's debug
//! file on Windows is named with `_` too (`my_game.pdb` for `my-game`), so
//! two binaries apart only by `-` and `_` collide there.

mod forbidden;
pub(super) mod manifest;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

/// What uses each name the workspace, the template, cargo, Windows and
/// Rust take, by the name folded ([`fold`]).
#[derive(Debug, Clone, Default)]
pub struct Taken {
    by: BTreeMap<String, Vec<String>>,
    /// Rust's own names, refused for what the language makes of them rather
    /// than for what uses them.
    rust: BTreeMap<String, RustName>,
    /// The workspace's own packages, which `Cargo.lock` lists too.
    members: BTreeSet<String>,
    /// What could not be checked, for the terminal.
    warnings: Vec<String>,
}

/// What `cargo metadata --no-deps` says, as far as names go.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: String,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: String,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
}

/// Why Rust takes a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RustName {
    /// A strict keyword.
    Keyword,
    /// A reserved keyword.
    Reserved,
    /// A crate of the built-in library.
    BuiltIn,
}

/// The target kinds whose name a game's library or binary would share an
/// output with. Tests, benches, examples and build scripts are built apart
/// per package.
const LIBRARY_KINDS: [&str; 6] = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];

impl Taken {
    /// What any workspace takes: the names cargo forbids a binary, Windows
    /// a file and Rust a crate the template's code names, and the
    /// dependencies the template's `Cargo.toml` gives every game, in either
    /// dimension.
    pub(super) fn always() -> Self {
        let mut taken = Self::default();
        for name in forbidden::CARGO_BUILD_DIRECTORIES {
            taken.add(name, format!("cargo's build directory `{name}`"));
        }
        for name in forbidden::windows_devices() {
            let device = name.to_ascii_uppercase();
            taken.add(&name, format!("the Windows device name `{device}`"));
        }
        let rust = [
            (forbidden::RUST_KEYWORDS.as_slice(), RustName::Keyword),
            (&forbidden::RUST_RESERVED_KEYWORDS, RustName::Reserved),
            (&forbidden::BUILT_IN_CRATES, RustName::BuiltIn),
        ];
        for (names, why) in rust {
            for name in names {
                taken.rust.insert(fold(name), why);
            }
        }
        for dimension in [super::Dimension::D2, super::Dimension::D3] {
            for (path, text) in dimension.files() {
                if path != "Cargo.toml" {
                    continue;
                }
                let dependencies = manifest::dependencies(text)
                    .expect("the template's Cargo.toml is TOML (pinned by its tests)");
                for dependency in dependencies {
                    let what = format!("the template's dependency `{dependency}`");
                    taken.add(&dependency, what);
                }
            }
        }
        taken
    }

    /// What any workspace takes, every package, library and binary of the
    /// workspace at `workspace` as `cargo metadata` lists them, and every
    /// package its `Cargo.lock` pins. Fails if cargo cannot list them — the
    /// workspace's manifest is broken, or cargo is not there — rather than
    /// make a game it cannot check; a missing `Cargo.lock` is a
    /// [`warning`](Self::warnings), the rest checked.
    pub fn read(workspace: &Path) -> Result<Self, String> {
        let manifest = workspace.join("Cargo.toml");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = std::process::Command::new(cargo)
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .arg("--manifest-path")
            .arg(&manifest)
            .current_dir(workspace)
            .output()
            .map_err(|e| format!("cannot run `cargo metadata`: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "`cargo metadata` failed for {}, so the names the workspace uses are unknown:\n{}",
                manifest.display(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            ));
        }
        let json = String::from_utf8(output.stdout)
            .map_err(|e| format!("`cargo metadata` wrote something not UTF-8: {e}"))?;
        let taken = Self::always().with_metadata(&json)?;
        let lock = workspace.join("Cargo.lock");
        match std::fs::read_to_string(&lock) {
            Ok(text) => taken.with_lock(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut taken = taken;
                taken.warnings.push(format!(
                    "no {}: the names of the workspace's dependencies are not checked, only its own and the template's",
                    lock.display()
                ));
                Ok(taken)
            }
            Err(error) => Err(format!("cannot read {}: {error}", lock.display())),
        }
    }

    /// What a standalone game's workspace takes ([`super::standalone`]):
    /// what any workspace takes and the packages of the engine's
    /// `Cargo.lock` the workspace will depend on
    /// ([`manifest::locked_engine_dependencies`]), as this library was
    /// built. Its members beside the game are named after it
    /// ([`super::standalone::member_package`]), so no name of a game's
    /// is one of theirs.
    pub fn standalone() -> Self {
        let mut taken = Self::always();
        let locked = manifest::locked_engine_dependencies(super::standalone::ENGINE_LOCK)
            .expect("the engine's Cargo.lock is TOML (cargo wrote it)");
        for name in locked {
            let what = format!("the engine's dependency `{name}` (its Cargo.lock)");
            taken.add(&name, what);
        }
        taken
    }

    /// These names, and those of the packages and their libraries and
    /// binaries in `json`, `cargo metadata --format-version 1`'s output.
    pub(super) fn with_metadata(mut self, json: &str) -> Result<Self, String> {
        let metadata: Metadata = serde_json::from_str(json)
            .map_err(|e| format!("cannot read `cargo metadata`'s output: {e}"))?;
        for package in &metadata.packages {
            let at = Path::new(&package.manifest_path)
                .strip_prefix(&metadata.workspace_root)
                .unwrap_or(Path::new(&package.manifest_path))
                .display()
                .to_string();
            let name = &package.name;
            self.members.insert(name.clone());
            self.add(name, format!("the package `{name}` ({at})"));
            for target in &package.targets {
                let kind = if target.kind.iter().any(|k| k == "bin") {
                    "binary"
                } else if target
                    .kind
                    .iter()
                    .any(|k| LIBRARY_KINDS.contains(&k.as_str()))
                {
                    "library"
                } else {
                    continue;
                };
                let target = &target.name;
                self.add(target, format!("the {kind} `{target}` of `{name}` ({at})"));
            }
        }
        Ok(self)
    }

    /// These names, and every package `lock` — a `Cargo.lock`'s text — pins
    /// that is not a member read by [`with_metadata`](Self::with_metadata).
    pub(super) fn with_lock(mut self, lock: &str) -> Result<Self, String> {
        let packages =
            manifest::locked_packages(lock).map_err(|e| format!("cannot read Cargo.lock: {e}"))?;
        for name in packages {
            if !self.members.contains(&name) {
                let what = format!("the dependency `{name}` (Cargo.lock)");
                self.add(&name, what);
            }
        }
        Ok(self)
    }

    fn add(&mut self, name: &str, what: String) {
        let users = self.by.entry(fold(name)).or_default();
        if !users.contains(&what) {
            users.push(what);
        }
    }

    /// What could not be checked: no `Cargo.lock`.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Refuses `package` if Rust takes its name, anything here uses it or
    /// it starts with `fanalor-` (the engine's crates' prefix), saying why.
    pub fn refuses(&self, package: &str) -> Result<(), String> {
        let krate = fold(package);
        let library = "the game's binary and tests cannot name its library";
        match self.rust.get(&krate) {
            Some(RustName::Keyword) => {
                return Err(format!(
                    "`{package}` is a Rust keyword: {library} `{krate}`; choose another name"
                ));
            }
            Some(RustName::Reserved) => {
                return Err(format!(
                    "`{package}` is a reserved Rust keyword: {library} `{krate}`; choose another name"
                ));
            }
            Some(RustName::BuiltIn) => {
                return Err(format!(
                    "`{package}` is Rust's built-in crate `{krate}`: the game's library would shadow it in its binary and tests; choose another name"
                ));
            }
            None => {}
        }
        if let Some(users) = self.by.get(&krate) {
            return Err(format!(
                "`{package}` is taken by {}; a game of that name would clash with it in the workspace's build, so choose another",
                listed(users)
            ));
        }
        if krate.starts_with(ENGINE_PREFIX) {
            return Err(format!(
                "`{package}` starts with `fanalor-`, which names the engine's crates: a game of that name would read as one of them, and the next release may add it; choose another name"
            ));
        }
        Ok(())
    }
}

/// The engine's crates' prefix, folded ([`fold`]): `fanalor-`.
const ENGINE_PREFIX: &str = "fanalor_";

/// `a`, `a and b`, `a, b and c`.
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `name` as cargo and Rust compare it: lowercase, `-` as `_`.
fn fold(name: &str) -> String {
    name.to_ascii_lowercase().replace('-', "_")
}
