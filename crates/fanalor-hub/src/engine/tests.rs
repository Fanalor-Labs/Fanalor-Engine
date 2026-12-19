//! Reading a project's engine version, and rewriting it.

use std::path::{Path, PathBuf};

use super::*;

/// A standalone project's root manifest, as 184's generator writes it in
/// shape: comments, a third-party crate between two engine crates, one
/// engine crate as a dotted table, and profiles after.
const TAGGED: &str = r#"# My Game: the game, its editor, its tools.
[workspace]
resolver = "2"
members = ["game", "editor", "xtask", "mcp"]

[workspace.dependencies]
# The engine.
fanalor-core = { git = "https://github.com/Fanalor-Labs/Fanalor-Engine", tag = "v0.6.0" }
fanalor-editor = { git = "https://github.com/Fanalor-Labs/Fanalor-Engine",   tag = "v0.6.0" } # the editor
serde = { version = "1.0.229", features = ["derive"] }
fanalor-scene.git = "https://github.com/Fanalor-Labs/Fanalor-Engine"
fanalor-scene.tag = "v0.6.0"
glam = "0.33.3"

[profile.dev]
opt-level = 1
"#;

fn here() -> &'static Path {
    Path::new("/projects/my-game")
}

#[test]
fn a_tag_is_the_version_of_all_3_engine_crates() {
    let source = read_manifest(TAGGED, here()).expect("reads");
    assert_eq!(
        source,
        EngineSource::Git {
            url: "https://github.com/Fanalor-Labs/Fanalor-Engine".to_owned(),
            tag: "v0.6.0".to_owned(),
        }
    );
    assert_eq!(source.label(), "v0.6.0");
}

#[test]
fn a_path_engine_reads_as_path_resolved_from_the_project() {
    let text = r#"
[workspace.dependencies]
fanalor-core = { path = "../engine/crates/fanalor-core" }
fanalor-editor = { path = "../engine/crates/fanalor-editor" }
"#;
    let source = read_manifest(text, here()).expect("reads");
    assert_eq!(
        source,
        EngineSource::Path(PathBuf::from(
            "/projects/my-game/../engine/crates/fanalor-core"
        ))
    );
    assert_eq!(source.label(), "path");
    assert_eq!(source.tag(), None);
}

#[test]
fn malformed_and_engineless_manifests_are_refused_with_2_reasons() {
    assert!(matches!(
        read_manifest("[workspace\nmembers = 1", here()),
        Err(EngineError::Malformed(_))
    ));
    let no_engine = "[workspace.dependencies]\nserde = \"1\"\n";
    assert_eq!(read_manifest(no_engine, here()), Err(EngineError::NoEngine));
    assert_eq!(read_manifest("", here()), Err(EngineError::NoEngine));
}

#[test]
fn two_tags_or_a_path_beside_a_tag_are_mixed() {
    let two_tags = r#"
[workspace.dependencies]
fanalor-core = { git = "https://e", tag = "v0.6.0" }
fanalor-scene = { git = "https://e", tag = "v0.6.1" }
"#;
    let error = read_manifest(two_tags, here()).expect_err("mixed");
    assert!(matches!(error, EngineError::Mixed { .. }), "{error:?}");
    assert!(error.to_string().contains("v0.6.1"), "{error}");
    let path_and_tag = r#"
[workspace.dependencies]
fanalor-core = { path = "../e/crates/fanalor-core" }
fanalor-scene = { git = "https://e", tag = "v0.6.0" }
"#;
    assert!(matches!(
        read_manifest(path_and_tag, here()),
        Err(EngineError::Mixed { .. })
    ));
}

#[test]
fn a_branch_a_commit_and_a_registry_version_are_3_unsupported_forms() {
    for (entry, form) in [
        (r#"{ git = "https://e", branch = "main" }"#, "a git branch"),
        (r#"{ git = "https://e", rev = "abc123" }"#, "a git commit"),
        (r#""0.6.0""#, "a crates.io version"),
    ] {
        let text = format!("[workspace.dependencies]\nfanalor-core = {entry}\n");
        let error = read_manifest(&text, here());
        // A bare string is no table: not an engine entry the Hub can read.
        if entry.starts_with('"') {
            assert_eq!(error, Err(EngineError::NoEngine), "{entry}");
            continue;
        }
        assert_eq!(
            error,
            Err(EngineError::Unsupported {
                krate: "fanalor-core".to_owned(),
                form: form.to_owned(),
            }),
            "{entry}"
        );
    }
}

#[test]
fn a_missing_manifest_is_unreadable_and_names_its_path() {
    let folder = Path::new("/no/such/project");
    match read(folder) {
        Err(EngineError::Unreadable { path, .. }) => assert_eq!(path, folder.join("Cargo.toml")),
        other => panic!("expected unreadable, got {other:?}"),
    }
}

#[test]
fn retag_changes_all_3_engine_tags_and_not_one_other_byte() {
    let moved = retag(TAGGED, "v0.6.2").expect("retags");
    let expected = TAGGED.replace("\"v0.6.0\"", "\"v0.6.2\"");
    assert_eq!(moved, expected);
    assert_eq!(moved.matches("v0.6.2").count(), 3);
    assert_eq!(
        read_manifest(&moved, here()).expect("reads").tag(),
        Some("v0.6.2")
    );
}

#[test]
fn retag_refuses_a_path_engine_and_a_mixed_one() {
    let path = "[workspace.dependencies]\nfanalor-core = { path = \"../e\" }\n";
    assert!(matches!(
        retag(path, "v0.6.2"),
        Err(EngineError::Unsupported { .. })
    ));
    let mixed = r#"
[workspace.dependencies]
fanalor-core = { git = "https://e", tag = "v0.6.0" }
fanalor-scene = { git = "https://e", tag = "v0.5.3" }
"#;
    assert!(matches!(
        retag(mixed, "v0.6.2"),
        Err(EngineError::Mixed { .. })
    ));
}

#[test]
fn retag_keeps_1_single_quoted_tag_single_quoted_and_1_double_quoted_double() {
    let quoted = r#"[workspace.dependencies]
fanalor-core = { git = "https://e", tag = 'v0.6.0' }
fanalor-scene = { git = "https://e", tag = "v0.6.0" }
"#;
    let moved = retag(quoted, "v0.6.2").expect("retags");
    assert_eq!(
        moved,
        quoted
            .replace("'v0.6.0'", "'v0.6.2'")
            .replace("\"v0.6.0\"", "\"v0.6.2\"")
    );
    // A tag a literal string cannot hold is written double-quoted.
    let odd = retag(quoted, "v0.6.2-it's").expect("retags");
    assert_eq!(odd.matches(r#"tag = "v0.6.2-it's""#).count(), 2);
}
