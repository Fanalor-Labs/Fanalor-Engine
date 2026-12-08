//! The courtyard's dedicated server: the match headless at a fixed tick —
//! the physics, the pickups, the tags — hosted over UDP and WebSockets:
//! `fanalor-server`'s command line with the courtyard's rules in it.
//!
//!   cargo run -p courtyard --bin courtyard-server -- --asset-root games/courtyard/assets

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    use courtyard::{
        lobby_config, replication_config, Courtyard, Pilot, Session, FIRST_SCENE, GAME_ID, PROTOCOL,
    };
    use fanalor_core::{App, WindowConfig};

    fanalor_server::cli::main("courtyard-server", |args| {
        args.scene.get_or_insert_with(|| FIRST_SCENE.to_owned());
        args.options.host.config.protocol = PROTOCOL;
        // A lobby before the match (`--min-players`, `--max-players`
        // change its rules).
        args.options.lobby.get_or_insert_with(lobby_config);
        // Found on the LAN as a courtyard: its defaults, which `--name`,
        // `--game` and `--discovery off` override.
        if let Some(advertise) = args.options.host.discovery.as_mut() {
            advertise.game = GAME_ID.to_owned();
            advertise.name = "Courtyard server".to_owned();
        }
        App::new(WindowConfig {
            title: "Courtyard server".into(),
            ..WindowConfig::default()
        })
        .with_replication(replication_config())
        // The server hosts before the game's first turn, so the game's own
        // session is never started; a server has no player of its own.
        .with_game(Courtyard::new(Session::Solo, Pilot::Bot))
    })
}

/// A browser cannot host: the web build has no server.
#[cfg(target_arch = "wasm32")]
fn main() {}
