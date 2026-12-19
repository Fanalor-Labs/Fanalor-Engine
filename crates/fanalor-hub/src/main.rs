//! Fanalor Hub's window: `cargo run -p fanalor-hub`. The logic is the
//! library's; this opens the window over it.

// A downloaded Hub is double-clicked: no console window behind it. Only
// with `windowed`, which the release workflow turns on, so `cargo run`
// keeps printing to its terminal.
#![cfg_attr(all(windows, feature = "windowed"), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use fanalor_core::{App, WindowConfig};
use fanalor_hub::hub::{keep_polling, Hub};
use fanalor_hub::paths::HubPaths;
use fanalor_hub::ui::HubWindow;

fn main() {
    fanalor_core::logging::init(cfg!(feature = "windowed"));
    let Some(paths) = HubPaths::from_env() else {
        log::error!(
            "no folder for the Hub's files: set HOME (or APPDATA on Windows), or {}",
            fanalor_hub::paths::HUB_DIR_ENV
        );
        std::process::exit(2);
    };
    log::info!(
        "Fanalor Hub's files are in {}, its builds in {}",
        paths.root().display(),
        paths.cache().display()
    );
    let window = Arc::new(Mutex::new(HubWindow::new(Hub::new(paths))));
    // Jobs go on while no frame is drawn — a minimised window draws none:
    // a build ends, the next task starts and an editor opens all the same.
    let _poller = keep_polling(&window, Duration::from_millis(100), |window| {
        window.hub.poll()
    })
    .map_err(|e| log::error!("no thread to follow the jobs with, only frames: {e}"));
    let shown = Arc::clone(&window);
    App::new(WindowConfig::new("Fanalor Hub").with_size(1100, 680))
        .with_ui(move |ui, _frame| {
            shown
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .frame(ui)
        })
        .run();
    // Here, not in a drop the poller thread might run as the process ends.
    window
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .hub
        .stop_jobs();
}
