//! Starting as an Android app: the log, the pack in the APK, then the game.
//!
//! The system opens an app by loading its library and calling into it, on a
//! thread `android-activity` makes: there is no `main`, no arguments, and no
//! folder the game's files sit in. `cargo xtask dist --android` puts them in
//! the APK as the one [`PACK_FILE`] a web build fetches, stored as it is, so
//! the system maps it and nothing is copied before it is read.

mod full_screen;

use std::ffi::CString;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use fanalor_assets::pack::{self, PACK_FILE, PACK_ROOT};

pub use winit::platform::android::activity::AndroidApp;

/// The app the system opened.
static APP: OnceLock<AndroidApp> = OnceLock::new();

/// How long an app that ended is given to leave the screen.
const LEAVING: Duration = Duration::from_millis(500);

/// The app the system opened: what the window and its loop are made from.
/// `None` for a library whose game did not start through
/// [`android_main!`](crate::android_main).
pub(crate) fn app() -> Option<AndroidApp> {
    APP.get().cloned()
}

/// The app's own folder, in place of the one an environment variable names
/// on a desktop: the data that is kept, and the cache the system may empty.
pub(crate) fn folder_of(key: &str) -> Option<PathBuf> {
    let files = APP.get()?.internal_data_path()?;
    match key {
        "XDG_DATA_HOME" => Some(files),
        // Its sibling: `/data/user/0/<package>/cache`.
        "XDG_CACHE_HOME" => Some(files.parent()?.join("cache")),
        _ => None,
    }
}

/// Gives the game the whole screen.
pub(crate) fn fill_screen() {
    if let Some(app) = APP.get() {
        full_screen::fill_screen(app);
    }
}

/// Brings the on-screen keyboard up, or puts it away. What is typed on it
/// arrives as keys.
pub(crate) fn show_keyboard(shown: bool) {
    match APP.get() {
        Some(app) if shown => app.show_soft_input(false),
        Some(app) => app.hide_soft_input(false),
        None => {}
    }
}

/// Runs `game` as `app`, from [`android_main!`](crate::android_main).
pub fn run_app(app: AndroidApp, game: fn() -> Result<(), String>) {
    // To the terminal, which `android-activity` sends to the system's log.
    crate::logging::init(false);
    if APP.set(app.clone()).is_err() {
        log::error!("the app was opened again in a process it had ended in");
        return;
    }
    // However the game ends, a panic too.
    let _process = EndsWithTheGame;
    match mount_pack(&app) {
        Ok(()) => super::when_assets_ready(game),
        Err(error) => log::error!("{error}"),
    }
}

/// Ends the process once the game has.
///
/// The system keeps the process of an app that ended, and would open the
/// game in it again; a window's loop is made once in a process. The
/// activity ends when [`run_app`] returns, and the process right after it.
struct EndsWithTheGame;

impl Drop for EndsWithTheGame {
    fn drop(&mut self) {
        std::thread::spawn(|| {
            std::thread::sleep(LEAVING);
            std::process::exit(0);
        });
    }
}

/// Serves the APK's pack as the files of the game.
fn mount_pack(app: &AndroidApp) -> Result<(), String> {
    let name = CString::new(PACK_FILE).map_err(|e| format!("{PACK_FILE}: {e}"))?;
    let asset = app
        .asset_manager()
        .open(&name)
        .ok_or_else(|| format!("the APK has no {PACK_FILE}: package it with dist --android"))?;
    // Kept open for as long as the game runs, and so are its bytes.
    let bytes = Box::leak(Box::new(asset))
        .buffer()
        .map_err(|e| format!("{PACK_FILE}: {e}"))?;
    let files = pack::entries(bytes).map_err(|e| format!("{PACK_FILE}: {e}"))?;
    log::info!(
        "{PACK_FILE}: {} files, {} KiB",
        files.len(),
        bytes.len().div_ceil(1024)
    );
    fanalor_assets::fs::mount_static(PACK_ROOT, files);
    Ok(())
}
