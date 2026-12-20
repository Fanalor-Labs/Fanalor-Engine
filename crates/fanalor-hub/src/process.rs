//! The programs the Hub runs — cargo, git, an editor — made, stopped and
//! waited for the one way.
//!
//! Every program starts in a process group of its own on Unix, so stopping
//! cargo stops the rustc and build scripts it started too; on Windows the
//! whole tree is ended with `taskkill /T`.

use std::ffi::OsStr;
use std::io::Read;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long a program asked to stop has before it is killed.
pub const STOP_GRACE: Duration = Duration::from_secs(2);

/// `program`, ready for arguments, in a group of its own ([`own_group`]).
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    own_group(&mut command);
    command
}

/// Starts `command` as the leader of its own process group on Unix, so
/// [`stop`] reaches everything it starts, and on Windows with no console
/// window: the Hub is a windowed program, and every console program it
/// starts would otherwise flash one.
pub fn own_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Win32 process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(any(unix, windows)))]
    let _ = command;
}

/// Stops `child` and everything it started, and reaps it: asked to end
/// (`SIGTERM` to its group on Unix), killed after `grace`, and whatever of
/// its group is left killed with it. Never fails: a program that has ended
/// already is no error.
pub fn stop(child: &mut Child, grace: Duration) {
    let pid = child.id();
    signal_group(pid, "TERM");
    let start = Instant::now();
    while start.elapsed() < grace {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Its children may outlive it: the group goes whether or not the
    // leader has ended.
    signal_group(pid, "KILL");
    let _ = child.kill();
    let _ = child.wait();
}

/// Sends `signal` to the process group `pid` leads.
#[cfg(unix)]
fn signal_group(pid: u32, signal: &str) {
    // The `kill` program rather than the system call: no `unsafe` and no
    // binding crate for one call. A group that is gone is no error.
    let sent = Command::new("kill")
        .args(["-s", signal, "--", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(e) = sent {
        log::warn!("cannot signal process group {pid}: {e}");
    }
}

/// Ends the process tree `pid` heads with `taskkill /T /F`: a program with
/// no window has no gentle way to be asked, so `TERM` waits and `KILL`
/// ends it.
#[cfg(windows)]
fn signal_group(pid: u32, signal: &str) {
    if signal != "KILL" {
        return;
    }
    let ended = command("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(e) = ended {
        log::warn!("cannot end process tree {pid}: {e}");
    }
}

#[cfg(not(any(unix, windows)))]
fn signal_group(_pid: u32, _signal: &str) {}

/// Runs `command` to its end, or [`stop`]s it after `limit`: its output,
/// or why there is none.
pub fn output_within(mut command: Command, limit: Duration) -> Result<Output, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    // Read while it runs: a full pipe would stall it until the limit.
    let stdout = read_all(child.stdout.take());
    let stderr = read_all(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() >= limit => {
                stop(&mut child, STOP_GRACE);
                return Err(format!(
                    "{program} gave no answer within {} s",
                    limit.as_secs_f32()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("cannot wait for {program}: {e}")),
        }
    };
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Everything `pipe` gives until it closes, read on a thread of its own.
fn read_all(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// What a finished program wrote, as one text: its stderr, then its
/// stdout, trimmed.
pub fn output_text(output: &Output) -> String {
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Whether process `pid` still exists.
    fn alive(pid: &str) -> bool {
        Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    #[test]
    fn stopping_a_program_ends_the_1_child_it_started_within_5_s() {
        // A shell that starts a sleep, says its pid, and waits on it.
        let mut shell = command("sh");
        shell
            .args(["-c", "sleep 60 & echo $!; wait"])
            .stdout(Stdio::piped());
        let mut child = shell.spawn().expect("sh runs");
        let mut out = child.stdout.take().expect("piped");
        let mut first = [0u8; 32];
        let read = out.read(&mut first).expect("its pid");
        let grandchild = String::from_utf8_lossy(&first[..read]).trim().to_owned();
        assert!(alive(&grandchild), "the sleep runs");

        let start = Instant::now();
        stop(&mut child, STOP_GRACE);
        while alive(&grandchild) {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "the sleep outlived its shell"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_program_past_its_limit_is_stopped_within_1_s_of_its_grace() {
        let mut sleep = command("sleep");
        sleep.arg("60");
        let start = Instant::now();
        let answer = output_within(sleep, Duration::from_millis(300));
        assert!(answer.is_err_and(|e| e.contains("no answer")));
        let most = Duration::from_millis(300) + STOP_GRACE + Duration::from_secs(1);
        assert!(start.elapsed() < most);
    }
}
