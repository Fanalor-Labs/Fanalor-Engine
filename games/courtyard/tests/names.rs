//! The courtyard's log names each player as its session sees it
//! (`Net::who`): alone "the player"; on a listen server its own player
//! "the host", joining and leaving, and a client by its number, as the
//! client names itself. Neither the game alone nor the host calls a player
//! "the server". A client would call the host's player that — its session
//! does not know its server plays (decision 169, Not yet) — and this one
//! logs nothing of it. Alone in its binary: the log is the process's.

use std::path::Path;

use courtyard::{net_config, replication_config, Courtyard, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::logging::LogCapture;
use fanalor_core::net::MemoryNetwork;
use fanalor_core::{App, Headless, WindowConfig};

const FRAME: f32 = 1.0 / 60.0;

/// The game, its first scene open; no lobby, so a player is made for each
/// peer as it connects.
fn open() -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_replication(replication_config())
        .with_game(Courtyard::new(Session::Solo, Pilot::Bot));
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    Headless::open(app, &scene).expect("the courtyard loads")
}

/// The courtyard's lines since the last call.
fn said(capture: &mut LogCapture) -> Vec<String> {
    capture
        .drain()
        .into_iter()
        .filter(|line| line.message.starts_with("courtyard: "))
        .map(|line| line.message)
        .collect()
}

#[test]
fn the_log_names_each_player_as_its_session_sees_it() {
    fanalor_core::logging::init(false);
    let mut capture = fanalor_core::logging::capture();

    let mut alone = open();
    alone.step(2, FRAME);
    let lines = said(&mut capture);
    assert!(
        lines.contains(&"courtyard: the player plays".to_owned()),
        "{lines:?}"
    );
    drop(alone);

    // A listen server and a client over an in-memory network.
    let network = MemoryNetwork::new();
    let hosting = network.endpoint();
    let address = hosting.address();
    let mut host = open();
    host.net_mut().host_on(hosting, net_config());
    host.net_mut()
        .endpoint_mut()
        .expect("hosting")
        .set_host_plays(true);
    let mut client = open();
    client
        .net_mut()
        .join_on(network.endpoint(), address, net_config());
    let mut lines = Vec::new();
    let predicted = "courtyard: playing as peer 1, predicted";
    for _ in 0..300 {
        host.step(1, FRAME);
        client.step(1, FRAME);
        lines.extend(said(&mut capture));
        if lines.iter().any(|line| line == predicted) {
            break;
        }
    }
    host.net_mut().stop();
    host.step(2, FRAME);
    lines.extend(said(&mut capture));
    for line in [
        "courtyard: the host plays",
        "courtyard: peer 1 plays",
        predicted,
        "courtyard: the host left",
    ] {
        assert!(lines.iter().any(|said| said == line), "{line}: {lines:?}");
    }
    assert!(
        !lines.iter().any(|line| line.contains("the server")),
        "alone and on the host, no player is the server: {lines:?}"
    );
}
