//! Writing a release's files so a failure leaves the tree as it was: a
//! new file never over an old one, the folders made for it known so they
//! can be taken back, and a file replaced whole by a rename.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// A file this run created, with the folders it made for it.
#[derive(Debug)]
pub struct Created {
    file: PathBuf,
    /// Deepest first.
    dirs: Vec<PathBuf>,
}

impl Created {
    /// Removes the file and the folders made for it; whether all went.
    pub fn undo(self) -> bool {
        let mut gone = std::fs::remove_file(&self.file).is_ok();
        for dir in &self.dirs {
            gone &= std::fs::remove_dir(dir).is_ok();
        }
        gone
    }
}

/// Writes `text` to `file`, which must not exist, making its folders.
pub fn create_new(file: &Path, text: &str) -> Result<Created, String> {
    let mut dirs = Vec::new();
    let mut dir = file.parent();
    while let Some(missing) = dir.filter(|dir| !dir.exists()) {
        dirs.push(missing.to_path_buf());
        dir = missing.parent();
    }
    let created = Created {
        file: file.to_path_buf(),
        dirs,
    };
    if let Some(parent) = file.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            Created {
                file: PathBuf::new(),
                ..created
            }
            .undo();
            return Err(error.to_string());
        }
    }
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .and_then(|mut out| out.write_all(text.as_bytes()));
    match written {
        Ok(()) => Ok(created),
        // Not ours to remove if it was there; the folders are.
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(error.to_string()),
        Err(error) => {
            created.undo();
            Err(error.to_string())
        }
    }
}

/// Replaces `file` with `text` whole: written beside it, then renamed
/// over it, so a failure leaves the old file.
pub fn replace(file: &Path, text: &str) -> Result<(), String> {
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = file.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let result = std::fs::write(&temp, text).and_then(|()| std::fs::rename(&temp, file));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_testkit::Scratch;

    #[test]
    fn a_new_file_and_its_folders_are_taken_back() {
        let scratch = Scratch::new("fanalor-xtask-write");
        std::fs::create_dir_all(scratch.join("changelog")).expect("folder");
        let file = scratch.join("changelog/1.x/1.0/1.0.0.md");
        let created = create_new(&file, "x\n").expect("created");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "x\n");
        assert!(created.undo());
        assert!(!scratch.join("changelog/1.x").exists());
        assert!(scratch.join("changelog").exists(), "not made by it");
    }

    #[test]
    fn an_existing_file_is_refused_and_kept() {
        let scratch = Scratch::new("fanalor-xtask-write");
        let file = scratch.join("a.md");
        std::fs::write(&file, "mine\n").expect("written");
        assert!(create_new(&file, "x\n").is_err());
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "mine\n");
    }

    #[test]
    fn a_replace_leaves_no_temporary_file() {
        let scratch = Scratch::new("fanalor-xtask-write");
        let file = scratch.join("CHANGELOG.md");
        std::fs::write(&file, "old\n").expect("written");
        replace(&file, "new\n").expect("replaced");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "new\n");
        let names: Vec<_> = std::fs::read_dir(scratch.path())
            .expect("listed")
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["CHANGELOG.md"]);
        // Into a folder that is not there: an error, the temp file gone.
        assert!(replace(&scratch.join("nowhere/CHANGELOG.md"), "x").is_err());
    }
}
