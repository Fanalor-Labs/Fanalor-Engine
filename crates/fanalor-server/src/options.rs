//! How a server runs: where it listens, its tick rate, its lobby.

use fanalor_core::net::HostOptions;

/// The tick rate a server runs at unless told otherwise: the physics step's.
pub const DEFAULT_TICK_RATE: u32 = 60;

/// How a server runs.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_server::ServerOptions as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         host: s.host,
///         tick_rate: s.tick_rate,
///         lobby: s.lobby,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ServerOptions {
    /// Where it listens, and the session's configuration. `listen` is
    /// ignored: a dedicated server has no player of its own.
    pub host: HostOptions,
    /// Ticks a second: each one frame of the scene, its fixed steps, and
    /// one receive and one flush of the network. At least 1.
    pub tick_rate: u32,
    /// A lobby before the match, turned on for the game's session before it
    /// hosts. `None` leaves the game's own choice (an app built
    /// [`with_lobby`](fanalor_core::App::with_lobby) keeps its lobby). The server has no
    /// player, so the lobby's host is its first player in, passed on in
    /// join order; the server's game may start the match itself too.
    pub lobby: Option<fanalor_core::net::LobbyConfig>,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            host: HostOptions::default(),
            tick_rate: DEFAULT_TICK_RATE,
            lobby: None,
        }
    }
}
