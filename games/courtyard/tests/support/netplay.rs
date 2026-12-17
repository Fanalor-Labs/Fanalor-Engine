//! A courtyard match in one process: a dedicated server — the game with
//! its lobby, headless, hosting — and two clients joined to it over an
//! in-memory network whose every send waits 60 ms, give or take 10, and
//! loses one in twenty. The net clock is the frames', so a run replays.
//!
//! Each test file that plays a match includes it with
//! `#[path = "support/netplay.rs"]`; not every one uses every part.
// Shared by several test binaries, each of which uses only part of it.
#![allow(dead_code)]

use std::path::Path;
use std::time::Duration;

use courtyard::{
    lobby_config, net_config, replication_config, Courtyard, Pilot, Session, FIRST_SCENE,
};
use fanalor_assets::AssetPath;
use fanalor_core::net::{
    Conditioned, LinkConditions, LinkControl, LobbyEvent, LobbyPhase, MemoryNetwork, PeerId,
};
use fanalor_core::{App, Headless, Net, WindowConfig};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::Transform3D;

/// A tick at the game's rate.
pub const FRAME: f32 = 1.0 / 60.0;

/// The link every end sends over.
pub fn link() -> LinkConditions {
    LinkConditions {
        latency: Duration::from_millis(60),
        jitter: Duration::from_millis(10),
        loss: 0.05,
        ..LinkConditions::default()
    }
}

/// The game as an end of a match runs it, its first scene open.
fn end(pilot: Pilot) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_replication(replication_config())
        .with_lobby(lobby_config())
        .with_game(Courtyard::new(Session::Solo, pilot));
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    Headless::open(app, &scene).expect("the courtyard loads")
}

/// The server and its two clients.
pub struct Match {
    pub server: Headless,
    pub clients: [Headless; 2],
    /// Every lobby event each client saw, in order.
    pub lobby_events: [Vec<LobbyEvent>; 2],
    /// Each client's sends: its link, to turn worse while it runs.
    pub links: [LinkControl; 2],
}

impl Match {
    /// A dedicated server and two clients played by the keys, joined over
    /// [`link`]; nothing stepped yet.
    pub fn new() -> Self {
        Self::joined(None)
    }

    /// [`new`](Self::new), each client laid out on a `screen` — its UI
    /// controls run, as a player's do.
    pub fn with_screens(screen: Vec2) -> Self {
        Self::joined(Some(screen))
    }

    fn joined(screen: Option<Vec2>) -> Self {
        let network = MemoryNetwork::new();
        let transport = Conditioned::new(network.endpoint(), link(), 1);
        let address = transport.inner().address();
        let mut server = end(Pilot::Bot);
        server.net_mut().host_on(transport, net_config());
        let joined = [2, 3].map(|seed| {
            let mut client = end(Pilot::Keys);
            if let Some(screen) = screen {
                client = client.with_screen(screen);
            }
            let transport = Conditioned::new(network.endpoint(), link(), seed);
            let control = transport.control();
            client.net_mut().join_on(transport, address, net_config());
            (client, control)
        });
        let [(a, a_link), (b, b_link)] = joined;
        Self {
            server,
            clients: [a, b],
            lobby_events: Default::default(),
            links: [a_link, b_link],
        }
    }

    /// `frames` frames on every end, the server first; each client's lobby
    /// events kept.
    pub fn step(&mut self, frames: u32) {
        for _ in 0..frames {
            self.server.step(1, FRAME);
            for (client, seen) in self.clients.iter_mut().zip(&mut self.lobby_events) {
                client.step(1, FRAME);
                seen.extend(client.net().lobby_events().iter().cloned());
            }
        }
    }

    /// Steps until `done`, for at most `seconds`; whether it got there.
    pub fn until(&mut self, seconds: f32, mut done: impl FnMut(&Self) -> bool) -> bool {
        let frames = (seconds / FRAME) as u32;
        for _ in 0..frames {
            if done(self) {
                return true;
            }
            self.step(1);
        }
        done(self)
    }

    /// Both clients in the lobby and ready, the match started by whichever
    /// the lobby made its host, and every player on every end: the lobby's
    /// flow as two players click through it. How many frames it took;
    /// fails past 20 s.
    pub fn start(&mut self) -> u32 {
        for frame in 0..(20.0 / FRAME) as u32 {
            if self.everyone_everywhere() {
                return frame;
            }
            self.step(1);
            self.click_through_lobby();
        }
        panic!("the match never started: {:?}", self.lobby_events);
    }

    /// Whether each client has its own player and the other's.
    pub fn everyone_everywhere(&self) -> bool {
        let peers = self.peers();
        peers.len() == 2
            && self.clients.iter().all(|client| {
                peers
                    .iter()
                    .all(|&peer| Net::owned_by(client.world(), peer).is_some())
            })
    }

    /// The clicks a player makes in the lobby: ready once in, and start
    /// once it may.
    pub fn click_through_lobby(&mut self) {
        for client in &mut self.clients {
            let Some(lobby) = client.net_mut().lobby_mut() else {
                continue;
            };
            if lobby.is_in() && !lobby.is_ready() && lobby.lobby().phase() == LobbyPhase::Waiting {
                lobby.set_ready(true).expect("in, waiting");
            }
            let startable = lobby
                .local_player()
                .is_some_and(|me| lobby.lobby().can_start(me).is_ok());
            if startable {
                lobby.start().expect("startable");
            }
        }
    }

    /// Each client's peer on the server, once joined.
    pub fn peers(&self) -> Vec<PeerId> {
        self.clients
            .iter()
            .filter_map(|client| client.net().local_id())
            .collect()
    }

    /// Client `i`'s peer.
    pub fn peer(&self, i: usize) -> PeerId {
        self.clients[i].net().local_id().expect("joined")
    }

    /// `peer`'s player on the server.
    pub fn on_server(&self, peer: PeerId) -> Entity {
        Net::owned_by(self.server.world(), peer).expect("the server has the player")
    }

    /// Moves `peer`'s player on the server: the game's word, which its
    /// client is corrected to and the other is sent.
    pub fn put(&mut self, peer: PeerId, at: Vec3) {
        let player = self.on_server(peer);
        self.server
            .world_mut()
            .insert(player, Transform3D::from_translation(at));
    }
}

/// Where `entity` stands in `end`'s world.
pub fn at(end: &Headless, entity: Entity) -> Vec3 {
    end.world()
        .get::<Transform3D>(entity)
        .expect("placed")
        .translation
}
