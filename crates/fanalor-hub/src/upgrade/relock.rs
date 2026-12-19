//! The project's `Cargo.lock` after its engine pin moved: the engine's own
//! lock for the new tag when this Hub carries it (stage 184's
//! `reseed_lock`), else left for cargo to re-lock the moved crates alone.
//!
//! Never `cargo update`: it would move every third-party crate to the
//! newest its requirement allows, past what the release was tested with.

use std::path::Path;

use fanalor_build::new_game::standalone::{reseed_lock, Engine};

/// What became of the project's lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relock {
    /// It now holds the engine's lock for the tag, with the project's own
    /// additions kept.
    Reseeded,
    /// It was left as it was, for the reason given: the build re-locks
    /// only the engine's crates, which the moved pin names, and any crate
    /// the new engine cannot build with.
    Left(String),
}

/// Reseeds the lock of the project at `folder`, whose `fanalor-*` crates
/// were just moved to `tag` of the repository at `url`. This Hub carries
/// the engine's lock of its own release only (`Engine::release`); for any
/// other tag the lock is left ([`Relock::Left`]) rather than the upgrade
/// refused, since a Hub upgrading to a release other than its own is the
/// ordinary case — an older Hub, a newer project.
pub fn relock(folder: &Path, url: &str, tag: &str) -> Result<Relock, String> {
    let Engine::Git { tag: carried, .. } = Engine::release() else {
        return Err("this Hub's own engine is no release".to_owned());
    };
    if carried != tag {
        return Ok(Relock::Left(format!(
            "This Hub carries the engine's Cargo.lock of {carried}, not of {tag}: the project's lock is kept, and the build re-locks only the engine's crates and any crate {tag} needs newer."
        )));
    }
    let engine = Engine::Git {
        url: url.to_owned(),
        tag: tag.to_owned(),
    };
    reseed_lock(folder, &engine)?;
    Ok(Relock::Reseeded)
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::Scratch;

    use super::*;

    const URL: &str = "https://example.com/engine";
    /// A project's own lock: its game, and one crate it added.
    const GAME_LOCK: &str = "version = 4\n\n[[package]]\nname = \"my-game\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"its-own-crate\"\nversion = \"1.2.3\"\n";

    fn project(dir: &Path, tag: &str) {
        crate::fixtures::write_project(
            dir,
            "my-game",
            &format!("{{ git = \"{URL}\", tag = \"{tag}\" }}"),
        );
        std::fs::write(dir.join("Cargo.lock"), GAME_LOCK).expect("lock");
    }

    #[test]
    fn the_hubs_own_tag_takes_the_engines_lock_and_keeps_the_projects_2_packages() {
        let dir = Scratch::new("hub-relock-own");
        let Engine::Git { tag, .. } = Engine::release() else {
            panic!("a release");
        };
        project(dir.path(), &tag);
        assert_eq!(relock(dir.path(), URL, &tag), Ok(Relock::Reseeded));
        let lock = std::fs::read_to_string(dir.path().join("Cargo.lock")).expect("lock");
        assert!(lock.contains("name = \"wgpu\""), "the engine's");
        assert!(lock.contains("name = \"my-game\"") && lock.contains("name = \"its-own-crate\""));
    }

    #[test]
    fn another_tag_leaves_the_lock_byte_for_byte_and_says_why() {
        let dir = Scratch::new("hub-relock-other");
        project(dir.path(), "v0.0.1");
        match relock(dir.path(), URL, "v0.0.1") {
            Ok(Relock::Left(why)) => assert!(why.contains("v0.0.1"), "{why}"),
            other => panic!("expected the lock left, got {other:?}"),
        }
        let lock = std::fs::read_to_string(dir.path().join("Cargo.lock")).expect("lock");
        assert_eq!(lock, GAME_LOCK);
    }
}
