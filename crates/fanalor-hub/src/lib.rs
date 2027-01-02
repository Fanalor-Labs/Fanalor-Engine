//! Fanalor Hub: the window a user downloads to create, open and upgrade
//! game projects without typing cargo, as Unity Hub and Fyrox's project
//! manager are used (docs/decisions/185-the-project-manager.md).
//!
//! A project is a workspace of its own pinned to an engine tag (stage
//! 184). Rust has no stable ABI a prebuilt editor could load a game
//! through, so the Hub does what Fyrox's project manager does: it builds
//! each project's editor with the user's own `cargo` and launches it —
//! sharing one build folder per engine version between projects, and
//! preparing a version in the background before it is opened.
//!
//! The logic is this library, for tests; `main.rs` opens the window.

#![warn(missing_docs)]

pub mod build;
pub mod by_hand;
pub mod engine;
pub mod generator;
pub mod git;
pub mod hub;
pub mod jobs;
pub mod launch;
pub mod lock;
pub mod paths;
pub mod picker;
pub mod process;
pub mod projects;
pub mod toolchain;
pub mod ui;
pub mod upgrade;

#[cfg(test)]
mod fixtures;
