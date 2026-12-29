//! Running the SDK's tools, and the files they are handed.

use std::path::Path;
use std::process::Command;

/// Runs `command` to its end and gives its standard output back; `what`
/// names it in errors. Its output is shown only when it fails: the Java
/// tools are chatty. The command line itself never is, as `apksigner`'s
/// may name a key.
pub fn run(command: &mut Command, what: &str) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|e| format!("could not run {what}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        return Ok(stdout.into_owned());
    }
    Err(format!(
        "{what} failed ({})\n{}{}",
        output.status,
        stdout,
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// Copies `from` to `to`, making the folders above `to`.
pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    std::fs::copy(from, to)
        .map(drop)
        .map_err(|e| format!("could not copy {} to {}: {e}", from.display(), to.display()))
}
