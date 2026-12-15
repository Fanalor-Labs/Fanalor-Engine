//! What a game tells the lobby screen, what can stop it opening, and what a
//! frame of it answers.

use std::fmt;

use fanalor_net::{Advertise, HostOptions, LobbyConfig, SearchOptions};
use fanalor_scene::SceneError;

use crate::lobby::LOBBY_PREFAB;

/// How the screen hosts, looks for and joins games.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::lobby::LobbyScreenConfig as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         prefab: s.prefab,
///         game: s.game,
///         host: s.host,
///         lobby: s.lobby,
///         search: s.search,
///         address: s.address,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct LobbyScreenConfig {
    /// The prefab, under the asset root: [`LOBBY_PREFAB`] unless a game has
    /// its own.
    pub prefab: String,
    /// The game's id on the LAN: what its servers advertise and a search
    /// asks for, so another game's servers are not listed.
    pub game: String,
    /// How Host hosts: ports, the session's config (which Join joins with
    /// too) and LAN discovery. `listen` is always on — the player hosting
    /// plays. An [`Advertise`] with an empty name is named after the
    /// player ("Ada's game"), and one with no game id takes
    /// [`game`](Self::game).
    pub host: HostOptions,
    /// The lobby's rules, turned on at open if the game has not turned it
    /// on itself ([`Net::enable_lobby`](crate::Net::enable_lobby)).
    pub lobby: LobbyConfig,
    /// How Find on LAN looks: the probe port, how long, which addresses
    /// besides the broadcast. Its game and fingerprint are filled in.
    pub search: SearchOptions,
    /// What the address field starts with.
    pub address: String,
}

impl Default for LobbyScreenConfig {
    fn default() -> Self {
        Self {
            prefab: LOBBY_PREFAB.to_owned(),
            game: String::new(),
            host: HostOptions::default()
                .with_discovery(Some(Advertise::default().with_name(String::new()))),
            lobby: LobbyConfig::default(),
            search: SearchOptions::default(),
            address: if cfg!(target_arch = "wasm32") {
                format!("ws://127.0.0.1:{}", fanalor_net::DEFAULT_WEBSOCKET_PORT)
            } else {
                format!("udp://127.0.0.1:{}", fanalor_net::DEFAULT_UDP_PORT)
            },
        }
    }
}

impl LobbyScreenConfig {
    /// This, with [`prefab`](Self::prefab) set.
    pub fn with_prefab(mut self, prefab: impl Into<String>) -> Self {
        self.prefab = prefab.into();
        self
    }

    /// This, with [`game`](Self::game) set.
    pub fn with_game(mut self, game: impl Into<String>) -> Self {
        self.game = game.into();
        self
    }

    /// This, with [`host`](Self::host) set.
    pub fn with_host(mut self, host: HostOptions) -> Self {
        self.host = host;
        self
    }

    /// This, with [`lobby`](Self::lobby) set.
    pub fn with_lobby(mut self, lobby: LobbyConfig) -> Self {
        self.lobby = lobby;
        self
    }

    /// This, with [`search`](Self::search) set.
    pub fn with_search(mut self, search: SearchOptions) -> Self {
        self.search = search;
        self
    }

    /// This, with [`address`](Self::address) set.
    pub fn with_address(mut self, address: impl Into<String>) -> Self {
        self.address = address.into();
        self
    }
}

impl LobbyScreenConfig {
    /// The default screen for the game `game`.
    pub fn for_game(game: &str) -> Self {
        Self {
            game: game.to_owned(),
            ..Self::default()
        }
    }
}

/// Why the screen could not open.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::lobby::LobbyScreenError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::BadPath(..) | E::Spawn(..) | E::Empty(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum LobbyScreenError {
    /// The prefab path is not an asset path.
    BadPath(String),
    /// The prefab would not spawn.
    Spawn(SceneError),
    /// The prefab spawned nothing: its file is missing or unreadable (the
    /// store has said why).
    Empty(String),
}

impl fmt::Display for LobbyScreenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadPath(path) => write!(f, "{path:?} is not an asset path"),
            Self::Spawn(e) => write!(f, "the lobby screen would not spawn: {e}"),
            Self::Empty(path) => write!(f, "{path} holds no lobby screen"),
        }
    }
}

impl std::error::Error for LobbyScreenError {}

/// What a frame of the screen came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyOutcome {
    /// Still showing.
    Open,
    /// The match started this frame: the game loads its level, spawns its
    /// players, and [closes](super::LobbyScreen::close) the screen — the
    /// session goes on.
    Started,
    /// Backed out of with the cancel action outside a lobby, and taken
    /// away.
    Closed,
}
