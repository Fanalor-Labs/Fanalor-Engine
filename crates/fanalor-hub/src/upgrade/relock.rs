//! The project's `Cargo.lock` after its engine pin moved: the engine's own
//! lock for the new tag (stage 184's `reseed_lock`) — the one this Hub
//! carries when the tag is its own, else that tag's `Cargo.lock` read from
//! the engine's repository — or, when neither can be had, the project's
//! kept for cargo to re-lock what the move forces.
//!
//! Never `cargo update`: it would move every third-party crate to the
//! newest its requirement allows, past what the release was tested with.

use std::path::Path;

use fanalor_build::new_game::standalone::{reseed_lock, reseed_lock_from, Engine};

use crate::git;

/// What became of the project's lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relock {
    /// It holds the lock this Hub carries, its own release's, with the
    /// project's own additions kept.
    Carried,
    /// It holds the tag's lock as the engine's repository has it, with the
    /// project's own additions kept.
    Fetched,
    /// It was left as it was, for the reason given.
    Left(String),
}

/// Reseeds the lock of the project at `folder`, whose `fanalor-*` crates
/// were just moved to `tag` of the repository at `url`: from the lock
/// this Hub carries when `tag` is its own release, else from `tag`'s
/// `Cargo.lock` fetched with `git` into `scratch` (a folder that must not
/// exist, removed after). When the fetch fails the lock is left
/// ([`Relock::Left`], saying what that means) rather than the upgrade
/// refused: offline, or a repository that has no lock at that tag.
pub fn relock(
    folder: &Path,
    url: &str,
    tag: &str,
    git_program: &Path,
    scratch: &Path,
) -> Result<Relock, String> {
    let engine = Engine::Git {
        url: url.to_owned(),
        tag: tag.to_owned(),
    };
    if Some(tag) == own_tag().as_deref() {
        reseed_lock(folder, &engine)?;
        return Ok(Relock::Carried);
    }
    match git::file_at_tag(git_program, url, tag, "Cargo.lock", scratch) {
        Ok(lock) => {
            reseed_lock_from(folder, &engine, &lock)?;
            Ok(Relock::Fetched)
        }
        Err(e) => Ok(Relock::Left(kept(tag, &e))),
    }
}

/// The tag of this Hub's own release, whose lock it carries.
pub fn own_tag() -> Option<String> {
    match Engine::release() {
        Engine::Git { tag, .. } => Some(tag),
        Engine::Path(_) => None,
    }
}

/// What keeping the project's lock means, after `fetching` failed.
fn kept(tag: &str, fetching: &str) -> String {
    format!(
        "{tag}'s Cargo.lock could not be read from the engine's repository ({fetching}), so the project's is kept. \
         The build re-locks the engine's crates; a crate new in {tag} takes the newest version its requirement allows, \
         not the one {tag} was tested with, and the third-party versions in the project's Cargo.toml are not moved — \
         a dependency the engine moved a major version past can then be built in both versions."
    )
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use fanalor_testkit::Scratch;

    use super::*;

    /// A project's own lock: its game, and one crate it added.
    const GAME_LOCK: &str = "version = 4\n\n[[package]]\nname = \"my-game\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"its-own-crate\"\nversion = \"1.2.3\"\n";

    fn project(dir: &Path, url: &str, tag: &str) {
        crate::fixtures::write_project(
            dir,
            "my-game",
            &format!("{{ git = \"{url}\", tag = \"{tag}\" }}"),
        );
        std::fs::write(dir.join("Cargo.lock"), GAME_LOCK).expect("lock");
    }

    fn lock_of(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("Cargo.lock")).expect("lock")
    }

    fn git(folder: &Path, args: &[&str]) {
        let output = Command::new(git::GIT)
            .args(["-c", "user.name=Hub Test", "-c", "user.email=hub@test"])
            .args(args)
            .current_dir(folder)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    #[test]
    fn the_hubs_own_tag_takes_the_lock_it_carries_and_keeps_the_projects_2_packages() {
        let dir = Scratch::new("hub-relock-own");
        let tag = own_tag().expect("a release");
        let url = "https://example.com/engine";
        project(&dir.join("game"), url, &tag);
        let relocked = relock(
            &dir.join("game"),
            url,
            &tag,
            Path::new(git::GIT),
            &dir.join("f"),
        );
        assert_eq!(relocked, Ok(Relock::Carried));
        let lock = lock_of(&dir.join("game"));
        assert!(lock.contains("name = \"wgpu\""), "the engine's");
        assert!(lock.contains("name = \"my-game\"") && lock.contains("name = \"its-own-crate\""));
    }

    #[test]
    fn another_tag_takes_its_lock_from_the_engines_repository() {
        let dir = Scratch::new("hub-relock-fetched");
        let engine = dir.join("engine");
        std::fs::create_dir_all(&engine).expect("folder");
        git(&engine, &["init", "--quiet"]);
        let tagged = "version = 4\n\n[[package]]\nname = \"wgpu-types\"\nversion = \"99.0.0\"\n";
        std::fs::write(engine.join("Cargo.lock"), tagged).expect("write");
        git(&engine, &["add", "Cargo.lock"]);
        git(&engine, &["commit", "--quiet", "-m", "the release"]);
        git(&engine, &["tag", "v99.0.0"]);
        let url = format!("file://{}", engine.display());
        project(&dir.join("game"), &url, "v99.0.0");

        let scratch = dir.join("fetch");
        let relocked = relock(
            &dir.join("game"),
            &url,
            "v99.0.0",
            Path::new(git::GIT),
            &scratch,
        );
        assert_eq!(relocked, Ok(Relock::Fetched));
        let lock = lock_of(&dir.join("game"));
        assert!(lock.contains("version = \"99.0.0\""), "{lock}");
        assert!(lock.contains("name = \"its-own-crate\""), "{lock}");
        assert!(!scratch.exists());
    }

    #[test]
    fn a_tag_whose_lock_cannot_be_read_leaves_it_byte_for_byte_and_says_what_that_risks() {
        let dir = Scratch::new("hub-relock-left");
        let url = format!("file://{}", dir.join("no-such-engine").display());
        project(&dir.join("game"), &url, "v0.0.1");
        let relocked = relock(
            &dir.join("game"),
            &url,
            "v0.0.1",
            Path::new(git::GIT),
            &dir.join("f"),
        );
        match relocked {
            Ok(Relock::Left(why)) => {
                assert!(
                    why.contains("v0.0.1") && why.contains("both versions"),
                    "{why}"
                );
            }
            other => panic!("expected the lock left, got {other:?}"),
        }
        assert_eq!(lock_of(&dir.join("game")), GAME_LOCK);
    }
}
