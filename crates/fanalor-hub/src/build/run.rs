//! A build job's steps: read what it will compile, hand back what another
//! project left in the shared folder, then build with progress.

use std::path::{Path, PathBuf};

use super::messages::{parse_line, CargoMessage};
use super::metadata::{self, host_triple, Metadata};
use super::owners::Owners;
use super::progress::Progress;
use super::BuildPlan;
use crate::jobs::{JobEvent, Reporter};
use crate::process::{command, output_text};

/// Builds `plan` with `cargo`, reporting through `reporter`; the editor's
/// binary this build made. A failed build answers its error and nothing
/// else, so a stale binary from an earlier build is never handed on.
pub fn run(reporter: &Reporter, cargo: &Path, plan: &BuildPlan) -> Result<PathBuf, String> {
    let metadata = read_metadata(reporter, cargo, plan)?;
    hand_back(reporter, cargo, plan, &metadata)?;
    compile(reporter, cargo, plan, &metadata)
}

/// What the build will compile, from `cargo metadata` (which fetches the
/// engine on a project's first build).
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
    metadata::from_json(&json, &plan.packages())
}

/// Before anything of the project compiles into a shared build folder:
/// cleans the members another project built there, and claims them all
/// ([`owners`](super::owners)). Nothing to do when the project builds
/// alone.
pub fn hand_back(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    metadata: &Metadata,
) -> Result<(), String> {
    if !plan.folders.shared {
        return Ok(());
    }
    let mut owners = Owners::load(&plan.folders.build);
    let foreign = owners.foreign(&metadata.members, &plan.project);
    if !foreign.is_empty() {
        reporter.step(format!(
            "Rebuilding {}: the shared build folder holds another project's",
            foreign.join(", ")
        ));
        let mut args = vec!["clean".to_owned()];
        for name in &foreign {
            args.extend(["--package".to_owned(), name.clone()]);
        }
        reporter.run(plan.cargo(cargo, &args), |line| reporter.line(line))?;
    }
    owners.claim(&metadata.members, &plan.project);
    owners.save()
}

/// The build itself, with its progress; the editor's binary it made.
pub fn compile(
    reporter: &Reporter,
    cargo: &Path,
    plan: &BuildPlan,
    metadata: &Metadata,
) -> Result<PathBuf, String> {
    reporter.step(format!("Building {}", plan.editor));
    let mut progress = Progress::new(metadata.total);
    let total = progress.total();
    reporter.send(JobEvent::Progress { done: 0, total });
    let built = reporter.run(plan.cargo(cargo, &plan.args()), |line| {
        let Some(message) = parse_line(line) else {
            reporter.line(line);
            return;
        };
        progress.feed(&message);
        match message {
            CargoMessage::Artifact(_) => reporter.send(JobEvent::Progress {
                done: progress.done(),
                total: progress.total(),
            }),
            CargoMessage::Diagnostic { level, rendered } if level.starts_with("error") => {
                reporter.send(JobEvent::Error(rendered));
            }
            _ => {}
        }
    });
    outcome(built, &progress, &plan.editor)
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
