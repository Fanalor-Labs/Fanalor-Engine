//! Release tags read from git, and the clean-tree check an upgrade needs.

use std::path::Path;
use std::process::Command;

use fanalor_testkit::Scratch;

use super::*;

/// `git ls-remote --tags` of an engine repository, recorded: releases out
/// of order, a pre-release, a peeled line and two tags that are not
/// versions.
const LS_REMOTE: &str = "\
1111111111111111111111111111111111111111\trefs/tags/v0.5.3
2222222222222222222222222222222222222222\trefs/tags/v0.6.0
3333333333333333333333333333333333333333\trefs/tags/v0.6.0^{}
4444444444444444444444444444444444444444\trefs/tags/v0.10.0
5555555555555555555555555555555555555555\trefs/tags/v0.7.0-rc.1
6666666666666666666666666666666666666666\trefs/tags/nightly
7777777777777777777777777777777777777777\trefs/tags/v1.0
8888888888888888888888888888888888888888\trefs/heads/main
";

#[test]
fn ls_remote_gives_4_versions_newest_first() {
    let tags: Vec<String> = parse_ls_remote(LS_REMOTE)
        .iter()
        .map(Version::tag)
        .collect();
    assert_eq!(tags, ["v0.10.0", "v0.7.0-rc.1", "v0.6.0", "v0.5.3"]);
}

#[test]
fn a_pre_release_sorts_before_its_release_and_5_bad_tags_are_none() {
    let rc = Version::parse("v0.7.0-rc.1").expect("parses");
    let release = Version::parse("v0.7.0").expect("parses");
    assert!(rc < release);
    let order = [
        "v0.7.0-alpha",
        "v0.7.0-rc.2",
        "v0.7.0-rc.10",
        "v0.7.0-rc.10.1",
        "v0.7.0",
    ];
    let parsed: Vec<Version> = order
        .iter()
        .map(|t| Version::parse(t).expect("parses"))
        .collect();
    for pair in parsed.windows(2) {
        assert!(pair[0] < pair[1], "{} before {}", pair[0], pair[1]);
    }
    assert!(
        Version::parse("v0.7.0-1").expect("parses") < Version::parse("v0.7.0-a").expect("parses")
    );
    for bad in ["0.6.0", "v0.6", "v0.6.0.1", "v0.6.x", "v0.6.0-"] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
}

fn git(folder: &Path, args: &[&str]) {
    let status = Command::new(GIT)
        .args(["-c", "user.name=Hub Test", "-c", "user.email=hub@test"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(status.status.success(), "git {args:?}: {status:?}");
}

#[test]
fn a_dirty_tracked_file_refuses_and_1_commit_clears_it() {
    let dir = Scratch::new("hub-git-dirty");
    let git_program = Path::new(GIT);
    std::fs::write(dir.join("Cargo.toml"), "[workspace]\n").expect("write");
    git(dir.path(), &["init", "--quiet"]);
    git(dir.path(), &["add", "Cargo.toml"]);
    git(dir.path(), &["commit", "--quiet", "-m", "first"]);
    assert_eq!(check_clean(git_program, dir.path()), Ok(()));

    // An untracked file is nothing an upgrade touches.
    std::fs::write(dir.join("notes.txt"), "mine").expect("write");
    assert_eq!(check_clean(git_program, dir.path()), Ok(()));

    std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = []\n").expect("write");
    match check_clean(git_program, dir.path()) {
        Err(Unclean::Changes(lines)) => assert_eq!(lines, [" M Cargo.toml"]),
        other => panic!("expected changes, got {other:?}"),
    }
    git(dir.path(), &["commit", "--quiet", "-am", "second"]);
    assert_eq!(check_clean(git_program, dir.path()), Ok(()));
}

#[test]
fn a_folder_in_no_repository_is_clean_even_with_no_git_at_all() {
    let dir = Scratch::new("hub-git-none");
    // The scratch root may sit inside a repository (a target folder in a
    // checkout); the check is only meaningful where it does not.
    if repository_of(dir.path()).is_some() {
        return;
    }
    let no_git = dir.join("no-such-git");
    assert_eq!(check_clean(&no_git, dir.path()), Ok(()));
}

#[test]
fn a_repository_with_no_git_program_is_unknown_not_clean() {
    let dir = Scratch::new("hub-git-unknown");
    std::fs::create_dir_all(dir.join(".git")).expect("a .git folder");
    let no_git = dir.join("no-such-git");
    assert!(matches!(
        check_clean(&no_git, dir.path()),
        Err(Unclean::Unknown(_))
    ));
}

#[test]
fn a_change_beside_the_project_in_its_repository_is_not_1_of_its_own() {
    let dir = Scratch::new("hub-git-beside");
    let git_program = Path::new(GIT);
    std::fs::create_dir_all(dir.join("game")).expect("folder");
    std::fs::write(dir.join("game/Cargo.toml"), "[workspace]\n").expect("write");
    std::fs::write(dir.join("notes.md"), "one").expect("write");
    git(dir.path(), &["init", "--quiet"]);
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "--quiet", "-m", "first"]);
    std::fs::write(dir.join("notes.md"), "two").expect("write");

    assert_eq!(check_clean(git_program, &dir.join("game")), Ok(()));
    assert!(check_clean(git_program, dir.path()).is_err());
}

#[cfg(unix)]
#[test]
fn a_git_that_never_answers_is_given_up_on_within_its_limit_and_3_s() {
    let dir = Scratch::new("hub-git-slow");
    let slow = dir.join("slow-git");
    std::fs::write(&slow, "#!/bin/sh\nsleep 60\n").expect("write");
    let made = Command::new("chmod").args(["+x"]).arg(&slow).status();
    assert!(made.is_ok_and(|s| s.success()));
    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(300);
    let answer = remote_versions_within(&slow, "https://e", limit);
    assert!(answer.is_err_and(|e| e.contains("no answer")));
    assert!(start.elapsed() < limit + std::time::Duration::from_secs(3));
}

#[test]
fn a_file_is_read_at_1_tag_of_a_remote_and_its_scratch_is_gone_after() {
    let dir = Scratch::new("hub-git-at-tag");
    let remote = dir.join("engine");
    std::fs::create_dir_all(&remote).expect("folder");
    git(&remote, &["init", "--quiet"]);
    std::fs::write(remote.join("Cargo.lock"), "first").expect("write");
    git(&remote, &["add", "Cargo.lock"]);
    git(&remote, &["commit", "--quiet", "-m", "one"]);
    git(&remote, &["tag", "v1.0.0"]);
    std::fs::write(remote.join("Cargo.lock"), "second").expect("write");
    git(&remote, &["commit", "--quiet", "-am", "two"]);
    git(&remote, &["tag", "v1.0.1"]);
    let url = format!("file://{}", remote.display());
    let git_program = Path::new(GIT);

    let scratch = dir.join("fetch");
    let read = file_at_tag(git_program, &url, "v1.0.0", "Cargo.lock", &scratch);
    assert_eq!(read.as_deref(), Ok("first"));
    assert!(!scratch.exists());
    let read = file_at_tag(git_program, &url, "v1.0.1", "Cargo.lock", &scratch);
    assert_eq!(read.as_deref(), Ok("second"));
    let missing = file_at_tag(git_program, &url, "v9.9.9", "Cargo.lock", &scratch);
    assert!(missing.is_err() && !scratch.exists(), "{missing:?}");
}

#[test]
fn a_committed_file_is_tracked_and_an_ignored_and_a_new_one_are_not() {
    let dir = Scratch::new("hub-git-tracked");
    git(&dir, &["init", "--quiet"]);
    std::fs::write(dir.join("Cargo.toml"), "[workspace]\n").expect("write");
    std::fs::write(dir.join(".gitignore"), "Cargo.lock\n").expect("write");
    git(&dir, &["add", "Cargo.toml", ".gitignore"]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("Cargo.lock"), "lock").expect("write");
    std::fs::write(dir.join("new.txt"), "new").expect("write");
    let git_program = Path::new(GIT);
    assert!(is_tracked(git_program, &dir, "Cargo.toml"));
    assert!(!is_tracked(git_program, &dir, "Cargo.lock"));
    assert!(!is_tracked(git_program, &dir, "new.txt"));
}
