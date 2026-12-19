//! The programs the Hub runs — cargo, git, an editor — made the one way.

use std::ffi::OsStr;
use std::process::Command;

/// `program`, ready for arguments: on Windows with no console window of
/// its own, since the Hub is a windowed program and every console program
/// it starts would otherwise flash one.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    // Only Windows sets a flag on it.
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Win32 process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// What a finished program wrote, as one text: its stderr, then its
/// stdout, trimmed.
pub fn output_text(output: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !stdout.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(stdout.trim());
    }
    text
}
