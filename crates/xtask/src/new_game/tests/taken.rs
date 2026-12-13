use super::*;
use crate::new_game::taken::manifest::{dependencies, locked_packages};

/// A workspace of one package, `alpha`, whose library and binaries are
/// named apart from it, as `cargo metadata --no-deps` lists it.
const ALPHA: &str = r#"{
    "workspace_root": "/w",
    "packages": [{
        "name": "alpha",
        "manifest_path": "/w/crates/alpha/Cargo.toml",
        "targets": [
            { "name": "beta_gamma", "kind": ["lib"] },
            { "name": "delta", "kind": ["bin"] },
            { "name": "alpha-cli", "kind": ["bin"] },
            { "name": "epsilon", "kind": ["test"] },
            { "name": "zeta", "kind": ["example"] },
            { "name": "build-script-build", "kind": ["custom-build"] }
        ]
    }]
}"#;

#[test]
fn a_package_a_library_and_a_binary_are_refused_as_cargo_folds_them() {
    let taken = Taken::always().with_metadata(ALPHA).expect("metadata");
    for (name, says) in [
        ("alpha", "the package `alpha` (crates/alpha/Cargo.toml)"),
        // A library's `_` is a package's `-`.
        (
            "beta-gamma",
            "the library `beta_gamma` of `alpha` (crates/alpha/Cargo.toml)",
        ),
        ("delta", "the binary `delta` of `alpha`"),
        ("alpha-cli", "the binary `alpha-cli` of `alpha`"),
    ] {
        let error = taken.refuses(name).expect_err(name);
        assert!(error.contains(&format!("`{name}` is taken by ")), "{error}");
        assert!(error.contains(says), "{name}: {error}");
    }
    // Tests, examples and build scripts are built apart: their names are
    // free, as is a name that only starts like a package's.
    for free in ["epsilon", "zeta", "build-script-build", "alpha-two", "beta"] {
        assert!(taken.refuses(free).is_ok(), "{free}");
    }
}

#[test]
fn the_template_s_dependencies_are_read_from_its_cargo_toml() {
    let (_, cargo_toml) = SHARED[0];
    assert_eq!(
        dependencies(cargo_toml).expect("TOML"),
        [
            "fanalor-assets",
            "fanalor-core",
            "fanalor-ecs",
            "fanalor-render",
            "fanalor-scene",
            "log",
            "serde",
        ]
    );
    // Every table cargo reads dependencies from, however it is written,
    // with a renamed one's package too; nothing else.
    let manifest = r#"
[package]
name = "{{package}}"
version = "1.0.0"

[[bin]]
name = "tool"

[dependencies] # a comment after the header
# a comment = "no"
one = "1"
two.workspace = true
"three" = { version = "3", features = [
    "not-a-name",
    "nor-this",
] }
short = { package = "long-name", version = "1" }

[dependencies.four]
version = "4"
features = ["not-four"]

[target.'cfg(unix)'.dev-dependencies]
five = "5"

[target.x86_64-pc-windows-msvc.dependencies.six]
version = "6"
package = "six-real"

[build-dependencies]
seven = "7"

[dev_dependencies]
eight = "8"

[features]
nine = []

[workspace.dependencies]
ten = "10"
"#;
    assert_eq!(
        dependencies(manifest).expect("TOML"),
        [
            "one",
            "two",
            "three",
            "short",
            "long-name",
            "four",
            "seven",
            "eight",
            "five",
            "six",
            "six-real",
        ]
    );
    let template = Taken::always();
    for dependency in ["log", "serde", "fanalor-core"] {
        let error = template.refuses(dependency).expect_err(dependency);
        assert!(
            error.contains(&format!("the template's dependency `{dependency}`")),
            "{error}"
        );
    }
}

#[test]
fn cargo_s_build_directories_and_windows_device_names_are_refused() {
    let taken = Taken::always();
    // What cargo 1.100 refuses as a binary's name, failing the workspace.
    for name in ["build", "deps", "examples", "incremental"] {
        let error = taken.refuses(name).expect_err(name);
        assert!(
            error.contains(&format!("cargo's build directory `{name}`")),
            "{error}"
        );
    }
    // Windows's devices, in any case.
    let mut devices = 0;
    for name in [
        "con", "prn", "aux", "nul", "com0", "com1", "com5", "com9", "lpt0", "lpt1", "lpt9", "CON",
        "Nul", "LPT3",
    ] {
        let error = taken.refuses(name).expect_err(name);
        let device = name.to_ascii_uppercase();
        assert!(
            error.contains(&format!("the Windows device name `{device}`")),
            "{error}"
        );
        devices += 1;
    }
    assert_eq!(devices, 14);
    // Free: what cargo allows a binary, and names that only start like a
    // device's.
    for free in [
        "debug", "release", "doc", "target", "console", "com10", "lpt", "null",
    ] {
        assert!(taken.refuses(free).is_ok(), "{free}");
    }
    // And refused by `new-game` with nothing written.
    let root = scratch_workspace();
    for name in [
        "deps",
        "build",
        "examples",
        "incremental",
        "con",
        "aux",
        "com1",
        "lpt9",
    ] {
        let names = Names::new(name, None).expect("a well-formed name");
        assert!(
            create(&root, &names, Dimension::D2, &taken).is_err(),
            "{name}"
        );
    }
    assert!(
        !root.join("games").exists(),
        "a refused name writes nothing"
    );
}

#[test]
fn a_lockfile_s_packages_are_refused_but_the_members_it_lists_are_named_once() {
    let lock = r#"
version = 4

[[package]]
name = "alpha"
version = "0.1.0"
dependencies = ["glam"]

[[package]]
name = "glam"
version = "0.30.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "glam"
version = "0.29.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "windows_sys"
version = "0.59.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;
    assert_eq!(
        locked_packages(lock).expect("TOML"),
        ["alpha", "glam", "glam", "windows_sys"]
    );
    let taken = Taken::always()
        .with_metadata(ALPHA)
        .expect("metadata")
        .with_lock(lock)
        .expect("a lockfile");
    let error = taken.refuses("glam").expect_err("glam");
    assert!(
        error.ends_with("taken by the dependency `glam` (Cargo.lock); a game of that name would clash with it in the workspace's build, so choose another"),
        "named once: {error}"
    );
    // Folded: `windows-sys` is `windows_sys`.
    assert!(taken.refuses("windows-sys").is_err());
    // A member is named as a package, not as a dependency.
    let error = taken.refuses("alpha").expect_err("alpha");
    assert!(!error.contains("Cargo.lock"), "{error}");
    assert!(locked_packages("version = 4\n").expect("TOML").is_empty());
    assert!(locked_packages("[[package]]\nversion = \"1\"\n").is_err());
}

#[test]
fn a_name_the_workspace_uses_is_refused_and_nothing_is_written() {
    let taken = Taken::read(&workspace()).expect("cargo metadata of this workspace");
    assert!(taken.warnings().is_empty(), "{:?}", taken.warnings());
    let root = scratch_workspace();
    // One of each kind this workspace has: a game's package, library and
    // binary, a package that is only a binary, a game's second binary,
    // a library, a dependency the template gives every game, and a package
    // its Cargo.lock pins.
    for (name, says) in [
        (
            "platformer",
            [
                "the package `platformer`",
                "the library `platformer` of `platformer`",
                "the binary `platformer` of `platformer`",
            ]
            .as_slice(),
        ),
        (
            "xtask",
            &["the package `xtask`", "the binary `xtask` of `xtask`"],
        ),
        (
            "courtyard-server",
            &["the binary `courtyard-server` of `courtyard`"],
        ),
        ("arena-server", &["the binary `arena-server` of `arena`"]),
        (
            "fanalor-core",
            &[
                "the package `fanalor-core`",
                "the library `fanalor_core` of `fanalor-core`",
                "the template's dependency `fanalor-core`",
            ],
        ),
        (
            "log",
            &[
                "the template's dependency `log`",
                "the dependency `log` (Cargo.lock)",
            ],
        ),
        ("serde", &["the template's dependency `serde`"]),
        // Only a dependency of the engine: `cargo run -p glam` would be
        // ambiguous.
        ("glam", &["the dependency `glam` (Cargo.lock)"]),
        ("rand", &["the dependency `rand` (Cargo.lock)"]),
        ("winit", &["the dependency `winit` (Cargo.lock)"]),
    ] {
        let names = Names::new(name, None).expect("a well-formed name");
        for dimension in [Dimension::D2, Dimension::D3] {
            let error = create(&root, &names, dimension, &taken).expect_err(name);
            for said in says {
                assert!(error.contains(said), "{name}: {error}");
            }
        }
    }
    assert!(
        !root.join("games").exists(),
        "a refused name writes nothing"
    );

    // A name nothing uses is made, in either dimension.
    for (name, dimension) in [
        ("fresh-game", Dimension::D2),
        ("fresh-game-3d", Dimension::D3),
    ] {
        let names = Names::new(name, None).expect("a name");
        let dir = create(&root, &names, dimension, &taken).expect(name);
        assert!(dir.join("Cargo.toml").is_file(), "{name}");
    }
}

#[test]
fn a_folder_with_no_manifest_is_said_to_be_there_before_cargo_is_asked() {
    let root = scratch_workspace();
    std::fs::create_dir_all(root.join("games/left-over")).expect("a folder");
    let names = Names::new("left-over", None).expect("a name");
    let error = free_folder(&root, &names).expect_err("there already");
    assert!(error.ends_with("is there already"), "{error}");
    // `Taken::read` of a workspace with no Cargo.toml says why it cannot.
    let error = Taken::read(&root).expect_err("no workspace");
    assert!(error.contains("`cargo metadata` failed"), "{error}");
}
