//! A dedicated server: a scene run headless and authoritatively at a fixed
//! tick, with clients joining over UDP and WebSockets.
//!
//! The binary (`fanalor-server`) runs a scene with no game code; a game
//! that wants its own logic on the server builds its own binary on
//! [`Server`] the way it builds its player — `Server::open(game_app, …)` —
//! and its ticks run there exactly as in the player, `tick.net` included.
//! Unreal's dedicated server and Godot's `--headless` export are the same
//! idea: the game, minus the window, plus the sockets.
//!
//! A game whose traffic goes through a transport of its own — encrypted, say
//! — puts it around the server's sockets with
//! [`NetConfig::wrapper`](fanalor_core::net::NetConfig::wrapper) in
//! [`ServerOptions::host`], in the library and on the command line alike, or
//! hosts on one already made with [`Server::new_on`].
//!
//! A game that hosts *and plays* — a listen server — needs none of this:
//! it calls `tick.net.host(&HostOptions::default().with_listen(true))`
//! from its own player.

#![warn(missing_docs)]

pub mod args;
pub mod cli;
mod error;
mod options;
pub mod pacer;
mod server;

pub use error::ServerError;
pub use options::{ServerOptions, DEFAULT_TICK_RATE};
pub use pacer::Pacer;
pub use server::Server;
