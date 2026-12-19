use super::*;

#[test]
fn a_new_game_has_every_file_filled_in_and_packages_as_it_is() {
    for (dimension, package, title) in [
        (Dimension::D2, "my-game", "My Game"),
        (Dimension::D3, "my-3d-game", "My 3d Game"),
    ] {
        let root = scratch_workspace();
        let names = Names::new(package, None).expect("a name");

        let dir = create(&root, &names, dimension, &Taken::always()).expect("made");

        for (path, _) in dimension.files() {
            let text = read(&dir, path);
            assert!(
                !text.contains("{{"),
                "{path} still has a placeholder:\n{text}"
            );
        }
        for path in dimension.copied() {
            assert!(dir.join("assets").join(path).is_file(), "{path}");
        }
        let lib = read(&dir, "src/lib.rs");
        let game = names.type_name.as_str();
        assert!(lib.contains(&format!("pub struct {game};")), "{lib}");
        assert!(lib.contains(&format!("export_game!({game})")), "{lib}");

        // The manifest is a build `dist` and `dist --web` plan as they are,
        // and the pack the web build fetches holds the game's assets.
        let plan =
            crate::cli::dist::plan(&dir.join("build.ron"), &root.join("dist")).expect("plans");
        assert_eq!(plan.manifest.name, title);
        let web = crate::cli::web::plan(&plan, &root.join("dist"));
        assert_eq!(web.cargo_args, ["--package", package, "--bin", package]);
        let packed: Vec<String> = crate::cli::pack::files(&plan)
            .expect("packs")
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        for path in dimension
            .files()
            .filter_map(|(path, _)| path.strip_prefix("assets/"))
            .chain(dimension.copied())
        {
            let shipped = format!("{}/{path}", crate::cli::dist::SHIPPED_ASSETS);
            assert!(packed.contains(&shipped), "{shipped} in {packed:?}");
        }

        assert!(
            create(&root, &names, dimension, &Taken::always()).is_err(),
            "never over a game"
        );
    }
}

/// The asset files `scene` refers to: every `AssetPath` (written
/// `Path("…")`) and every mesh that is a file, not one the engine makes.
fn referenced_assets(scene: &str) -> Vec<String> {
    let quoted_after = |marker: &str| -> Vec<String> {
        scene
            .match_indices(marker)
            .filter_map(|(at, _)| {
                let rest = &scene[at + marker.len()..];
                rest.find('"').map(|end| rest[..end].to_owned())
            })
            .collect()
    };
    let mut files = quoted_after("Path(\"");
    files.extend(quoted_after("mesh:\"").into_iter().filter(|mesh| {
        matches!(
            fanalor_assets::MeshPath::parse(mesh).expect("a mesh path"),
            fanalor_assets::MeshPath::File(_)
        )
    }));
    files
}

#[test]
fn nothing_records_the_dimension_a_game_was_made_with() {
    // The same name both ways: the files they share are the same bytes —
    // the manifest above all, so a build never knows — and each takes the
    // other's first scene as a scene of its own: every asset it names is
    // there, it reads as an editor saves it, and it is packaged.
    let root_2d = scratch_workspace();
    let root_3d = scratch_workspace();
    let names = Names::new("either", None).expect("a name");
    let flat = create(&root_2d, &names, Dimension::D2, &Taken::always()).expect("2D");
    let deep = create(&root_3d, &names, Dimension::D3, &Taken::always()).expect("3D");
    for (path, _) in SHARED {
        assert_eq!(read(&flat, path), read(&deep, path), "{path}");
    }
    let sprite = referenced_assets(&read(&flat, "assets/scenes/main.ron"));
    assert_eq!(sprite, ["sprites/checker.png"], "the 2D scene's texture");

    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    for (game, other, added) in [
        (&flat, &deep, "scenes/level3d.ron"),
        (&deep, &flat, "scenes/menu2d.ron"),
    ] {
        let scene = read(other, "assets/scenes/main.ron");
        for asset in referenced_assets(&scene) {
            let at = game.join("assets").join(&asset);
            assert!(
                at.is_file(),
                "{added} names {asset}, missing at {}",
                at.display()
            );
        }
        std::fs::write(game.join("assets").join(added), scene).expect("added");
        let (seen, outdated) =
            crate::cli::migrate::survey(&game.join("assets"), &registry).expect("reads");
        assert_eq!(seen, 4, "both scenes and the two prefabs");
        assert!(outdated.is_empty(), "{outdated:#?}");
        let plan =
            crate::cli::dist::plan(&game.join("build.ron"), Path::new("out")).expect("plans");
        let packed = crate::cli::pack::files(&plan).expect("packs");
        assert!(packed.iter().any(|(path, _)| path.ends_with(added)));
    }
}

#[test]
fn a_new_game_s_scenes_are_as_an_editor_saves_them() {
    // `cargo xtask migrate --check` passes over a game just made — its
    // scene and the prefabs it copies — with a title that needs escaping
    // too, in either dimension.
    let root = scratch_workspace();
    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    for dimension in [Dimension::D2, Dimension::D3] {
        for (package, title) in [("my-game", None), ("quoted", Some("A \"Quoted\" Game"))] {
            let package = format!("{package}-{dimension:?}").to_lowercase();
            let names = Names::new(&package, title).expect("a name");
            let dir = create(&root, &names, dimension, &Taken::always()).expect("made");
            let (seen, outdated) =
                crate::cli::migrate::survey(&dir.join("assets"), &registry).expect("reads");
            assert_eq!(seen, 3, "the scene and the two prefabs");
            assert!(outdated.is_empty(), "{outdated:#?}");
        }
    }
}
