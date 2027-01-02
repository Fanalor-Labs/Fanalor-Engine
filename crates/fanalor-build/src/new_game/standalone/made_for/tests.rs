use fanalor_testkit::Scratch;

use super::*;
use crate::new_game::standalone::{create, manifest, manifests, Engine, GAME_README, WORKSPACE};
use crate::new_game::tests::digest;
use crate::new_game::{engine_assets, Dimension, Names};

fn version(text: &str) -> Version {
    Version::parse_number(text).unwrap_or_else(|| panic!("{text} is a version"))
}

fn tree(at: &str, since: &str) -> Tree {
    Tree {
        version: version(at),
        since: version(since),
    }
}

fn tagged(tag: &str) -> Engine {
    Engine::Git {
        url: "https://example.com/engine".to_owned(),
        tag: tag.to_owned(),
    }
}

/// A checkout at `at`, its template for `since` when it says one.
fn checkout(scratch: &Scratch, at: &str, since: Option<&str>) -> Engine {
    let root = scratch.join(at);
    let template = root.join("crates/fanalor-build/template");
    std::fs::create_dir_all(&template).expect("folders");
    let core = root.join("crates/fanalor-core");
    std::fs::create_dir_all(&core).expect("folders");
    std::fs::write(core.join("Cargo.toml"), "[package]\n").expect("written");
    std::fs::write(
        root.join("Cargo.toml"),
        format!("[workspace]\n\n[workspace.package]\nversion = \"{at}\"\n"),
    )
    .expect("written");
    if let Some(since) = since {
        std::fs::write(template.join("since.txt"), format!("{since}\n")).expect("written");
    }
    Engine::Path(root)
}

/// What a new project is made of, and the release it last changed in.
///
/// A project is refused on an engine older than that release, so a change
/// to any of it — the template, an asset copied from the engine, what the
/// root manifest takes from the engine's — says here which release it ships in: the next one's, in `template/since.txt` and
/// beside the digest. Leaving the release as it is says that every engine
/// from it on reads the change too.
const PINNED: (&str, u64) = ("0.7.0", 0x92b3_7949_7b4e_55d6);

#[test]
fn a_change_to_what_a_project_is_made_of_says_which_release_it_ships_in() {
    let mut made_of = Vec::new();
    let mut add = |path: &str, bytes: &[u8]| {
        made_of.extend_from_slice(path.as_bytes());
        // A text asset is CRLF in a Windows checkout; no picture or font
        // is UTF-8.
        match std::str::from_utf8(bytes) {
            Ok(text) => made_of.extend_from_slice(text.replace("\r\n", "\n").as_bytes()),
            Err(_) => made_of.extend_from_slice(bytes),
        }
    };
    add("game/README.md", GAME_README.as_bytes());
    for (path, text) in WORKSPACE {
        add(path, text.as_bytes());
    }
    for dimension in [Dimension::D2, Dimension::D3] {
        // As written, the engine's versions, profiles and edition in it, on
        // a tag that no release moves.
        let root = manifest::root(&manifests(dimension), &tagged("v0.0.0")).expect("made");
        add("Cargo.toml", root.text.as_bytes());
        for (path, text) in dimension.files() {
            add(path, text.as_bytes());
        }
        for path in dimension.copied() {
            add(path, engine_assets::bytes(path).expect("built in"));
        }
    }
    let now = (SINCE.trim(), digest(&made_of));
    assert_eq!(
        now, PINNED,
        "what a new project is made of (now {:#x}) or template/since.txt is not what PINNED \
         says: the file names the release the other last changed in, so write there the one a \
         change ships in, and pin both",
        now.1
    );
}

#[test]
fn this_build_s_release_takes_its_own_template() {
    // Fails on a release of the next minor whose since.txt still names the
    // last one's.
    let this = Tree::this();
    assert_eq!(this.refusal(this.release()), None, "{this:?}");
    assert_eq!(refuses_engine(&Engine::release()), Ok(()));
    let forgotten = tree("0.8.0", "0.7.0");
    assert!(forgotten.refusal(forgotten.release()).is_some());
}

#[test]
fn a_release_takes_its_minor_from_the_template_s_patch_on() {
    let hub = tree("0.7.3", "0.7.2");
    for takes in [
        "v0.7.2",
        "v0.7.3",
        "v0.7.9",
        "v0.7.4-rc.1",
        "v0.7.3-studio.2",
    ] {
        assert_eq!(hub.refuses(&tagged(takes)), Ok(()), "{takes}");
    }
    for (refused, side) in [
        ("v0.6.6", "older"),
        ("v0.7.1", "older"),
        ("v0.7.2-rc.1", "older"),
        ("v0.8.0", "newer"),
        ("v0.8.0-rc.1", "newer"),
        ("v1.0.0", "newer"),
    ] {
        let why = hub.refuses(&tagged(refused)).expect_err(refused);
        assert!(why.contains(&format!("it is {side}")), "{refused}: {why}");
        assert!(
            why.contains("v0.7.2 and the later releases of 0.7"),
            "{why}"
        );
        assert!(why.contains(&format!("{refused}'s own tools")), "{why}");
    }
}

#[test]
fn an_engine_from_before_projects_of_their_own_is_not_sent_to_a_hub_it_never_had() {
    let why = tree("0.7.0", "0.7.0")
        .refuses(&tagged("v0.5.3"))
        .expect_err("refused");
    assert!(
        why.contains("needs engine v0.6.0 or later, and here it is v0.7.0"),
        "{why}"
    );
    assert!(!why.contains("own tools"), "{why}");

    let scratch = Scratch::new("fanalor-build-made-for-first");
    let why = tree("0.7.0", "0.7.0")
        .refuses(&checkout(&scratch, "0.5.3", None))
        .expect_err("refused");
    assert!(
        why.contains("is v0.5.3: a project of its own needs"),
        "{why}"
    );
    assert!(!why.contains("own `cargo"), "it has no --standalone: {why}");
}

#[test]
fn a_fork_s_build_metadata_orders_nothing() {
    let scratch = Scratch::new("fanalor-build-made-for-fork");
    let this = tree("0.7.0", "0.7.0");
    let fork = checkout(&scratch, "0.7.0+studio", Some("0.7.0"));
    assert_eq!(this.refuses(&fork), Ok(()));
    assert_eq!(this.refuses(&tagged("v0.7.0+studio")), Ok(()));
    assert!(this.refuses(&tagged("v0.6.6+studio")).is_err());
}

#[test]
fn a_tag_that_names_no_version_is_refused_with_the_checkout_to_use() {
    for tag in ["", "main", "nightly", "0.7.0", "v0.7", "studio-v0.7.0"] {
        let why = tree("0.7.0", "0.7.0")
            .refuses(&tagged(tag))
            .expect_err("refused");
        assert!(
            why.contains(&format!("`{tag}` is not a release's")),
            "{why}"
        );
        assert!(why.contains("check it out"), "{why}");
    }
}

#[test]
fn a_build_on_the_way_to_a_release_is_that_release_s_and_says_it_is_not_out() {
    let main = tree("0.6.6", "0.7.0");
    assert_eq!(main.release().tag(), "v0.7.0");
    assert!(main.refuses(&tagged("v0.6.6")).is_err());
    let why = main.released().expect_err("not out");
    assert!(why.contains("before v0.7.0"), "{why}");
    assert!(why.contains("--engine-path"), "{why}");

    assert_eq!(tree("0.7.0", "0.7.0").released(), Ok(()));
    assert_eq!(tree("0.7.4", "0.7.0").released(), Ok(()));
}

#[test]
fn a_pre_release_takes_its_own_tag_and_the_ones_after_it() {
    let rc = tree("0.7.0-rc.2", "0.7.0");
    assert_eq!(rc.release().tag(), "v0.7.0-rc.2");
    assert_eq!(rc.released(), Ok(()));
    for takes in ["v0.7.0-rc.2", "v0.7.0-rc.10", "v0.7.0", "v0.7.1"] {
        assert_eq!(rc.refuses(&tagged(takes)), Ok(()), "{takes}");
    }
    assert!(rc.refuses(&tagged("v0.7.0-rc.1")).is_err());
    // The release's template may use what came after its pre-release.
    assert!(tree("0.7.0", "0.7.0")
        .refuses(&tagged("v0.7.0-rc.2"))
        .is_err());
}

#[test]
fn a_checkout_is_taken_by_what_it_says_it_is() {
    let scratch = Scratch::new("fanalor-build-made-for");
    let this = tree("0.6.6", "0.7.0");
    // The tree on its way to 0.7.0, and a later patch's.
    for (at, since) in [("0.6.6", "0.7.0"), ("0.7.2", "0.7.1")] {
        let engine = checkout(&scratch, at, Some(since));
        assert_eq!(this.refuses(&engine), Ok(()), "{at}");
    }
    // 0.6.5's has no since.txt; 0.7.3 is on its way to 0.8.0.
    for (at, since, is) in [
        ("0.6.5", None, "v0.6.5"),
        ("0.7.3", Some("0.8.0"), "v0.8.0"),
    ] {
        let why = this.refuses(&checkout(&scratch, at, since)).expect_err(at);
        assert!(why.contains(&format!("is {is}: it is")), "{why}");
        assert!(why.contains("that checkout's own"), "{why}");
    }
}

#[test]
fn a_game_s_own_folder_is_no_engine_and_an_engine_with_no_version_says_so() {
    let scratch = Scratch::new("fanalor-build-made-for-none");
    let manifest = scratch.join("Cargo.toml");
    let game = Engine::Path(scratch.to_path_buf());
    let why = refuses_engine(&game).expect_err("empty");
    assert!(why.contains("is not the engine's"), "{why}");
    // A standalone game's root is a workspace with a version as well.
    std::fs::write(&manifest, "[workspace.package]\nversion = \"0.1.0\"\n").expect("written");
    let why = refuses_engine(&game).expect_err("a game");
    assert!(
        why.contains("is not the engine's: it has no crate"),
        "{why}"
    );
    assert!(!why.contains("v0.1.0"), "{why}");

    let engine = checkout(&scratch, "0.7.0", None);
    let Engine::Path(root) = &engine else {
        panic!("a path");
    };
    std::fs::write(root.join("Cargo.toml"), "[workspace]\n").expect("written");
    let why = refuses_engine(&engine).expect_err("no version");
    assert!(why.contains("gives the engine no version"), "{why}");
}

#[test]
fn an_engine_that_cannot_read_a_project_is_refused_before_anything_is_written() {
    let scratch = Scratch::new("fanalor-build-made-for-create");
    let names = Names::new("my-game", None).expect("a name");
    let dir = scratch.join("game-repo");
    let engines = [
        tagged("v0.6.6"),
        tagged("v99.0.0"),
        tagged("main"),
        checkout(&scratch, "0.6.6", None),
    ];
    for dimension in [Dimension::D2, Dimension::D3] {
        for engine in &engines {
            let refused = create(&dir, &names, dimension, engine).expect_err("refused");
            assert_eq!(Err(refused), refuses_engine(engine), "the reason as asked");
            assert!(!dir.exists(), "{engine:?}: nothing written");
        }
    }
}
