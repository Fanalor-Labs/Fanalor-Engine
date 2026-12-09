//! A GPU test's witness (stage 164): it installs the engine's logger in
//! capture mode, keeps the test's shots and the adapter that drew them,
//! and, if the test fails, prints the adapter line and the captured log
//! and writes the shots as PNGs into the test's folder under
//! `FANALOR_TEST_ARTIFACTS` (`fanalor_testkit::artifacts_root`) — the
//! folder CI uploads from a failed job. A passing test writes nothing and
//! prints nothing.
//!
//! A crash (a signal, not a panic) runs no destructor: the witness says
//! nothing then, and the process's exit status is what is left.

use std::path::{Path, PathBuf};

use fanalor_core::logging::{self, LogCapture};
use fanalor_core::{Headless, Screenshot};
use fanalor_testkit::Evidence;

/// What one test has seen; reports it if dropped while the test panics.
pub struct Witness {
    folder: PathBuf,
    evidence: Evidence,
    logs: LogCapture,
    /// Whether a failure's report is printed as well as written.
    printed: bool,
}

impl Witness {
    /// A witness for the test called `test`, writing into its folder under
    /// the artifacts root.
    pub fn new(test: &str) -> Self {
        Self::with(test, &fanalor_testkit::artifacts_root(), true)
    }

    /// A witness writing under `root` and printing nothing: for the
    /// witness's own test, whose failure is meant and reads its report
    /// back from the folder.
    pub fn silent_in(test: &str, root: &Path) -> Self {
        Self::with(test, root, false)
    }

    fn with(test: &str, root: &Path, printed: bool) -> Self {
        logging::init_captured();
        Self {
            folder: root.join(test),
            evidence: Evidence::new(),
            logs: logging::capture(),
            printed,
        }
    }

    /// The folder a failure writes into.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Notes the adapter `session` draws with, once it has one.
    pub fn saw(&mut self, session: &Headless) {
        if let Some(info) = session.adapter() {
            self.evidence.set_adapter(&info);
        }
    }

    /// Keeps `shot` as `name`, for a failure to write.
    pub fn keep(&mut self, name: &str, shot: &Screenshot) {
        self.evidence
            .keep(name, shot.width, shot.height, &shot.rgba);
    }
}

impl Drop for Witness {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let mut lines: Vec<String> = self
            .logs
            .drain()
            .into_iter()
            .map(|line| format!("[{} {}] {}", line.level, line.target, line.message))
            .collect();
        let missed = self.logs.missed();
        if missed > 0 {
            lines.insert(0, format!("({missed} earlier lines fell out of the ring)"));
        }
        let report = self.evidence.write(&self.folder, &lines);
        if !self.printed {
            return;
        }
        eprintln!(
            "--- what the failed test saw ({}) ---\n{}--- end ---",
            self.folder.display(),
            report.text
        );
    }
}
