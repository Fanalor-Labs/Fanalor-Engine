//! The game as a build runs it: its first scene, who plays it, a window.
//! `main.rs` starts it on a desktop and on a page, and the system on
//! Android, where the library is the whole app.

use fanalor_assets::AssetPath;
use fanalor_core::{App, WindowConfig};

use crate::{replication_config, Courtyard, Pilot, Session, FIRST_SCENE};

fanalor_core::android_main!(start);

/// Opens the window and plays until it closes.
pub fn start() -> Result<(), String> {
    let (session, pilot) = chosen()?;
    let scene = AssetPath::new(FIRST_SCENE).map_err(|e| e.to_string())?;
    let mut app = App::new(WindowConfig::new("Courtyard"))
        .with_game_name("Courtyard")
        .with_replication(replication_config())
        .with_game(Courtyard::new(session, pilot));
    app.load_scene(&scene);
    app.with_simulation().run();
    Ok(())
}

/// The session and pilot the command line — or the page's address — asks
/// for. Alone by default: the courtyard is a walk first.
fn chosen() -> Result<(Session, Pilot), String> {
    let mut session = Session::Solo;
    let mut pilot = Pilot::Keys;
    #[cfg(target_arch = "wasm32")]
    {
        if page_query("lobby").is_some() {
            session = Session::Menu;
        }
        if let Some(server) = page_query("join") {
            session = Session::Join(server);
        }
        if page_query("bot").is_some() {
            pilot = Pilot::Bot;
        }
    }
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lobby" => session = Session::Menu,
            "--host" => session = Session::host(),
            "--join" => {
                session = Session::Join(args.next().ok_or("--join needs a server address")?);
            }
            "--solo" => session = Session::Solo,
            "--bot" => pilot = Pilot::Bot,
            other => {
                return Err(format!(
                    "unknown option {other:?}: --lobby, --host, --join ADDR, --solo, --bot"
                ))
            }
        }
    }
    Ok((session, pilot))
}

/// `?key=value` from the page's address (`?join=ws://…`, `?bot`): the
/// value, empty for a bare key.
#[cfg(target_arch = "wasm32")]
fn page_query(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| match pair.split_once('=') {
            Some((k, value)) if k == key => Some(value),
            None if pair == key => Some(""),
            _ => None,
        })
        .map(|value| {
            js_sys::decode_uri_component(value)
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_else(|| value.to_owned())
        })
}
