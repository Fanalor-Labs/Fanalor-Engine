//! The copies game libraries are loaded from, and clearing away the copies
//! no process uses any more.
//!
//! **Where**: a `fanalor-games/` folder beside the library — under cargo's
//! `<target>/<profile>/` for a game the editor builds. On the build's own
//! disk, a copy can share the library's blocks where the file system
//! clones files (`std::fs::copy` reflinks on btrfs and XFS, clones on APFS
//! and ReFS), it never lands on a `/tmp` held in memory (tmpfs), and
//! `cargo clean` takes it. Where that folder cannot be made — a library
//! installed read-only — the temporary folder is used instead.
//!
//! **Whose**: each process copying into a folder holds an exclusive lock
//! on a file of its own there, `<owner>.lock`, for as long as it lives,
//! and names its copies `<owner>-<n>-<file>`. Before each copy, a sweep
//! removes the copies of every owner whose lock it can take — that process
//! is gone — and of owners with no lock file left, and leaves those of a
//! process still running: unlinking a running editor's copy would leave
//! its mapping intact on Linux, but race a copy it is about to load.
//!
//! The lock is taken under a name no sweep reads (`<owner>.claiming`) and
//! only then renamed into place, so a sweep never finds an owner's lock
//! file unheld while the owner lives.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// The folder copies go in, beside the library.
const FOLDER: &str = "fanalor-games";

/// An owner's lock file's extension.
const LOCK: &str = "lock";

/// The extension a lock file has until it is held.
const CLAIMING: &str = "claiming";

/// Numbers this process's copies.
static COPIES: AtomicU32 = AtomicU32::new(0);

/// The folders this process copies into, each with the lock it holds
/// there: held until the process ends.
static HELD: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

/// This process's name as an owner of copies: its id and the time it first
/// copied, so a process given a dead one's id is another owner. No `-` in
/// it: a copy's owner is the part of its name before the first.
fn owner() -> &'static str {
    static OWNER: OnceLock<String> = OnceLock::new();
    OWNER.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        format!("p{}t{nanos}", std::process::id())
    })
}

/// The folder a copy of the library at `path` goes in: beside it, made if
/// it is not there, or the temporary folder's.
pub(super) fn folder_for(path: &Path) -> io::Result<PathBuf> {
    if let Some(beside) = path.parent().map(|dir| dir.join(FOLDER)) {
        if std::fs::create_dir_all(&beside).is_ok() {
            return Ok(beside);
        }
    }
    let temporary = std::env::temp_dir().join(FOLDER);
    std::fs::create_dir_all(&temporary)?;
    Ok(temporary)
}

/// A fresh copy of the library at `path` to load, under a name no other
/// copy had, after sweeping the folder of copies no process uses.
pub(super) fn copy_to_load(path: &Path) -> io::Result<PathBuf> {
    let dir = folder_for(path)?;
    claim(&dir)?;
    sweep(&dir, owner());
    let name = path
        .file_name()
        .map_or_else(|| "game".into(), |n| n.to_string_lossy().into_owned());
    loop {
        let n = COPIES.fetch_add(1, Ordering::Relaxed);
        let copy = dir.join(format!("{}-{n}-{name}", owner()));
        match OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
        return match std::fs::copy(path, &copy) {
            Ok(_) => Ok(copy),
            Err(e) => {
                remove(&copy);
                Err(e)
            }
        };
    }
}

/// Removes a copy: one the loader still holds cannot be on Windows, and
/// the next sweep after this process ends takes it.
pub(super) fn remove(copy: &Path) {
    let _ = std::fs::remove_file(copy);
}

/// Holds this process's lock in `dir`, taking it the first time.
fn claim(dir: &Path) -> io::Result<()> {
    let mut held = HELD
        .lock()
        .map_err(|_| io::Error::other("the copies' locks were poisoned"))?;
    if held.iter().any(|(at, _)| at == dir) {
        return Ok(());
    }
    let claiming = dir.join(format!("{}.{CLAIMING}", owner()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&claiming)?;
    if let Err(e) = file.try_lock() {
        // A file system without locks: the copies are made all the same,
        // and a sweep that cannot lock this file either leaves them be.
        log::warn!(
            "could not lock {}: {e}; copies of game libraries there are kept",
            claiming.display()
        );
    }
    std::fs::rename(&claiming, dir.join(format!("{}.{LOCK}", owner())))?;
    held.push((dir.to_path_buf(), file));
    Ok(())
}

/// Removes from `dir` the copies of every owner but `own` that is gone:
/// its lock file can be locked, or it has none. The lock files of the
/// owners found gone go too.
fn sweep(dir: &Path, own: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let mut alive = HashSet::new();
    let mut gone = Vec::new();
    for name in &names {
        let Some(owner) = name.strip_suffix(&format!(".{LOCK}")) else {
            continue;
        };
        if owner == own {
            continue;
        }
        let lock = dir.join(name);
        match File::open(&lock).map(|file| file.try_lock().map(|()| file)) {
            Ok(Ok(file)) => gone.push((owner, lock, file)),
            // Held — the process runs — or not lockable here: kept.
            Ok(Err(_)) | Err(_) => {
                alive.insert(owner);
            }
        }
    }
    for name in &names {
        if name.ends_with(&format!(".{LOCK}")) || name.ends_with(&format!(".{CLAIMING}")) {
            continue;
        }
        let Some((owner, _)) = name.split_once('-') else {
            continue;
        };
        if owner != own && !alive.contains(owner) {
            remove(&dir.join(name));
        }
    }
    for (_, lock, file) in gone {
        drop(file);
        let _ = std::fs::remove_file(lock);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        std::fs::write(path, b"copy").expect("written");
    }

    #[test]
    fn a_sweep_takes_the_copies_of_owners_gone_and_keeps_those_of_owners_running() {
        let dir = fanalor_testkit::scratch_root();
        // Another process, running: it holds its lock.
        let running = File::create(dir.join("prun.lock")).expect("a lock file");
        running.try_lock().expect("held");
        touch(&dir.join("prun-0-libgame.so"));
        // Another, gone: its lock file is there, held by nobody.
        drop(File::create(dir.join("pgone.lock")).expect("a lock file"));
        touch(&dir.join("pgone-0-libgame.so"));
        touch(&dir.join("pgone-1-libgame.so"));
        // One that left a copy and no lock.
        touch(&dir.join("plost-0-libgame.so"));
        // This one's own, and a lock being claimed.
        touch(&dir.join("pme-0-libgame.so"));
        touch(&dir.join("pnew.claiming"));

        sweep(&dir, "pme");

        let left = |name: &str| dir.join(name).exists();
        assert!(left("prun-0-libgame.so") && left("prun.lock"), "running");
        assert!(!left("pgone-0-libgame.so") && !left("pgone-1-libgame.so"));
        assert!(
            !left("pgone.lock"),
            "a gone owner's lock goes with its copies"
        );
        assert!(!left("plost-0-libgame.so"), "no lock: no owner");
        assert!(left("pme-0-libgame.so"), "its own");
        assert!(left("pnew.claiming"), "a lock being claimed is not read");

        // The running one ends: its lock is let go, and its copies are next.
        drop(running);
        sweep(&dir, "pme");
        assert!(!left("prun-0-libgame.so") && !left("prun.lock"));
    }

    #[test]
    fn a_copy_lands_beside_the_library_under_this_process_s_held_lock() {
        let dir = fanalor_testkit::scratch_root();
        let library = dir.join("libgame.so");
        std::fs::write(&library, b"not really a library").expect("written");

        let first = copy_to_load(&library).expect("copied");
        let second = copy_to_load(&library).expect("copied");

        let folder = dir.join(FOLDER);
        assert_eq!(first.parent(), Some(folder.as_path()));
        assert_ne!(first, second, "every copy is a fresh file");
        assert_eq!(
            std::fs::read(&second).expect("read"),
            b"not really a library"
        );
        let lock = folder.join(format!("{}.{LOCK}", owner()));
        let other = File::open(&lock).expect("this process's lock file");
        assert!(other.try_lock().is_err(), "held while this process runs");
        // Another process's sweep keeps them.
        sweep(&folder, "pother");
        assert!(first.exists() && second.exists());
    }
}
