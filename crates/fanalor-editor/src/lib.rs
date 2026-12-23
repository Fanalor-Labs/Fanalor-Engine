//! The editor: the engine's window with a scene view, hierarchy, inspector
//! and undo around it, and a game's own library loaded to play in it.
//!
//! A library whose one public item is [`main`], so that a game's own
//! workspace can build the editor beside its game — a launcher crate whose
//! `main` calls it (docs/decisions/184-a-game-in-a-repository-of-its-own.md)
//! — and `cargo run -p fanalor-editor` is this crate's binary calling the
//! same. Every subsystem it shares with the player lives in the engine's
//! crates; what is here is the editing.

#![warn(missing_docs)]
// A game library is never unloaded while the editor runs, and unloading
// one is the only `unsafe` the editor ever needed (`game.rs`).
#![forbid(unsafe_code)]

mod atlas_doc;
mod bridge;
mod camera2d;
mod clipboard;
mod console;
mod delete;
mod document;
mod drag;
mod edit_keys;
mod editor;
mod euler_hint;
mod game;
mod gizmo;
mod grab;
mod grab3d;
mod icons;
mod instance;
mod joints;
mod launch;
mod light_units;
mod marquee;
mod multi_edit;
mod netplay;
mod pack_atlas;
mod paint;
mod panels;
mod particle_preview;
mod picking;
mod play;
mod prefab;
mod prefab_mode;
mod project_settings;
mod recovery;
mod scene_dialogs;
mod scene_file;
mod search;
mod selection;
mod shape_edit;
mod snap;
mod snap3d;
mod spawn;
mod surface_doc;
mod timeline;
mod tool;
mod undo;
mod view;
mod view3d;
mod weight_paint;

pub use launch::main;
