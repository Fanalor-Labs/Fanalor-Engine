//! What an upgrade leaves to do by hand: the materials the new engine refuses,
//! which `cargo xtask migrate` names and cannot write.
//!
//! Its lines are kept apart from a job's output, which drops its oldest, and by
//! the Hub rather than the job, as they outlast the build that said them: a
//! build passes with a refused material, which the game then draws plainly. Each
//! later build of the project asks again until there is none ([`ask_again`]).
//! They are kept while the Hub runs; `cargo xtask migrate --check` says them
//! at any time.

use std::path::Path;

use crate::build::BuildPlan;
use crate::jobs::{JobEvent, Reporter};

/// The start of a line of what is left.
const MARK: &str = "by hand: ";

/// What a run of `migrate` said.
#[derive(Debug, Default, PartialEq, Eq)]
struct Said {
    left: Vec<String>,
    /// Whether it got past the materials, to the files it compares after them.
    compared: bool,
}

impl Said {
    fn take(&mut self, line: &str) {
        if let Some(what) = line.strip_prefix(MARK) {
            self.left.push(what.to_owned());
        }
        self.compared |= line.starts_with("out of date: ") || line.starts_with("old name: ");
    }

    /// What is left, when the run answers that: one that failed before it
    /// looked — its xtask does not compile, a scene does not read — does not.
    fn answer(self, ended_well: bool) -> Option<Vec<String>> {
        (ended_well || self.compared || !self.left.is_empty()).then_some(self.left)
    }
}

/// Runs the project's `cargo xtask migrate`, and says what it leaves.
pub fn migrate(reporter: &Reporter, cargo: &Path, plan: &BuildPlan) -> Result<(), String> {
    reporter.step("cargo xtask migrate");
    run(reporter, cargo, plan, &["xtask", "migrate"])
}

/// Says again what is left in the project, before a build of it. That there
/// is something, or that it cannot be told, stops no build: only a cancelled
/// job does.
pub fn ask_again(reporter: &Reporter, cargo: &Path, plan: &BuildPlan) -> Result<(), String> {
    reporter.step("Looking for what the upgrade left to change by hand");
    match run(reporter, cargo, plan, &["xtask", "migrate", "--check"]) {
        Err(e) if reporter.is_cancelled() => Err(e),
        Err(e) => {
            log::info!("migrate --check: {e}");
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

fn run(reporter: &Reporter, cargo: &Path, plan: &BuildPlan, args: &[&str]) -> Result<(), String> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let mut said = Said::default();
    let ended = reporter.run(plan.cargo(cargo, &args), |line| {
        reporter.line(line);
        said.take(line);
    });
    // A job stopped half way has said half of them.
    if !reporter.is_cancelled() {
        if let Some(left) = said.answer(ended.is_ok()) {
            reporter.send(JobEvent::ByHand(left));
        }
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(lines: &[&str]) -> Said {
        let mut said = Said::default();
        lines.iter().for_each(|line| said.take(line));
        said
    }

    #[test]
    fn a_run_that_ended_well_or_named_1_answers_and_one_that_never_looked_does_not() {
        let lines = ["by hand: a.material.ron: 6 textures", "migrated b.ron"];
        let left = vec!["a.material.ron: 6 textures".to_owned()];
        assert_eq!(said(&lines).answer(true), Some(left.clone()));
        assert_eq!(said(&lines).answer(false), Some(left));
        assert_eq!(said(&["all up to date"]).answer(true), Some(Vec::new()));
        let only_scenes = said(&["out of date: a.ron (Scene)"]);
        assert_eq!(only_scenes.answer(false), Some(Vec::new()));
        assert_eq!(said(&[]).answer(false), None, "it did not compile");
    }
}
