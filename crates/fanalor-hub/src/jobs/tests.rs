//! A job's thread, its events and its cancellation.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

/// Polls `job` until it ends or `limit` passes; every event it gave.
fn wait(job: &mut Job, limit: Duration) -> Vec<JobEvent> {
    let start = Instant::now();
    let mut events = Vec::new();
    while !job.is_finished() && start.elapsed() < limit {
        events.extend(job.poll());
        std::thread::sleep(Duration::from_millis(10));
    }
    events
}

fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

#[test]
fn a_job_streams_its_program_and_ends_with_its_answer_within_30_s() {
    let mut job = Job::spawn("version", Path::new("."), |reporter| {
        reporter.step("asking cargo");
        let mut said = String::new();
        let mut version = Command::new(cargo());
        version.arg("--version");
        reporter.run(version, |line| said.push_str(line))?;
        reporter.line(said);
        Ok(Finished::Editor(PathBuf::from("/x")))
    });
    let events = wait(&mut job, Duration::from_secs(30));
    assert_eq!(
        events.first(),
        Some(&JobEvent::Step("asking cargo".to_owned()))
    );
    assert!(
        job.state()
            .output
            .iter()
            .any(|line| line.starts_with("cargo ")),
        "{:?}",
        job.state().output
    );
    assert_eq!(
        job.state().outcome,
        Some(Ok(Finished::Editor(PathBuf::from("/x"))))
    );
}

#[test]
fn a_failing_program_fails_its_job_and_a_panic_is_an_error_not_a_crash() {
    let mut job = Job::spawn("fails", Path::new("."), |reporter| {
        let mut bad = Command::new(cargo());
        bad.arg("no-such-subcommand-of-cargo");
        reporter.run(bad, |_| {})?;
        Ok(Finished::Editor(PathBuf::new()))
    });
    wait(&mut job, Duration::from_secs(30));
    let outcome = job.state().outcome.clone().expect("ended");
    assert!(outcome.is_err(), "{outcome:?}");
    assert!(!job.state().output.is_empty(), "cargo's complaint is shown");

    let mut job = Job::spawn("panics", Path::new("."), |_| panic!("on purpose"));
    wait(&mut job, Duration::from_secs(5));
    assert!(matches!(job.state().outcome, Some(Err(_))));
}

/// A program that runs for 30 s unless stopped.
fn long_program() -> Command {
    if cfg!(windows) {
        let mut ping = Command::new("ping");
        ping.args(["-n", "31", "127.0.0.1"]);
        ping
    } else {
        let mut sleep = Command::new("sleep");
        sleep.arg("30");
        sleep
    }
}

#[test]
fn a_cancelled_job_stops_its_30_s_program_within_5_s() {
    let mut job = Job::spawn("long", Path::new("."), |reporter| {
        reporter.run(long_program(), |_| {})?;
        Ok(Finished::Editor(PathBuf::new()))
    });
    // Until the program is held, a cancel only stops the next one.
    let start = Instant::now();
    while job
        .child
        .lock()
        .map(|child| child.is_none())
        .unwrap_or(true)
    {
        assert!(start.elapsed() < Duration::from_secs(10), "never started");
        std::thread::sleep(Duration::from_millis(10));
    }
    let cancelled = Instant::now();
    job.cancel();
    wait(&mut job, Duration::from_secs(10));
    assert!(cancelled.elapsed() < Duration::from_secs(5));
    assert_eq!(
        job.state().outcome,
        Some(Err(reporter::CANCELLED.to_owned()))
    );
}

#[test]
fn output_past_2000_lines_keeps_the_last_2000() {
    let mut job = Job::spawn("chatty", Path::new("."), |reporter| {
        for n in 0..2_500 {
            reporter.line(format!("line {n}"));
        }
        Ok(Finished::Editor(PathBuf::new()))
    });
    wait(&mut job, Duration::from_secs(10));
    let output = &job.state().output;
    assert_eq!(output.len(), KEPT_LINES);
    assert_eq!(output.first().map(String::as_str), Some("line 500"));
    assert_eq!(output.last().map(String::as_str), Some("line 2499"));
}

#[test]
fn an_upgrade_of_a_dirty_tree_is_refused_and_changes_0_bytes() {
    use crate::fixtures::write_project;
    let dir = fanalor_testkit::Scratch::new("hub-upgrade-dirty");
    write_project(
        dir.path(),
        "my-game",
        r#"{ git = "https://e", tag = "v0.6.0" }"#,
    );
    let git = |args: &[&str]| {
        let out = Command::new(crate::git::GIT)
            .args(["-c", "user.name=Hub Test", "-c", "user.email=hub@test"])
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "first"]);
    let edited = dir.join("game").join("build.ron");
    std::fs::write(
        &edited,
        "(version: 1, name: \"Edited\", game: (package: \"my-game\"))",
    )
    .expect("edit");
    let manifest = std::fs::read(dir.join("Cargo.toml")).expect("read");

    let upgrade = crate::upgrade::Upgrade {
        project: dir.to_path_buf(),
        tag: "v0.6.1".to_owned(),
    };
    let toolchain = crate::toolchain::Toolchain {
        cargo: cargo(),
        rustup: None,
    };
    let paths = crate::paths::HubPaths::at(dir.join("hub"));
    let mut job = Job::spawn("upgrade", dir.path(), move |reporter| {
        upgrade
            .run(reporter, &toolchain, Path::new(crate::git::GIT), &paths)
            .map(Finished::Editor)
    });
    wait(&mut job, Duration::from_secs(30));
    let error = job
        .state()
        .outcome
        .clone()
        .expect("ended")
        .expect_err("refused");
    assert!(error.contains("uncommitted"), "{error}");
    assert!(error.contains("game/build.ron"), "{error}");
    assert_eq!(
        std::fs::read(dir.join("Cargo.toml")).expect("read"),
        manifest
    );
}

#[test]
fn what_migrate_asks_for_by_hand_is_found_among_the_output_of_the_build_after_it() {
    let mut job = Job::spawn("upgrades", Path::new("."), |reporter| {
        reporter.line("by hand: game/assets/ground.material.ron: 6 textures");
        reporter.line("1 of 3 scene, prefab and clip files rewritten");
        for i in 0..600 {
            reporter.line(format!("   Compiling crate-{i} v1.0.0"));
        }
        Ok(Finished::Editor(PathBuf::from("/x")))
    });
    wait(&mut job, Duration::from_secs(30));
    let by_hand: Vec<&str> = job.state().by_hand().collect();
    assert_eq!(by_hand, ["game/assets/ground.material.ron: 6 textures"]);
}
