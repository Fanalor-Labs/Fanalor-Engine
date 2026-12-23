//! Why a rebuild of the game did not replace the running one: a line for
//! where the person looks, and the whole reason.

use fanalor_core::game::library::LoadError;
use fanalor_core::game::stamp::Mismatch;

/// Why the last build did not replace the running game: one line to show
/// over the scene and atop the Game menu, and the whole reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What happened, and what to do about it when one thing will do.
    pub(crate) headline: &'static str,
    /// The whole of it: cargo's errors, or why the library was refused.
    pub(crate) details: String,
}

impl Failure {
    /// The game did not compile, or cargo could not be run: `details` is
    /// what cargo said.
    pub(super) fn build_failed(details: String) -> Self {
        Self {
            headline: "Build failed: the old code runs",
            details,
        }
    }

    /// The game built, but its library was not swapped in: `details` is
    /// why.
    pub(super) fn not_loaded(details: String) -> Self {
        Self {
            headline: "The rebuilt game was not loaded",
            details,
        }
    }

    /// A library held until the network session ends, which has not:
    /// `details` is why it may not.
    pub(super) fn waiting(details: String) -> Self {
        Self {
            headline: "The rebuilt game waits for the network session to end",
            details,
        }
    }

    /// A library the build made that its stamp refused.
    ///
    /// The build uses this editor's packages, profile and target folder,
    /// so a library it makes that the stamp refuses was built from what
    /// this editor no longer is — the engine types the game shares with it
    /// moved (other features or versions resolved, a type's layout
    /// changed), another engine version or toolchain was picked up — and
    /// only an editor built again loads it.
    pub(super) fn refused(error: &LoadError) -> Self {
        let LoadError::Refused { mismatch, .. } = error else {
            return Self::not_loaded(error.to_string());
        };
        let headline = match mismatch {
            Mismatch::Types => {
                "The rebuilt game's engine types no longer match this editor's: \
                 close the editor and open it again"
            }
            Mismatch::Engine { .. } => {
                "The game was rebuilt against another engine version: \
                 close the editor and open it again"
            }
            Mismatch::Compiler { .. } => {
                "The game was rebuilt by another Rust compiler: \
                 close the editor and open it again"
            }
            Mismatch::Protocol { .. } => {
                "The game was rebuilt for another plugin protocol: \
                 close the editor and open it again"
            }
            _ => "The rebuilt game does not match this editor: close the editor and open it again",
        };
        Self {
            headline,
            details: format!("{error}\n\n{AGAIN}"),
        }
    }
}

/// What opening the editor again means: a fresh build of it and the game
/// together, which the Hub's Open does and an executable started on its
/// own does not.
const AGAIN: &str = "Opened again from the Hub, the editor and the game are built together \
                     first. Started any other way, build them together first \
                     (`cargo build -p <editor> -p <game>`): an editor executable started on \
                     its own is not rebuilt.";

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    fn refused(mismatch: Mismatch) -> Failure {
        Failure::refused(&LoadError::Refused {
            path: PathBuf::from("/t/debug/libmy_game.so"),
            mismatch,
        })
    }

    #[test]
    fn every_refusal_of_a_rebuilt_library_asks_for_a_new_editor() {
        let refusals = [
            refused(Mismatch::Types),
            refused(Mismatch::Engine {
                library: "0.6.1".to_owned(),
                host: "0.6.0".to_owned(),
            }),
            refused(Mismatch::Compiler {
                library: "rustc 1.98.0".to_owned(),
                host: "rustc 1.97.0".to_owned(),
            }),
            refused(Mismatch::Protocol {
                library: 2,
                host: 1,
            }),
            refused(Mismatch::Profile {
                library_debug: false,
                host_debug: true,
            }),
        ];
        for failure in &refusals {
            assert!(
                failure
                    .headline
                    .ends_with("close the editor and open it again"),
                "{failure:?}"
            );
            assert!(failure.details.contains("libmy_game.so"), "{failure:?}");
            assert!(failure.details.contains("from the Hub"), "{failure:?}");
        }
        // Each says which way it differs.
        assert!(refusals[1].headline.contains("engine version"));
        assert!(refusals[2].headline.contains("compiler"));
    }

    #[test]
    fn a_library_that_would_not_open_is_said_as_it_is() {
        let missing = Failure::refused(&LoadError::Missing(PathBuf::from("/t/libmy_game.so")));
        assert!(
            !missing.headline.contains("close the editor"),
            "{missing:?}"
        );
        assert!(
            missing.details.contains("build the game first"),
            "{missing:?}"
        );
    }
}
