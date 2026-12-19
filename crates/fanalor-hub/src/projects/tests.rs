//! The list of projects and what a project's folder says it is.

use std::path::Path;

use fanalor_testkit::Scratch;

use super::*;
use crate::fixtures::write_project;

const TAG: &str = r#"{ git = "https://e", tag = "v0.6.0" }"#;

#[test]
fn a_list_of_2_survives_a_save_and_a_load_most_recent_first() {
    let dir = Scratch::new("hub-list");
    let file = dir.join("projects.ron");
    let mut list = ProjectList::empty(&file);
    list.add(Project::new("Alpha", dir.join("alpha")))
        .expect("added");
    list.add(Project::new("Beta", dir.join("beta")))
        .expect("added");
    list.opened(&dir.join("beta"), 1_000);
    list.save().expect("saved");

    let read = ProjectList::load(&file).expect("loads");
    let names: Vec<&str> = read.projects().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Beta", "Alpha"]);
    assert_eq!(read.projects()[0].last_opened, Some(1_000));
    assert_eq!(read.projects()[1].last_opened, None);
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .expect("read")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("partial"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn no_file_is_an_empty_list_and_1_folder_is_added_once() {
    let dir = Scratch::new("hub-list-empty");
    let mut list = ProjectList::load(dir.join("projects.ron")).expect("loads");
    assert!(list.projects().is_empty());
    list.add(Project::new("A", dir.join("a"))).expect("added");
    let again = list.add(Project::new("Again", dir.join("a")));
    assert!(again.is_err(), "{again:?}");
    assert_eq!(list.projects().len(), 1);
}

#[test]
fn a_missing_folder_is_flagged_and_removing_it_deletes_0_files() {
    let dir = Scratch::new("hub-missing");
    let present = dir.join("present");
    write_project(&present, "present", TAG);
    let mut list = ProjectList::empty(dir.join("projects.ron"));
    list.add(Project::new("Present", &present)).expect("added");
    list.add(Project::new("Gone", dir.join("gone")))
        .expect("added");

    let missing: Vec<bool> = list.projects().iter().map(Project::is_missing).collect();
    assert_eq!(missing, [true, false], "sorted by name: Gone, Present");

    let files_before = count_files(&present);
    assert!(list.remove(&present));
    assert!(present.join("Cargo.toml").is_file());
    assert_eq!(count_files(&present), files_before);
    assert_eq!(files_before, 3);
    assert!(list.remove(&dir.join("gone")));
    assert!(list.projects().is_empty());
}

fn count_files(folder: &Path) -> usize {
    let mut count = 0;
    let mut stack = vec![folder.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read").flatten() {
            if entry.path().is_dir() {
                stack.push(entry.path());
            } else {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn a_malformed_list_is_kept_aside_twice_and_a_newer_one_untouched() {
    let dir = Scratch::new("hub-list-bad");
    let file = dir.join("projects.ron");
    let mut kept_files = Vec::new();
    for text in ["not ron at all [", "(version: 1, projects: 7)"] {
        std::fs::write(&file, text).expect("write");
        match ProjectList::load(&file) {
            Err(ListError::Malformed { kept, .. }) => {
                assert_eq!(std::fs::read_to_string(&kept).expect("kept"), text);
                kept_files.push(kept);
            }
            other => panic!("expected malformed, got {other:?}"),
        }
        assert!(!file.exists());
    }
    assert_ne!(
        kept_files[0], kept_files[1],
        "the second kept beside the first"
    );

    // A newer list in a shape this Hub cannot parse: refused by its
    // version alone, and not moved.
    let newer = "(version: 2, projects: {\"a\": (path: \"/a\")}, groups: [])";
    std::fs::write(&file, newer).expect("write");
    assert!(matches!(
        ProjectList::load(&file),
        Err(ListError::Newer { version: 2, .. })
    ));
    assert_eq!(std::fs::read_to_string(&file).expect("left"), newer);
}

#[test]
fn a_read_only_list_saves_0_bytes_and_says_why() {
    let dir = Scratch::new("hub-list-read-only");
    let file = dir.join("projects.ron");
    std::fs::write(&file, "(version: 9)").expect("write");
    let mut list = ProjectList::read_only(&file, "a newer Hub's list");
    list.add(Project::new("A", dir.join("a")))
        .expect("added in memory");
    let refused = list.save().expect_err("never written");
    assert!(
        refused.to_string().contains("a newer Hub's list"),
        "{refused}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("left"),
        "(version: 9)"
    );
    assert_eq!(list.read_only_reason(), Some("a newer Hub's list"));
}

#[test]
fn two_hubs_saving_1_list_keep_both_adds_and_the_later_open() {
    let dir = Scratch::new("hub-list-merge");
    let file = dir.join("projects.ron");
    let mut first = ProjectList::empty(&file);
    first
        .add(Project::new("Shared", dir.join("shared")))
        .expect("added");
    first
        .add(Project::new("Doomed", dir.join("doomed")))
        .expect("added");
    first.save().expect("saved");

    let mut second = ProjectList::load(&file).expect("loads");
    second
        .add(Project::new("Second's", dir.join("b")))
        .expect("added");
    second.opened(&dir.join("shared"), 50);
    second.save().expect("saved");

    // The first Hub never saw those; its own changes go on top.
    first
        .add(Project::new("First's", dir.join("a")))
        .expect("added");
    first.remove(&dir.join("doomed"));
    first.opened(&dir.join("shared"), 10);
    first.save().expect("saved");

    let read = ProjectList::load(&file).expect("loads");
    let mut names: Vec<&str> = read.projects().iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["First's", "Second's", "Shared"]);
    let shared = read.get(&dir.join("shared")).expect("kept");
    assert_eq!(shared.last_opened, Some(50), "the later open of the two");
    assert_eq!(first.projects().len(), 3, "the first Hub holds the merge");

    // A project the other Hub removed is not put back by one that kept it.
    let mut third = ProjectList::load(&file).expect("loads");
    first.remove(&dir.join("b"));
    first.save().expect("saved");
    third.opened(&dir.join("a"), 70);
    third.save().expect("saved");
    assert!(ProjectList::load(&file)
        .expect("loads")
        .get(&dir.join("b"))
        .is_none());
}

#[test]
fn a_standalone_folder_reads_as_its_4_parts() {
    let dir = Scratch::new("hub-layout");
    write_project(dir.path(), "my-game", TAG);
    let layout = layout::read(dir.path()).expect("a standalone project");
    assert_eq!(layout.engine.tag(), Some("v0.6.0"));
    assert_eq!(layout.name, "My Game");
    assert_eq!(layout.game_package, "my-game");
    assert_eq!(layout.editor_package, "my-game-editor");
}

#[test]
fn a_folder_without_an_engine_or_an_editor_is_refused_with_the_reason() {
    let dir = Scratch::new("hub-layout-bad");
    write_project(dir.path(), "my-game", TAG);
    std::fs::remove_dir_all(dir.join("editor")).expect("remove");
    let error = layout::read(dir.path()).expect_err("no editor");
    assert!(error.to_string().contains("editor"), "{error}");

    std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = []\n").expect("write");
    assert!(matches!(
        layout::read(dir.path()),
        Err(LayoutError::Engine(crate::engine::EngineError::NoEngine))
    ));
    assert!(matches!(
        layout::read(&dir.join("nothing")),
        Err(LayoutError::NotAFolder(_))
    ));
}

#[test]
fn ago_says_4_spans_in_words() {
    assert_eq!(ago(None, 100), "never");
    assert_eq!(ago(Some(100), 130), "just now");
    assert_eq!(ago(Some(0), 120), "2 minutes ago");
    assert_eq!(ago(Some(0), 3_600), "1 hour ago");
    assert_eq!(ago(Some(0), 3 * 86_400), "3 days ago");
}
