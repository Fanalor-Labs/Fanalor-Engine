use std::path::Path;

use super::*;
use crate::new_game::Dimension;

fn engine_document() -> DocumentMut {
    ENGINE_MANIFEST
        .trim_start_matches('\u{feff}')
        .parse()
        .expect("the engine's manifest")
}

fn parsed(root: &Root) -> DocumentMut {
    root.text.parse().expect("the root manifest is TOML")
}

fn engine_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the engine's checkout")
}

/// The engine crates the game, the editor, the tasks and the server use.
const ENGINE_CRATES: [&str; 9] = [
    "fanalor-assets",
    "fanalor-bridge",
    "fanalor-build",
    "fanalor-core",
    "fanalor-ecs",
    "fanalor-editor",
    "fanalor-mcp",
    "fanalor-render",
    "fanalor-scene",
];

#[test]
fn the_git_form_names_this_release_s_tag_on_every_engine_crate() {
    for dimension in [Dimension::D2, Dimension::D3] {
        let root = root(&super::super::manifests(dimension), &Engine::release()).expect("made");
        let document = parsed(&root);
        let dependencies = document["workspace"]["dependencies"]
            .as_table()
            .expect("[workspace.dependencies]");
        let engine: Vec<&str> = dependencies
            .iter()
            .map(|(name, _)| name)
            .filter(|name| name.starts_with("fanalor-"))
            .collect();
        assert_eq!(engine, ENGINE_CRATES);
        let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
        for name in ENGINE_CRATES {
            let dependency = &dependencies[name];
            assert_eq!(
                dependency["git"].as_str(),
                Some(env!("CARGO_PKG_REPOSITORY")),
                "{name}"
            );
            assert_eq!(dependency["tag"].as_str(), Some(tag.as_str()), "{name}");
        }
        assert!(tag.starts_with("v0."), "{tag}");
        let strings = |key: &str| {
            document["workspace"][key].as_array().map(|members| {
                members
                    .iter()
                    .filter_map(|m| m.as_str())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            strings("members"),
            Some(vec!["game", "editor", "xtask", "mcp"])
        );
        // A plain `cargo build` is the pair the editor's stamp accepts: the
        // tools turn on engine features the editor is built without.
        assert_eq!(strings("default-members"), Some(vec!["game", "editor"]));
        assert_eq!(
            document["workspace"]["package"]["edition"].as_str(),
            Some(root.edition.as_str())
        );
    }
}

#[test]
fn third_party_crates_and_profiles_are_the_engine_s_own() {
    let root = root(&super::super::manifests(Dimension::D3), &Engine::release()).expect("made");
    let document = parsed(&root);
    let engine = engine_document();
    let ours = document["workspace"]["dependencies"]
        .as_table()
        .expect("dependencies");
    let theirs: Vec<&str> = ours
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with("fanalor-"))
        .collect();
    assert_eq!(theirs, ["log", "serde", "serde_json"]);
    for name in theirs {
        assert_eq!(
            bare(ours[name].as_value().expect("a value")),
            bare(
                engine["workspace"]["dependencies"][name]
                    .as_value()
                    .expect("the engine gives it")
            ),
            "{name} at the engine's version and features"
        );
    }
    // `dev` optimises dependencies at 3 and ours at 1; `dist` is release,
    // fat LTO, one codegen unit — whatever the engine says, the same.
    let profile = |document: &DocumentMut, path: &[&str]| {
        let mut item = &document["profile"];
        for key in path {
            item = &item[key];
        }
        item.as_value().map(bare)
    };
    for path in [
        &["dev", "opt-level"][..],
        &["dev", "package", "*", "opt-level"],
        &["dist", "inherits"],
        &["dist", "lto"],
        &["dist", "codegen-units"],
    ] {
        let copied = profile(&document, path);
        assert!(copied.is_some(), "{path:?}");
        assert_eq!(copied, profile(&engine, path), "{path:?}");
    }
    assert_eq!(
        profile(&document, &["dist", "codegen-units"]).as_deref(),
        Some("1")
    );
    assert!(
        !root.text.contains("[profile.dev.package]\n"),
        "no header for a table only dotted keys name:\n{}",
        root.text
    );
    assert!(
        document["profile"].get("bench").is_none(),
        "only the profiles a game needs"
    );
    assert!(
        !root.text.contains("crates/") && !root.text.contains("docs/"),
        "none of the engine's own comments, which name its files:\n{}",
        root.text
    );
}

#[test]
fn the_path_form_names_each_crate_in_the_checkout_and_refuses_one_that_is_not() {
    let engine = engine_root();
    let root = root(
        &super::super::manifests(Dimension::D2),
        &Engine::Path(engine.clone()),
    )
    .expect("made");
    let document = parsed(&root);
    for name in ENGINE_CRATES {
        let path = document["workspace"]["dependencies"][name]["path"]
            .as_str()
            .unwrap_or_else(|| panic!("{name} by path"));
        assert!(Path::new(path).join("Cargo.toml").is_file(), "{path}");
        assert!(document["workspace"]["dependencies"][name]
            .get("git")
            .is_none());
    }
    let nowhere = fanalor_testkit::Scratch::new("fanalor-build-no-engine");
    let refused = super::root(
        &super::super::manifests(Dimension::D2),
        &Engine::Path(nowhere.to_path_buf()),
    )
    .expect_err("no engine there");
    assert!(refused.contains("fanalor-"), "{refused}");
}

#[test]
fn a_crate_the_engine_does_not_give_is_refused() {
    let member = "[package]\nname = \"x\"\n[dependencies]\nrand.workspace = true\n";
    let refused = root(&[member], &Engine::release()).expect_err("refused");
    assert!(refused.contains("`rand`"), "{refused}");
}
