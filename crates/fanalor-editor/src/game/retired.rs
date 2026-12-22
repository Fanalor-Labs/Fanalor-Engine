//! The game libraries the editor is done with — replaced by a rebuild,
//! unloaded, refused at install — kept loaded until it exits (see
//! `game.rs`), and what their copies hold on disk.
//!
//! Each was loaded from a copy beside the library
//! (`fanalor_core::game::library`), and a copy stays as long as its
//! library is mapped. Once the editor has exited, the next load of a game
//! into that folder — by the editor opened again, or any other — removes
//! them, as `cargo clean` does. On Linux a debug game's library carries its
//! debug information (the platformer's is ~180 MB, ~6 MB of it code and
//! data); Windows (a `.pdb`) and macOS (the object files, or a `.dSYM`)
//! keep it outside the library, so their copies are a few megabytes. The
//! sizes are the files': on a file system that shares the copies' blocks
//! with the library (btrfs, XFS), the disk holds less.

use fanalor_core::game::library::GameLibrary;

/// From how many bytes of retired copies the editor says so over the
/// scene: 2 GiB. The copies sit beside a debug target folder that already
/// holds several gigabytes of the engine's build, so below this they are a
/// small share of it; past it — about a dozen reloads of a Linux debug
/// game the platformer's size, hundreds elsewhere — a restart giving it
/// back is worth knowing.
pub(crate) const SAY_FROM: u64 = 2 * 1024 * 1024 * 1024;

/// The libraries retired so far, and their copies' size.
#[derive(Debug, Default)]
pub(crate) struct Retired {
    count: usize,
    bytes: u64,
}

impl Retired {
    /// Lets go of `library` without unloading it, its copy `bytes` long:
    /// it stays mapped until the editor exits, so nothing still holding
    /// its code can reach unmapped pages.
    pub(crate) fn retire(&mut self, library: GameLibrary, bytes: u64) {
        self.add(bytes);
        log::info!(
            "{} is no longer the game; kept loaded until the editor exits \
             ({} retired, {} on disk in all)",
            library.path().display(),
            self.count,
            size(self.bytes)
        );
        drop(library);
    }

    fn add(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes = self.bytes.saturating_add(bytes);
    }

    /// What the Game menu says, once one is retired.
    pub(crate) fn said(&self) -> Option<String> {
        (self.count > 0).then(|| {
            format!(
                "{} game librar{} done with, kept loaded: up to {} on disk until the editor is \
                 restarted and loads its game again",
                self.count,
                if self.count == 1 { "y" } else { "ies" },
                size(self.bytes)
            )
        })
    }

    /// What is said over the scene: the same, once past [`SAY_FROM`].
    pub(crate) fn notice(&self) -> Option<String> {
        if self.bytes < SAY_FROM {
            return None;
        }
        self.said()
    }
}

/// `bytes` for a person: megabytes up to a gigabyte, gigabytes after.
fn size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let megabytes = bytes as f64 / MB;
    if megabytes < 1024.0 {
        format!("{megabytes:.0} MB")
    } else {
        format!("{:.1} GB", megabytes / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_copies_are_said_in_the_menu_and_over_the_scene_past_the_threshold() {
        let mut retired = Retired::default();
        assert_eq!(retired.said(), None, "none retired");

        retired.add(179 * 1024 * 1024);
        let said = retired.said().expect("one retired");
        assert!(
            said.starts_with("1 game library done with, kept loaded: up to 179 MB"),
            "{said}"
        );
        assert_eq!(retired.notice(), None, "far below the threshold");

        for _ in 0..11 {
            retired.add(179 * 1024 * 1024);
        }
        let notice = retired.notice().expect("past 2 GiB");
        assert!(notice.contains("12 game libraries"), "{notice}");
        assert!(notice.contains("2.1 GB"), "{notice}");
        assert!(
            notice.ends_with("restarted and loads its game again"),
            "{notice}"
        );
    }
}
