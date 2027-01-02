//! A game's build tasks, and the template a new game is made from.
//!
//! The tasks a game needs wherever it lives — `dist`, `dist --web`,
//! `dist --android`, `pack`, `pack-atlas`, `migrate` ([`cli`]) — and `new-game`'s template
//! ([`new_game`]), as a library: the engine repository's `cargo xtask`
//! calls it, and so does the `xtask` of a game in a repository of its own
//! (docs/decisions/184-a-game-in-a-repository-of-its-own.md). The tasks
//! only the engine's repository has (conventions, changelog, release-check,
//! guide, bench, web-size) stay in its `xtask`.

#![warn(missing_docs)]

pub mod cli;
pub mod new_game;
pub mod version;
