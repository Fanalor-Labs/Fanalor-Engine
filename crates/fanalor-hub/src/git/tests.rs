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
