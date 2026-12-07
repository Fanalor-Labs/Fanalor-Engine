//! How a run of the courtyard plays: alone, hosting, joined, or from the
//! lobby screen — and the session settings every end of a match shares.

use fanalor_core::net::{
    Advertise, HostOptions, LateJoin, LobbyConfig, NetConfig, DEFAULT_UDP_PORT,
    DEFAULT_WEBSOCKET_PORT,
};
use fanalor_core::replication::{Interest, ReplicationConfig};
use fanalor_core::Tick;

/// The courtyard's protocol number: a client of another game, or another
/// version of this one, is refused at the door.
pub const PROTOCOL: u64 = 0xC0_0161_0001;

/// The courtyard's id on the LAN: what its servers advertise and its
/// searches ask for.
pub const GAME_ID: &str = "courtyard";

/// How far each client is sent the courtyard around its own player, in
/// metres, over the ground plane and then in space (stage 134's 3D
/// interest): 14 m reaches across half the yard, so two players at
/// opposite corners — or one in the garden and one by the south wall —
/// are not sent each other, and a player walking back is sent again
/// (spawned whole) as it comes within 14 m. The tower's top floor is
/// 16.2 m up: further than the 15.4 m a player
/// leaves at (the radius and its 10 % hysteresis) from anywhere on the
/// ground, so a player up there is out of range of the yard by height
/// alone, though it stands over it.
pub const INTEREST_RADIUS: f32 = 14.0;

/// The lobby every end of a courtyard match runs: two to four players,
/// drop-in — a player joining a match under way walks in at once. Only
/// the server's rules are read.
pub fn lobby_config() -> LobbyConfig {
    LobbyConfig {
        max_players: 4,
        min_players: 2,
        late_join: LateJoin::Play,
        ..LobbyConfig::default()
    }
}

/// How the courtyard is found on the LAN when it hosts: as `name`.
pub fn advertise(name: &str) -> Advertise {
    Advertise {
        name: name.to_owned(),
        game: GAME_ID.to_owned(),
        ..Advertise::default()
    }
}

/// The session config every end of a courtyard match uses.
pub fn net_config() -> NetConfig {
    NetConfig {
        protocol: PROTOCOL,
        ..NetConfig::default()
    }
}

/// The replication every end of a courtyard match runs: the engine's,
/// with interest management at [`INTEREST_RADIUS`] and lag compensation's
/// defaults (500 ms at most rewound). Only the server's is read; the
/// clients carry the same for symmetry.
pub fn replication_config() -> ReplicationConfig {
    ReplicationConfig {
        interest: Some(Interest::new(INTEREST_RADIUS)),
        ..ReplicationConfig::default()
    }
}

/// How this run plays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Session {
    /// No network: one player, this one. What `cargo run -p courtyard`,
    /// the editor's plain Play and the web page with no query play.
    #[default]
    Solo,
    /// The lobby screen: host, find a match on the LAN, or join one by
    /// address.
    Menu,
    /// A listen server: this run hosts on these ports (UDP for native
    /// players, WebSocket for browsers) and plays too.
    Host {
        /// UDP port, `0` for any free one.
        udp: u16,
        /// WebSocket port, `0` for any free one.
        websocket: u16,
    },
    /// A client of the server at this address: `udp://host:port`, or
    /// `ws://host:port` (the only kind a browser can reach).
    Join(String),
}

impl Session {
    /// Hosting on the default ports.
    pub fn host() -> Self {
        Self::Host {
            udp: DEFAULT_UDP_PORT,
            websocket: DEFAULT_WEBSOCKET_PORT,
        }
    }

    /// Starts the session from the game's first turn. A session already
    /// running — the editor's network play, a dedicated server's, a test's
    /// conditioned link — is left as it is: whoever started it chose, and
    /// the lobby with it.
    pub(crate) fn begin(&self, tick: &mut Tick<'_>) {
        if !tick.net.replicates() {
            tick.net.enable_replication(replication_config());
        }
        if tick.net.is_active() {
            return;
        }
        if *self != Self::Solo && !tick.net.has_lobby() {
            tick.net.enable_lobby(lobby_config());
        }
        let started = match self {
            Self::Solo | Self::Menu => Ok(()),
            Self::Host { udp, websocket } => tick.net.host(&host_options(*udp, *websocket)),
            Self::Join(server) => tick.net.join(server, net_config()),
        };
        match started {
            Ok(()) if matches!(self, Self::Solo | Self::Menu) => {}
            Ok(()) => log::info!("courtyard: {self:?}"),
            Err(error) => log::error!("courtyard: could not start {self:?}: {error}"),
        }
    }
}

/// How the courtyard hosts on these ports: a listen server, found on the
/// LAN.
pub fn host_options(udp: u16, websocket: u16) -> HostOptions {
    HostOptions {
        udp_port: Some(udp),
        websocket_port: Some(websocket),
        listen: true,
        config: net_config(),
        discovery: Some(advertise("Courtyard")),
        ..HostOptions::default()
    }
}
