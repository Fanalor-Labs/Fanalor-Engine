//! The game rebuilt while the editor's network play runs, in the order the
//! editor swaps it in: the session ended first, the old game playing out
//! its peers' leaves while it still knows whose player is whose
//! (`NetOwner` is not part of a scene, so the swap's round trip drops
//! it), then the swap, then a session started again. Each peer has one
//! player after, and no player is left over from the session before.

use std::path::Path;

use arena::{Player, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::net::{MemoryNetwork, NetConfig, PeerId};
use fanalor_core::replication::{NetOwner, ReplicationConfig};
use fanalor_core::{App, Headless};

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, as `tests/plugin.rs` opens it.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_arena")), "arena").unwrap_or_else(|e| panic!("{e}"))
}

fn scene() -> AssetPath {
    AssetPath::new(FIRST_SCENE).expect("a path")
}

/// Hosts on `network` as the editor's network play does: a listen
/// server whose own player plays.
fn host_on(host: &mut Headless, network: &MemoryNetwork) -> fanalor_core::net::Address {
    let transport = network.endpoint();
    let address = transport.address();
    host.net_mut().host_on(transport, NetConfig::default());
    host.net_mut()
        .endpoint_mut()
        .expect("hosting")
        .set_host_plays(true);
    address
}

/// A client of the game from `library` joining `address`, the scene
/// loaded as the editor's network play loads it.
fn client(
    library: &GameLibrary,
    network: &MemoryNetwork,
    address: fanalor_core::net::Address,
) -> Headless {
    let app = App::default()
        .with_replication(ReplicationConfig::default())
        .with_game(library.new_game());
    let mut client = Headless::open(app, &scene()).expect("the client's scene loads");
    client
        .net_mut()
        .join_on(network.endpoint(), address, NetConfig::default());
    client
}

fn play(host: &mut Headless, client: &mut Headless, frames: u32) {
    for _ in 0..frames {
        host.step(1, FRAME);
        client.step(1, FRAME);
    }
}

/// Every player on the host, by who owns it (`None`: nobody, left over).
fn owners(host: &Headless) -> Vec<Option<PeerId>> {
    let mut owners: Vec<Option<PeerId>> = host
        .world()
        .query::<Player>()
        .map(|(entity, _)| host.world().get::<NetOwner>(entity).map(|o| o.0))
        .collect();
    owners.sort_by_key(|o| o.map(|p| p.0));
    owners
}

/// The game from `library` hosting, one client joined and both played.
fn session(library: &GameLibrary) -> (Headless, Headless) {
    let app = App::default()
        .with_replication(ReplicationConfig::default())
        .with_game(library.new_game());
    let mut host = Headless::open(app, &scene()).expect("the scene loads");
    let network = MemoryNetwork::new();
    let address = host_on(&mut host, &network);
    let mut joined = client(library, &network, address);
    play(&mut host, &mut joined, 60);
    assert_eq!(owners(&host), vec![Some(PeerId::SERVER), Some(PeerId(1))]);
    (host, joined)
}

/// Ends `host`'s session and steps it until the session is gone.
fn end(host: &mut Headless) {
    host.net_mut().stop();
    for _ in 0..10 {
        if !host.net().is_active() {
            break;
        }
        host.step(1, FRAME);
    }
    assert!(!host.net().is_active(), "the session is gone");
}

/// Swaps the rebuilt game in, hosts again and lets a client join: the
/// players on the host after.
fn swap_and_host_again(host: &mut Headless) -> Vec<Option<PeerId>> {
    let second = built_library();
    host.swap_game(&second)
        .expect("the world reads through the rebuilt game");
    let network = MemoryNetwork::new();
    let address = host_on(host, &network);
    let mut joined = client(&second, &network, address);
    play(host, &mut joined, 60);
    owners(host)
}

#[test]
fn a_game_rebuilt_mid_network_play_leaves_one_player_per_peer() {
    let first = built_library();
    let (mut host, joined) = session(&first);

    // The session ends first; the old game hears every leave.
    drop(joined);
    end(&mut host);
    assert_eq!(owners(&host), vec![], "every player left with its peer");

    // Then the swap, and the session again, as at Play.
    assert_eq!(
        swap_and_host_again(&mut host),
        vec![Some(PeerId::SERVER), Some(PeerId(1))],
        "one player each, none left over"
    );
}

/// Paused, a game runs no frame and hears no leave: the editor ends the
/// session only once Play resumes.
#[test]
fn a_game_rebuilt_while_paused_ends_its_session_once_it_runs() {
    let first = built_library();
    let (mut host, joined) = session(&first);

    // Paused: the rebuilt game waits, and nothing is ended.
    host.set_simulating(false);
    host.step(10, FRAME);
    // Resumed: ended now, heard by the running game.
    host.set_simulating(true);
    drop(joined);
    end(&mut host);
    assert_eq!(owners(&host), vec![], "every player left with its peer");

    assert_eq!(
        swap_and_host_again(&mut host),
        vec![Some(PeerId::SERVER), Some(PeerId(1))],
        "one player each, none left over"
    );
}
