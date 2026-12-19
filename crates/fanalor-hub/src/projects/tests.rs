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
    assert!(!dir.join("projects.ron.partial").exists());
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
fn a_malformed_list_is_kept_aside_and_a_newer_one_untouched() {
    let dir = Scratch::new("hub-list-bad");
    let file = dir.join("projects.ron");
    std::fs::write(&file, "not ron at all [").expect("write");
    match ProjectList::load(&file) {
        Err(ListError::Malformed { kept, .. }) => {
            assert_eq!(
                std::fs::read_to_string(kept).expect("kept"),
                "not ron at all ["
            );
        }
        other => panic!("expected malformed, got {other:?}"),
    }
    assert!(!file.exists());

    std::fs::write(&file, "(version: 2, projects: [])").expect("write");
    assert!(matches!(
        ProjectList::load(&file),
        Err(ListError::Newer { version: 2, .. })
    ));
    assert_eq!(
        std::fs::read_to_string(&file).expect("left"),
        "(version: 2, projects: [])"
    );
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
