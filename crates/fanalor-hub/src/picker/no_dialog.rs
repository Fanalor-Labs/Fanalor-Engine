//! Whether `rfd` certainly cannot show a folder dialog here, so the Hub
//! says so before trying instead of after a wait. Only Linux has such a
//! case: rfd reaches the desktop's file chooser portal over the D-Bus
//! session bus, and runs `zenity` when it cannot; with neither, no dialog
//! can open. A bus with no portal on it cannot be told without asking it,
//! so that case is still tried ([`super::classify`]).

use std::ffi::OsStr;
use std::path::Path;

/// What the user is told when no dialog can open.
pub const REASON: &str = "No folder dialog on this system: it needs the desktop's file chooser portal (GNOME, KDE or GTK), reached over the D-Bus session bus, or zenity. Type the folder instead.";

/// Whether no dialog can open on this machine: on Linux, no session bus
/// and no `zenity` on `PATH`; never elsewhere.
pub fn here() -> bool {
    cfg!(target_os = "linux")
        && none_of(
            std::env::var_os("DBUS_SESSION_BUS_ADDRESS").as_deref(),
            std::env::var_os("XDG_RUNTIME_DIR")
                .as_deref()
                .map(Path::new),
            std::env::var_os("PATH").as_deref(),
        )
}

/// Whether neither a session bus nor `zenity` is there: no bus address
/// (`DBUS_SESSION_BUS_ADDRESS` empty or unset) and no `bus` socket in
/// `runtime_dir` (`XDG_RUNTIME_DIR`, where libdbus looks without one), and
/// no `zenity` in any folder of `path`.
pub fn none_of(
    bus_address: Option<&OsStr>,
    runtime_dir: Option<&Path>,
    path: Option<&OsStr>,
) -> bool {
    let bus = bus_address.is_some_and(|address| !address.is_empty())
        || runtime_dir.is_some_and(|dir| dir.join("bus").exists());
    let zenity = path
        .is_some_and(|path| std::env::split_paths(path).any(|dir| dir.join("zenity").is_file()));
    !bus && !zenity
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::Scratch;

    use super::*;

    #[test]
    fn no_bus_and_no_zenity_is_no_dialog_and_either_1_of_3_is_one() {
        let dir = Scratch::new("hub-no-dialog");
        let (empty, runtime, bin) = (dir.join("empty"), dir.join("run"), dir.join("bin"));
        for folder in [&empty, &runtime, &bin] {
            std::fs::create_dir_all(folder).expect("folder");
        }
        std::fs::write(runtime.join("bus"), "").expect("a socket's stand-in");
        std::fs::write(bin.join("zenity"), "").expect("a program's stand-in");
        let path = |folder: &Path| std::env::join_paths([folder]).expect("a PATH");
        let (no_path, zenity_path) = (path(&empty), path(&bin));

        assert!(none_of(None, Some(&empty), Some(&no_path)));
        assert!(none_of(Some(OsStr::new("")), None, None));
        assert!(!none_of(
            Some(OsStr::new("unix:path=/run/user/1000/bus")),
            None,
            Some(&no_path)
        ));
        assert!(!none_of(None, Some(&runtime), Some(&no_path)));
        assert!(!none_of(None, Some(&empty), Some(&zenity_path)));
    }
}
