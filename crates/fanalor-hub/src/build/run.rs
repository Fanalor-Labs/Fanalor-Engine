//! A build job's steps: read what it will compile, take the build folder,
//! hand back what another project left in it, build with progress, and
//! record what it built.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::messages::{parse_line, CargoMessage};
use super::metadata::{self, host_triple, Metadata};
use super::owners::{self, Owners, Units};
use super::progress::Progress;
use super::BuildPlan;
use crate::jobs::{JobEvent, Reporter};
use crate::lock::{self, Lock};
use crate::process::{command, output_text};

/// The lock file in a build folder: one Hub build in it at a time, across
/// every Hub on the machine.
pub const LOCK_FILE: &str = "hub.lock";

/// Builds `plan` with `cargo`, reporting through `reporter`; the editor's
/// binary this build made. A failed build answers its error and nothing
/// else, so a stale binary from an earlier build is never handed on.
pub fn run(reporter: &Reporter, cargo: &Path, plan: &BuildPlan) -> Result<PathBuf, String> {
    build_in(reporter, cargo, plan, None)
}

/// [`run`], with `before` run once the build folder is taken and handed
/// back, before the build: an upgrade's `cargo xtask migrate`, whose xtask
/// compiles into the same folder and is claimed as this project's.
pub fn run_with(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    before: impl FnOnce(&Metadata) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let mut before = Some(before);
    let mut once = |metadata: &Metadata| before.take().map_or(Ok(()), |before| before(metadata));
    build_in(reporter, cargo, plan, Some(&mut once))
}

/// Work run in the taken build folder before the build.
type Before<'a> = &'a mut dyn FnMut(&Metadata) -> Result<(), String>;

fn build_in(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    before: Option<Before<'_>>,
) -> Result<PathBuf, String> {
    let metadata = read_metadata(reporter, cargo, plan)?;
    let _lock = take(reporter, plan)?;
    hand_back(reporter, cargo, plan, &metadata)?;
    if let Some(before) = before {
        before(&metadata)?;
        if plan.folders.shared {
            // What `before` compiled is this project's.
            claim(plan, &metadata, SystemTime::now())?;
        }
    }
    let mut again = false;
    loop {
        let found = snapshot(plan, &metadata);
        let (built, progress) = compile(reporter, cargo, plan, &metadata);
        let ended = SystemTime::now();
        if plan.folders.shared {
            let changed = changed_under(plan, &metadata, &progress, &found, ended);
            if !changed.is_empty() {
                let names = changed.join(", ");
                if again {
                    return Err(format!(
                        "another build kept changing {names} in {} while this one ran; try again once it is done",
                        plan.folders.build.display()
                    ));
                }
                reporter.step(format!(
                    "Building again: another build changed {names} meanwhile"
                ));
                again = true;
                hand_back(reporter, cargo, plan, &metadata)?;
                continue;
            }
            claim(plan, &metadata, ended)?;
        }
        return outcome(built, &progress, &plan.editor);
    }
}

/// The build folder's lock, waited for and said so.
fn take(reporter: &Reporter, plan: &BuildPlan) -> Result<Lock, String> {
    lock::lock_or(&plan.folders.build.join(LOCK_FILE), || {
        reporter.step("Waiting for another build in this engine version's folder to end");
    })
}

/// What `cargo metadata` says of the project (which fetches the engine on
/// a project's first build).
pub fn read_metadata(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
) -> Result<Metadata, String> {
    reporter.step("Reading the project");
    let host = host(cargo)?;
    let mut json = String::new();
    let args = [
        "metadata",
        "--format-version",
        "1",
        "--filter-platform",
        &host,
    ]
    .map(str::to_owned);
    reporter.run(plan.cargo(cargo, &args), |line| json.push_str(line))?;
    let json: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| format!("cannot read cargo metadata: {e}"))?;
    let metadata = metadata::from_json(&json, &plan.game, &plan.editor)?;
    if metadata.editor_apart {
        let said = format!(
            "{} takes no {}: it is built too, but its hot reload will build a different set ({}), which may resolve other features",
            plan.editor,
            metadata::EDITOR_CRATE,
            metadata
                .packages
                .iter()
                .filter(|p| **p != plan.editor)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        log::warn!("{}: {said}", plan.project.display());
        reporter.line(said);
    }
    Ok(metadata)
}

/// Before anything of the project compiles into a shared build folder:
/// cleans each local package the folder holds a build of that the record
/// does not say is this project's as it is now ([`owners`]). Nothing to
/// do when the project builds alone.
pub fn hand_back(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    metadata: &Metadata,
) -> Result<(), String> {
    if !plan.folders.shared {
        return Ok(());
    }
    let owners = Owners::load(&plan.folders.build);
    let foreign = owners.foreign(&metadata.local_names(), &plan.project);
    if foreign.is_empty() {
        return Ok(());
    }
    reporter.step(format!(
        "Rebuilding {}: the shared build folder holds a build this project did not make",
        foreign.join(", ")
    ));
    let mut args = vec!["clean".to_owned()];
    for name in &foreign {
        args.extend(["--package".to_owned(), metadata.spec(name)]);
    }
    reporter.run(plan.cargo(cargo, &args), |line| reporter.line(line))
}

/// Records the local packages as this project's, as the folder holds them.
fn claim(plan: &BuildPlan, metadata: &Metadata, ended: SystemTime) -> Result<(), String> {
    let mut owners = Owners::load(&plan.folders.build);
    owners.claim(&metadata.local_names(), &plan.project, ended);
    owners.save()
}

/// Every local package's fingerprint files, as the folder holds them now.
fn snapshot(plan: &BuildPlan, metadata: &Metadata) -> BTreeMap<String, Units> {
    if !plan.folders.shared {
        return BTreeMap::new();
    }
    metadata
        .local
        .iter()
        .map(|l| (l.name.clone(), owners::units(&plan.folders.build, &l.name)))
        .collect()
}

/// The local packages cargo found built and did not compile, whose files
/// changed between `found` and the build — written by another build after
/// the folder was handed back and before cargo took it, so cargo may have
/// handed on that build's files. A file written after `ended` is a later
/// build's and is not counted.
fn changed_under(
    plan: &BuildPlan,
    metadata: &Metadata,
    progress: &Progress,
    found: &BTreeMap<String, Units>,
    ended: SystemTime,
) -> Vec<String> {
    let mut changed: Vec<String> = progress
        .fresh()
        .filter_map(|id| metadata.local_name(id))
        .filter(|name| {
            let mut now = owners::units(&plan.folders.build, name);
            now.retain(|_, stamp| !stamp.after(ended));
            found.get(*name) != Some(&now)
        })
        .map(str::to_owned)
        .collect();
    changed.sort();
    changed.dedup();
    changed
}

/// The build itself, with its progress: whether cargo succeeded, and what
/// it said.
pub fn compile(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    metadata: &Metadata,
) -> (Result<(), String>, Progress) {
    reporter.step(format!("Building {}", plan.editor));
    let mut progress = Progress::new(metadata.total);
    let total = progress.total();
    reporter.send(JobEvent::Progress { done: 0, total });
    let built = reporter.run(plan.cargo(cargo, &plan.args(&metadata.packages)), |line| {
        let Some(message) = parse_line(line) else {
            reporter.line(line);
            return;
        };
        progress.feed(&message);
        match message {
            CargoMessage::Artifact(_) | CargoMessage::Finished { .. } => {
                reporter.send(JobEvent::Progress {
                    done: progress.done(),
                    total: progress.total(),
                });
            }
            CargoMessage::Diagnostic { level, rendered } if level.starts_with("error") => {
                reporter.send(JobEvent::Error(rendered));
            }
            _ => {}
        }
    });
    (built, progress)
}

/// What a build ended with: the editor's binary only when cargo built
/// everything. A failed build answers its error even when the editor's
/// binary was linked before the game failed — the editor and the game must
/// be one build, or the stamp refuses the game.
pub fn outcome(
    built: Result<(), String>,
    progress: &Progress,
    editor: &str,
) -> Result<PathBuf, String> {
    let errors = progress.errors().len();
    match (built, progress.executable(editor)) {
        (Ok(()), Some(binary)) if progress.finished() == Some(true) => Ok(binary.to_owned()),
        (Ok(()), _) => Err(format!(
            "cargo finished without building the editor's binary `{editor}`"
        )),
        (Err(e), _) if errors > 0 => Err(format!(
            "the build failed with {errors} error{}: {e}",
            if errors == 1 { "" } else { "s" }
        )),
        (Err(e), _) => Err(format!("the build failed: {e}")),
    }
}

/// The triple of the machine `cargo` builds for, from `cargo -vV`.
fn host(cargo: &Path) -> Result<String, String> {
    let output = command(cargo)
        .arg("-vV")
        .output()
        .map_err(|e| format!("cannot run {}: {e}", cargo.display()))?;
    if !output.status.success() {
        return Err(format!("cargo -vV failed: {}", output_text(&output)));
    }
    host_triple(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "cargo -vV names no host".to_owned())
}
