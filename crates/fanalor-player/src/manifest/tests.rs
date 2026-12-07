//! The manifest read, checked and written back.

use super::*;

const FILE: &str = r#"(
    version: 1,
    name: "Sandbox",
    scene: "scenes/sandbox.ron",
    window: (width: 960, height: 540),
)"#;

fn parsed(text: &str) -> Result<Manifest, ManifestError> {
    Manifest::from_ron(text, Path::new("build.ron"))
}

#[test]
fn a_manifest_reads_with_its_assets_defaulted() {
    let manifest = parsed(FILE).expect("parses");
    assert_eq!(manifest.name, "Sandbox");
    assert_eq!(manifest.assets, PathBuf::from("assets"));
    assert_eq!(
        manifest.scene_path(Path::new("game")),
        Some(Path::new("game").join("assets").join("scenes/sandbox.ron"))
    );
}

#[test]
fn a_manifest_round_trips() {
    let manifest = parsed(FILE).expect("parses");
    let text = manifest.to_ron().expect("writes");
    assert_eq!(parsed(&text).expect("reads back"), manifest);
}

#[test]
fn a_scene_outside_the_asset_root_is_refused() {
    let text = FILE.replace("scenes/sandbox.ron", "../secret.ron");
    assert!(matches!(parsed(&text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn an_absolute_asset_root_is_refused() {
    let absolute = if cfg!(windows) {
        r"C:\\assets"
    } else {
        "/assets"
    };
    let text = FILE.replace("window:", &format!("assets: \"{absolute}\", window:"));
    assert!(matches!(parsed(&text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn a_zero_sized_window_is_refused() {
    let text = FILE.replace("width: 960", "width: 0");
    assert!(matches!(parsed(&text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn another_version_is_refused() {
    let text = FILE.replace("version: 1", "version: 2");
    assert!(matches!(parsed(&text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn a_name_becomes_a_safe_file_name() {
    let mut manifest = parsed(FILE).expect("parses");
    manifest.name = "  My: Game/2 *final*  ".to_owned();
    assert_eq!(manifest.file_name(), "My Game 2 final");
    manifest.name = "???".to_owned();
    assert_eq!(manifest.file_name(), "");
}

#[test]
fn a_game_binary_reads_and_round_trips() {
    let text = r#"(
        version: 1,
        name: "Platformer",
        game: (package: "fanalor-core", example: "platformer"),
    )"#;
    let manifest = parsed(text).expect("parses");
    let game = manifest.game.clone().expect("a game");
    assert_eq!(game.target_name(), "platformer");
    assert!(game.is_example());
    assert_eq!(
        game.cargo_args(),
        vec!["--package", "fanalor-core", "--example", "platformer"]
    );
    assert_eq!(manifest.scene, None);
    let again = parsed(&manifest.to_ron().expect("writes")).expect("reads back");
    assert_eq!(again, manifest);
}

#[test]
fn neither_scene_nor_game_is_refused() {
    let text = r#"(version: 1, name: "Nothing")"#;
    assert!(matches!(parsed(text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn a_game_naming_both_bin_and_example_is_refused() {
    let text = r#"(version: 1, name: "G", game: (package: "p", bin: "a", example: "b"))"#;
    assert!(matches!(parsed(text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn a_target_name_that_is_not_a_cargo_name_is_refused() {
    let text = r#"(version: 1, name: "G", game: (package: "p; rm -rf /"))"#;
    assert!(matches!(parsed(text), Err(ManifestError::Invalid { .. })));
}

#[test]
fn a_package_binary_is_named_after_the_package() {
    let game = GameBinary {
        package: "my-game".to_owned(),
        bin: None,
        example: None,
        server: None,
    };
    assert_eq!(game.target_name(), "my-game");
    assert_eq!(game.cargo_args(), vec!["--package", "my-game"]);
    assert_eq!(game.server_cargo_args(), None);
}

#[test]
fn a_game_s_server_is_a_bin_of_its_package() {
    let text = r#"(version: 1, name: "G", game: (package: "my-game", server: "my-game-server"))"#;
    let manifest = parsed(text).expect("parses");
    let game = manifest.game.expect("a game");
    assert_eq!(game.target_name(), "my-game");
    assert_eq!(
        game.server_cargo_args(),
        Some(
            ["--package", "my-game", "--bin", "my-game-server"]
                .map(String::from)
                .to_vec()
        )
    );
}

#[test]
fn a_server_that_is_no_cargo_name_or_the_game_itself_is_refused() {
    for server in ["\"a b\"", "\"my-game\""] {
        let text =
            format!(r#"(version: 1, name: "G", game: (package: "my-game", server: {server}))"#);
        assert!(
            matches!(parsed(&text), Err(ManifestError::Invalid { .. })),
            "{server}"
        );
    }
}

#[test]
fn a_name_with_nothing_usable_is_refused() {
    let text = FILE.replace("\"Sandbox\"", "\"///\"");
    assert!(matches!(parsed(&text), Err(ManifestError::Invalid { .. })));
}
