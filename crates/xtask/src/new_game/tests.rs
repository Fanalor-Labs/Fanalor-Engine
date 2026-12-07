use super::*;

fn scratch() -> fanalor_testkit::Scratch {
    fanalor_testkit::Scratch::new("fanalor-new-game")
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_name_becomes_a_package_a_crate_a_type_and_a_title() {
    let names = Names::new("space-trader-2", None).expect("a good name");
    assert_eq!(names.krate, "space_trader_2");
    assert_eq!(names.type_name, "SpaceTrader2");
    assert_eq!(names.title, "Space Trader 2");
    let titled = Names::new("st", Some("Space \"Trader\"")).expect("titled");
    assert_eq!(titled.title, "Space \"Trader\"");
    assert_eq!(escape(&titled.title), "Space \\\"Trader\\\"");
}

#[test]
fn names_cargo_or_the_template_would_refuse_are_refused() {
    for bad in [
        "",
        "My-Game",
        "2fast",
        "a--b",
        "trailing-",
        "with space",
        "game",
        "tick",
    ] {
        assert!(Names::new(bad, None).is_err(), "{bad:?}");
    }
}

#[test]
fn a_new_game_has_every_file_filled_in_and_packages_as_it_is() {
    let root = scratch();
    let assets = root.join("assets");
    for path in COPIED {
        let from = workspace().join("assets").join(path);
        let to = assets.join(path);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("dir");
        std::fs::copy(from, to).expect("the engine's asset");
    }
    let names = Names::new("my-game", None).expect("a name");

    let dir = create(&root, &names).expect("made");

    for (path, _) in TEMPLATE {
        let text = std::fs::read_to_string(dir.join(path)).expect("written");
        assert!(
            !text.contains("{{"),
            "{path} still has a placeholder:\n{text}"
        );
    }
    for path in COPIED {
        assert!(dir.join("assets").join(path).is_file(), "{path}");
    }
    let lib = std::fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("pub struct MyGame;") && lib.contains("export_game!(MyGame)"));

    // The manifest is a build `dist` and `dist --web` plan as they are.
    let plan = crate::dist::plan(&dir.join("build.ron"), &root.join("dist")).expect("plans");
    assert_eq!(plan.manifest.name, "My Game");
    let web = crate::web::plan(&plan, &root.join("dist"));
    assert_eq!(web.cargo_args, ["--package", "my-game"]);

    assert!(create(&root, &names).is_err(), "never over a game");
}

#[test]
fn a_new_game_s_scenes_are_as_an_editor_saves_them() {
    // `cargo xtask migrate --check` passes over a game just made — its
    // scene and the prefabs it copies — with a title that needs
    // escaping too.
    let root = scratch();
    for path in COPIED {
        let to = root.join("assets").join(path);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("dir");
        std::fs::copy(workspace().join("assets").join(path), to).expect("the engine's asset");
    }
    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    for (package, title) in [("my-game", None), ("quoted", Some("A \"Quoted\" Game"))] {
        let names = Names::new(package, title).expect("a name");
        let dir = create(&root, &names).expect("made");
        let (seen, outdated) =
            crate::migrate::survey(&dir.join("assets"), &registry).expect("reads");
        assert_eq!(seen, 3, "the scene and the two prefabs");
        assert!(outdated.is_empty(), "{outdated:#?}");
    }
}
