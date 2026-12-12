use super::*;
use crate::new_game::taken::dependencies;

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
    let taken = Taken::template().with_metadata(ALPHA).expect("metadata");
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
        dependencies(cargo_toml),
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
    // Every table cargo reads dependencies from; nothing else.
    let manifest = r#"
[package]
name = "{{package}}"
version = "1.0.0"

[[bin]]
name = "tool"

[dependencies]
# a comment = "no"
one = "1"
two.workspace = true
"three" = { version = "3" }

[dependencies.four]
version = "4"

[target.'cfg(unix)'.dev-dependencies]
five = "5"

[build-dependencies]
six = "6"

[features]
seven = []
"#;
    assert_eq!(
        dependencies(manifest),
        ["one", "two", "three", "four", "five", "six"]
    );
    let template = Taken::template();
    for dependency in ["log", "serde", "fanalor-core"] {
        let error = template.refuses(dependency).expect_err(dependency);
        assert!(
            error.contains(&format!("the template's dependency `{dependency}`")),
            "{error}"
        );
    }
}

#[test]
fn a_name_the_workspace_uses_is_refused_and_nothing_is_written() {
    let taken = Taken::read(&workspace()).expect("cargo metadata of this workspace");
    let root = scratch_workspace();
    // One of each kind this workspace has: a package whose folder is not
    // its name, a package that is only a binary, a game's second binary,
    // a library, and a dependency the template gives every game.
    for (name, says) in [
        (
            "fanalor-platformer",
            [
                "the package `fanalor-platformer`",
                "the library `fanalor_platformer` of `fanalor-platformer`",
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
        ("log", &["the template's dependency `log`"]),
        ("serde", &["the template's dependency `serde`"]),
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
