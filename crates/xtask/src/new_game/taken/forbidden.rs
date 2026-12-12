//! The names no game can take in any workspace: cargo's and Windows's.

/// Names cargo forbids a binary target, as its build directory's own
/// folders: cargo 1.100 refuses the manifest ("the binary target name
/// `deps` is forbidden, it conflicts with cargo's build directory names"),
/// and a member it refuses fails every command in the workspace. Checked
/// against it one by one: `debug`, `release`, `doc` and `target` are
/// allowed.
pub(super) const CARGO_BUILD_DIRECTORIES: [&str; 4] = ["build", "deps", "examples", "incremental"];

/// Windows's device names, lowercase: no file or folder can be called one,
/// with any extension and in any case (`games/con`, `con.exe`). `COM0` and
/// `LPT0` are on Microsoft's list too.
pub(super) fn windows_devices() -> impl Iterator<Item = String> {
    let ports = ["com", "lpt"]
        .into_iter()
        .flat_map(|port| (0..=9).map(move |n| format!("{port}{n}")));
    ["con", "prn", "aux", "nul"]
        .into_iter()
        .map(str::to_owned)
        .chain(ports)
}
