//! A copy of what an upgrade changes, for a project git cannot restore:
//! `Cargo.toml`, `Cargo.lock` and every file `cargo xtask migrate`
//! rewrites, in a dated folder inside the project, in their places.

use std::path::{Path, PathBuf};

/// Where an upgrade's copies go, under the project.
pub const BACKUPS: &str = ".fanalor/upgrade-backups";

/// One upgrade's copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    project: PathBuf,
    folder: PathBuf,
}

impl Backup {
    /// A new, empty backup for the project in `project`, moving from
    /// `was`, dated `seconds` (since 1970): `<project>/.fanalor/
    /// upgrade-backups/<date>_<time>-from-<was>/`.
    pub fn start(project: &Path, was: &str, seconds: u64) -> Result<Self, String> {
        let name = format!(
            "{}-from-{}",
            utc_stamp(seconds),
            crate::paths::folder_name(was)
        );
        let base = project.join(BACKUPS);
        let mut folder = base.join(&name);
        let mut n = 1;
        while folder.exists() {
            folder = base.join(format!("{name}-{n}"));
            n += 1;
        }
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
        Ok(Self {
            project: project.to_owned(),
            folder,
        })
    }

    /// Where the copies are.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Copies `file`, a path inside the project (absolute, or relative to
    /// it), to its place in the backup. A file that is not there is none
    /// to keep.
    pub fn keep(&self, file: &Path) -> Result<(), String> {
        let relative = file.strip_prefix(&self.project).unwrap_or(file);
        if relative.is_absolute() || relative.components().any(|c| c.as_os_str() == "..") {
            return Err(format!("{} is not in the project", file.display()));
        }
        let from = self.project.join(relative);
        if !from.is_file() {
            return Ok(());
        }
        let to = self.folder.join(relative);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::copy(&from, &to)
            .map(|_| ())
            .map_err(|e| format!("cannot copy {} to {}: {e}", from.display(), to.display()))
    }
}

/// `seconds` since 1970 as `YYYY-MM-DD_HH-MM-SS`, in UTC: a folder name
/// that sorts by date.
pub fn utc_stamp(seconds: u64) -> String {
    let days = seconds / 86_400;
    let time = seconds % 86_400;
    // Howard Hinnant's civil_from_days, for days since 1970-01-01.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}_{:02}-{:02}-{:02}",
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::Scratch;

    use super::*;

    #[test]
    fn a_stamp_reads_as_its_utc_date_on_3_known_days() {
        assert_eq!(utc_stamp(0), "1970-01-01_00-00-00");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29_00-00-00");
        assert_eq!(utc_stamp(1_798_675_261), "2026-12-31_00-01-01");
    }

    #[test]
    fn a_backup_keeps_2_files_in_their_places_and_refuses_1_outside() {
        let dir = Scratch::new("hub-backup");
        std::fs::create_dir_all(dir.join("game/scenes")).expect("folder");
        std::fs::write(dir.join("Cargo.toml"), "root").expect("write");
        std::fs::write(dir.join("game/scenes/a.ron"), "scene").expect("write");
        let backup = Backup::start(dir.path(), "v0.6.0", 0).expect("started");
        backup.keep(Path::new("Cargo.toml")).expect("kept");
        backup.keep(&dir.join("game/scenes/a.ron")).expect("kept");
        backup.keep(Path::new("Cargo.lock")).expect("none to keep");
        assert!(backup.keep(Path::new("../elsewhere")).is_err());
        let folder = backup.folder();
        assert!(folder.ends_with("1970-01-01_00-00-00-from-v0.6.0"));
        assert_eq!(
            std::fs::read_to_string(folder.join("Cargo.toml")).expect("copy"),
            "root"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("game/scenes/a.ron")).expect("copy"),
            "scene"
        );
        let second = Backup::start(dir.path(), "v0.6.0", 0).expect("started");
        assert_ne!(
            second.folder(),
            folder,
            "a second upgrade in the same second"
        );
    }
}
