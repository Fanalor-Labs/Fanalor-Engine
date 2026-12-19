//! Fanalor Hub's window: `cargo run -p fanalor-hub`. The logic is the
//! library's; this opens the window over it.

// A downloaded Hub is double-clicked: no console window behind it. Only
// with `windowed`, which the release workflow turns on, so `cargo run`
// keeps printing to its terminal.
#![cfg_attr(all(windows, feature = "windowed"), windows_subsystem = "windows")]

use fanalor_core::{App, WindowConfig};
use fanalor_hub::hub::Hub;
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
    log::info!("Fanalor Hub's files are in {}", paths.root().display());
    let mut window = HubWindow::new(Hub::new(paths));
    App::new(WindowConfig::new("Fanalor Hub").with_size(1100, 680))
        .with_ui(move |ui, _frame| window.frame(ui))
        .run();
}
