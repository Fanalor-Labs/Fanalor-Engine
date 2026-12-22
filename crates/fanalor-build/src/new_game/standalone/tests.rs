use std::path::Path;

use super::*;
use crate::new_game::{create as create_in_workspace, Taken as WorkspaceTaken};

/// Every file under `dir`, by its path from `dir` with `/`.
fn files(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).expect("under the root");
                out.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn made(dimension: Dimension, package: &str) -> (fanalor_testkit::Scratch, PathBuf) {
    let scratch = fanalor_testkit::Scratch::new("fanalor-build-standalone");
    let names = Names::new(package, None).expect("a name");
    let dir = create(
        &scratch.join("game-repo"),
        &names,
        dimension,
        &Engine::release(),
    )
    .expect("made");
    (scratch, dir)
}

#[test]
fn a_standalone_game_is_a_workspace_with_every_file_filled_in() {
    for dimension in [Dimension::D2, Dimension::D3] {
        let (_scratch, dir) = made(dimension, "my-game");
        let written = files(&dir);
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            "README.md",
            "CLAUDE.md",
            ".gitignore",
            ".cargo/config.toml",
            ".mcp.json",
            ".github/workflows/ci.yml",
            "editor/Cargo.toml",
            "editor/src/main.rs",
            "editor/tests/play.rs",
            "xtask/Cargo.toml",
            "xtask/src/main.rs",
            "mcp/Cargo.toml",
            "mcp/src/main.rs",
            "game/Cargo.toml",
            "game/src/lib.rs",
            "game/src/main.rs",
            "game/build.ron",
            "game/README.md",
            "game/tests/plugin.rs",
            "game/tests/lobby.rs",
            "game/assets/scenes/main.ron",
            "game/assets/fonts/Ubuntu-Light.ttf",
        ] {
            assert!(written.iter().any(|w| w == path), "{path} in {written:?}");
        }
        assert_eq!(
            written.len(),
            WORKSPACE.len() + 2 + dimension.files().count() + dimension.copied().count()
        );
        for path in written
            .iter()
            .filter(|p| !p.ends_with(".ttf") && !p.ends_with(".png"))
        {
            let text = std::fs::read_to_string(dir.join(path)).expect("text");
            assert!(
                !text.contains("{{"),
                "{path} still has a placeholder:\n{text}"
            );
        }
        // The engine's lockfile: the versions it was tested with.
        let lock = std::fs::read_to_string(dir.join("Cargo.lock")).expect("Cargo.lock");
        let engine_lock =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"))
                .expect("the engine's");
        assert_eq!(lock, engine_lock);
        let mcp: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(".mcp.json")).expect(".mcp.json"),
        )
        .expect("JSON");
        assert_eq!(mcp["mcpServers"]["fanalor"]["args"][3], "my-game-mcp");
        // Every member named after the game: no two games' workspaces
        // share a package name (a shared build directory, a running
        // editor's executable on Windows).
        for member in MEMBERS {
            let manifest = std::fs::read_to_string(dir.join(member).join("Cargo.toml"))
                .expect("the member's manifest");
            let manifest: toml_edit::DocumentMut = manifest.parse().expect("TOML");
            assert_eq!(
                manifest["package"]["name"].as_str(),
                Some(format!("my-game-{member}").as_str())
            );
        }
        let config =
            std::fs::read_to_string(dir.join(".cargo/config.toml")).expect(".cargo/config.toml");
        assert!(config.contains("xtask = \"run --quiet --package my-game-xtask --\""));
        // The editor's test walks the player by the action the dimension's
        // template moves it with, and reads the transform it has.
        let play = std::fs::read_to_string(dir.join("editor/tests/play.rs")).expect("play.rs");
        let (walk, transform) = match dimension {
            Dimension::D2 => ("\"move_right\"", "Transform2D::NAME"),
            Dimension::D3 => ("\"move_up\"", "Transform3D::NAME"),
        };
        assert!(play.contains(walk) && play.contains(transform), "{play}");
        assert!(play.contains("env!(\"CARGO_BIN_EXE_my-game-editor\")"));
        for doc in ["README.md", "CLAUDE.md"] {
            let text = std::fs::read_to_string(dir.join(doc)).expect(doc);
            assert!(
                text.contains("cargo run -p my-game-editor -- --game game/build.ron"),
                "{doc}"
            );
            assert!(!text.contains("-p editor"), "{doc}");
            // Never the workspace before playing (its tools' features make
            // a library the editor refuses), never `cargo update` to
            // upgrade (it drops the release's lock).
            for line in text.lines().map(str::trim_start) {
                assert!(
                    !line.starts_with("cargo build --workspace"),
                    "{doc}: {line}"
                );
                assert!(!line.starts_with("cargo update"), "{doc}: {line}");
                assert!(!line.contains("`cargo update` —"), "{doc}: {line}");
            }
        }
        assert!(
            create(
                &dir,
                &Names::new("my-game", None).expect("a name"),
                dimension,
                &Engine::release()
            )
            .is_err(),
            "never over a folder"
        );
    }
}

#[test]
fn the_game_is_the_in_workspace_game_but_for_its_paths() {
    for dimension in [Dimension::D2, Dimension::D3] {
        let (_scratch, dir) = made(dimension, "my-game");
        let workspace = fanalor_testkit::Scratch::new("fanalor-build-standalone-twin");
        let names = Names::new("my-game", None).expect("a name");
        let twin = create_in_workspace(&workspace, &names, dimension, &WorkspaceTaken::always())
            .expect("made");
        // Formatted as `new-game` formats it after writing it; a standalone
        // game is formatted as it is written.
        let rust: Vec<PathBuf> = files(&twin)
            .iter()
            .map(|path| twin.join(path))
            .filter(|path| super::format::is_rust(path))
            .collect();
        let manifest: toml_edit::DocumentMut = std::fs::read_to_string(dir.join("Cargo.toml"))
            .expect("the root manifest")
            .parse()
            .expect("TOML");
        let edition = manifest["workspace"]["package"]["edition"]
            .as_str()
            .expect("an edition");
        super::format::files(&rust, edition);
        let game = dir.join("game");
        let mut differ = Vec::new();
        for path in files(&twin) {
            let theirs = std::fs::read(twin.join(&path)).expect("the twin's");
            let ours = std::fs::read(game.join(&path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            if theirs != ours {
                differ.push(path.clone());
                if path != "README.md" {
                    let theirs = String::from_utf8(theirs).expect("text");
                    assert_eq!(
                        theirs.replace("games/my-game/", "game/"),
                        String::from_utf8(ours).expect("text"),
                        "{path}"
                    );
                }
            }
        }
        assert_eq!(differ, ["README.md", "build.ron", "src/main.rs"]);
    }
}

#[test]
fn no_file_it_writes_reads_the_engine_s_repository() {
    for dimension in [Dimension::D2, Dimension::D3] {
        let (_scratch, dir) = made(dimension, "my-game");
        for path in files(&dir) {
            let Ok(text) = std::fs::read_to_string(dir.join(&path)) else {
                continue;
            };
            for layout in ["../..", "crates/", "games/", "fanalor-player/"] {
                assert!(!text.contains(layout), "{path} names `{layout}`:\n{text}");
            }
        }
    }
}

#[test]
fn it_packages_and_migrates_as_it_is() {
    for dimension in [Dimension::D2, Dimension::D3] {
        let (_scratch, dir) = made(dimension, "my-game");
        let manifest = dir.join("game/build.ron");
        let plan = crate::cli::dist::plan(&manifest, &dir.join("dist")).expect("plans");
        assert_eq!(plan.manifest.name, "My Game");
        assert_eq!(plan.cargo_args, ["--package", "my-game"]);
        assert_eq!(plan.assets, dir.join("game/assets"));
        let registry = fanalor_scene::ComponentRegistry::with_defaults();
        let (seen, outdated) = crate::cli::migrate::survey(&plan.assets, &registry).expect("reads");
        assert!(seen >= 3, "the scene and the two prefabs: {seen}");
        assert!(
            outdated.is_empty(),
            "{:?}",
            outdated.iter().map(|o| &o.path).collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_name_the_workspace_takes_is_refused_before_anything_is_written() {
    let scratch = fanalor_testkit::Scratch::new("fanalor-build-standalone-taken");
    for (name, says) in [
        (
            "fanalor",
            "`fanalor`'s editor would be the package `fanalor-editor`: \
             `fanalor-editor` is taken by the engine's dependency `fanalor-editor`",
        ),
        ("fanalor-core", "the engine's dependency `fanalor-core`"),
        ("wgpu", "the engine's dependency `wgpu`"),
        ("serde", "serde"),
        ("deps", "cargo's build directory"),
    ] {
        let names = Names::new(name, None).expect("a name");
        let dir = scratch.join(name);
        let refused = create(&dir, &names, Dimension::D2, &Engine::release()).expect_err("refused");
        assert!(refused.contains(says), "{name}: {refused}");
        assert!(!dir.exists(), "{name}: nothing written");
    }
    // The engine's sample games are no dependency of a standalone game,
    // and its members are named after the game: `editor` makes
    // `editor-editor`.
    for name in ["platformer", "editor", "xtask", "mcp"] {
        let names = Names::new(name, None).expect("a name");
        assert_eq!(refuses(&names, Dimension::D2), Ok(()), "{name}");
    }
}

/// The edition the workspace at `dir` gives its members.
fn edition_of(dir: &Path) -> String {
    let manifest: toml_edit::DocumentMut = std::fs::read_to_string(dir.join("Cargo.toml"))
        .expect("the root manifest")
        .parse()
        .expect("TOML");
    manifest["workspace"]["package"]["edition"]
        .as_str()
        .expect("an edition")
        .to_owned()
}

#[test]
fn a_long_name_is_written_as_cargo_fmt_leaves_it() {
    // The game's CI starts with `cargo fmt --check`; nothing formats the
    // files after a project manager calls `create`.
    for dimension in [Dimension::D2, Dimension::D3] {
        let (_scratch, dir) = made(dimension, "the-incredibly-long-named-adventure-of-sky");
        let rust: Vec<PathBuf> = files(&dir)
            .iter()
            .map(|path| dir.join(path))
            .filter(|path| super::format::is_rust(path))
            .collect();
        assert!(rust.len() >= 6, "{rust:?}");
        let check = std::process::Command::new("rustfmt")
            .args(["--check", "--edition", &edition_of(&dir)])
            .args(&rust)
            .output()
            .expect("rustfmt runs (CI's check job installs it)");
        assert!(
            check.status.success(),
            "not formatted:\n{}",
            String::from_utf8_lossy(&check.stdout)
        );
    }
}

#[test]
fn an_engine_path_is_made_absolute_and_a_game_inside_it_refused() {
    let names = Names::new("my-game", None).expect("a name");
    // Tests run in the crate's folder: the engine is two up.
    let relative = Engine::Path(PathBuf::from("../.."));
    let scratch = fanalor_testkit::Scratch::new("fanalor-build-standalone-path");
    let dir = create(&scratch.join("game-repo"), &names, Dimension::D2, &relative).expect("made");
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).expect("the manifest");
    let engine_root = absolute(Path::new("../..")).expect("placed");
    let core = super::folder::toml_path(&engine_root.join("crates/fanalor-core"));
    assert!(
        manifest.contains(&format!("fanalor-core = {{ path = \"{core}\" }}")),
        "{manifest}"
    );
    assert!(!manifest.contains(".."), "{manifest}");

    let inside = engine_root.join("games").join("my-standalone-game");
    let refused = create(&inside, &names, Dimension::D2, &relative).expect_err("inside");
    assert!(
        refused.contains("inside the engine's repository"),
        "{refused}"
    );
    assert!(!inside.exists(), "nothing written");
}

/// The upgrade step `placeholders` writes for `engine`.
fn upgrade_step(engine: &Engine) -> String {
    placeholders(Dimension::D2, engine)
        .into_iter()
        .find(|(key, _)| *key == "{{engine_move}}")
        .map(|(_, step)| step)
        .expect("an upgrade step")
}

/// Whether `text` names a concrete release: `v` and a digit.
fn names_a_release(text: &str) -> bool {
    text.as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'v' && pair[1].is_ascii_digit())
}

#[test]
fn the_upgrade_step_names_no_release_that_can_go_stale() {
    // A game is pinned to any tag (Fanalor Hub offers them all) and moved
    // later by rewriting the pins, not the comments: a release named in
    // the step would be wrong for one of them, so it names none.
    for engine in [
        Engine::Git {
            url: "https://example.com/fanalor".to_owned(),
            tag: "v0.9.2".to_owned(),
        },
        Engine::Git {
            url: "https://example.com/fanalor".to_owned(),
            tag: "v1.2.0-rc.1".to_owned(),
        },
        Engine::release(),
        Engine::Path(PathBuf::from("/engine")),
    ] {
        let step = upgrade_step(&engine);
        assert!(step.contains("vX.Y.Z"), "{engine:?}: {step}");
        assert!(
            !names_a_release(&step),
            "{engine:?} names a release: {step}"
        );
    }
}

#[test]
fn a_made_game_s_upgrade_step_names_no_release() {
    let names = Names::new("my-game", None).expect("a name");
    let scratch = fanalor_testkit::Scratch::new("fanalor-build-standalone-next");
    for (folder, engine) in [
        ("by-tag", Engine::release()),
        ("by-path", Engine::Path(PathBuf::from("../.."))),
    ] {
        let dir = create(&scratch.join(folder), &names, Dimension::D2, &engine).expect("made");
        for file in ["Cargo.toml", "README.md", "CLAUDE.md"] {
            let text = std::fs::read_to_string(dir.join(file)).expect("written");
            assert!(
                text.contains("vX.Y.Z"),
                "{folder}'s {file} has no upgrade step:\n{text}"
            );
        }
    }
}

#[test]
fn a_quoted_title_is_escaped_in_4_string_literals_and_written_as_is_in_4_texts() {
    let title = r#"Feudo "II" \ x"#;
    let names = Names::new("feudo", Some(title)).expect("a name");
    let scratch = fanalor_testkit::Scratch::new("fanalor-build-standalone-title");
    let dir = create(
        &scratch.join("game-repo"),
        &names,
        Dimension::D2,
        &Engine::release(),
    )
    .expect("made");
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).expect("written");
    for (file, first_line) in [
        ("README.md", format!("# {title}")),
        ("game/README.md", format!("# {title}: the game")),
        ("game/src/lib.rs", format!("//! {title}: the game")),
        ("Cargo.toml", format!("# {title}: the game")),
    ] {
        let text = read(file);
        let line = text.lines().next().unwrap_or_default();
        assert!(line.starts_with(&first_line), "{file}: {line}");
    }
    for (file, description) in [
        ("game/Cargo.toml", format!("{title}: a Fanalor game.")),
        ("editor/Cargo.toml", format!("{title}'s editor: ")),
        ("xtask/Cargo.toml", format!("{title}'s build tasks: ")),
    ] {
        let manifest: toml_edit::DocumentMut = read(file).parse().expect("TOML");
        let read = manifest["package"]["description"]
            .as_str()
            .expect("a string");
        assert!(read.starts_with(&description), "{file}: {read}");
    }
    let build = read("game/build.ron");
    assert!(
        build.contains(r#"name: "Feudo \"II\" \\ x""#),
        "build.ron's name, escaped:\n{build}"
    );
}
