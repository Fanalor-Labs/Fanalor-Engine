//! The copies game libraries are loaded from, and clearing away the copies
//! no process uses any more.
//!
//! **Where**: a `fanalor-games/` folder beside the library — under cargo's
//! `<target>/<profile>/` for a game the editor builds — so a copy lands on
//! the build's own disk, never on a `/tmp` held in memory (tmpfs), and
//! `cargo clean` takes it (on Windows, not the copies a running editor has
//! loaded: those are locked until it exits). On Linux `std::fs::copy` goes
//! through `copy_file_range`, which a file system that clones (btrfs, XFS
//! with reflinks) may serve by sharing the library's blocks; elsewhere a
//! copy is a full one. Where a copy cannot be made there — a folder made
//! by another user, a read-only mount — a folder of this user's own in
//! the temporary folder is used instead (`copies/temporary.rs`).
//!
//! **Whose**: each process copying into a folder holds an exclusive lock
//! on a file of its own there, `<owner>.lock`, for as long as it lives,
//! and names its copies `<owner>-<n>-<file>`. Before each copy, a sweep
//! removes the copies of every owner whose lock it can take — that process
//! is gone — and of owners with no lock file left, and leaves those of a
//! process still running: unlinking a running editor's copy would leave
//! its mapping intact on Linux, but race a copy it is about to load.
//!
//! The lock is taken under a name no sweep reads as a lock
//! (`<owner>.claiming`) and only then renamed into place, so a sweep never
//! finds an owner's lock file unheld while the owner lives. A claim that
//! fails removes its `.claiming` file; one a process left as it died is
//! removed by a sweep once it is unheld and a minute old, far longer than
//! a claim takes.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

mod temporary;

/// The folder copies go in, beside the library.
const FOLDER: &str = "fanalor-games";

/// An owner's lock file's extension.
const LOCK: &str = "lock";

/// The extension a lock file has until it is held.
const CLAIMING: &str = "claiming";

/// How old an unheld `.claiming` file is before a sweep takes it for one
/// a dead process left: a claim takes microseconds.
const CLAIM_LEFT_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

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

/// The folder beside the library at `path` its copies go in first.
pub(super) fn beside(path: &Path) -> Option<PathBuf> {
    path.parent().map(|dir| dir.join(FOLDER))
}

/// A fresh copy of the library at `path` to load, under a name no other
/// copy had, after sweeping the folder of copies no process uses: beside
/// the library, or, when anything there fails, in the temporary folder.
pub(super) fn copy_to_load(path: &Path) -> io::Result<PathBuf> {
    if let Some(beside) = beside(path) {
        match copy_into(&beside, path) {
            Ok(copy) => return Ok(copy),
            Err(error) => log::info!(
                "could not copy the game library into {}: {error}; copying it into the \
                 temporary folder",
                beside.display()
            ),
        }
    }
    copy_into(&temporary::folder()?, path)
}

/// A fresh copy of the library at `path` in `dir`, made if it is not there.
fn copy_into(dir: &Path, path: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    claim(dir)?;
    sweep(dir, owner());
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
    // This process's own name, and claims are one at a time (`HELD`): one
    // an earlier claim of its own left is opened again, not in the way.
    let claiming = dir.join(format!("{}.{CLAIMING}", owner()));
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&claiming)?;
    if let Err(e) = file.try_lock() {
        // A file system without locks: the copies are made all the same,
        // and a sweep that cannot lock this file either leaves them be.
        log::warn!(
            "could not lock {}: {e}; copies of game libraries there are kept",
            claiming.display()
        );
    }
    if let Err(error) = std::fs::rename(&claiming, dir.join(format!("{}.{LOCK}", owner()))) {
        // Windows refuses it while another program — a virus scanner, an
        // indexer — has the new file open.
        drop(file);
        let _ = std::fs::remove_file(&claiming);
        return Err(error);
    }
    held.push((dir.to_path_buf(), file));
    Ok(())
}

/// Removes from `dir` the copies of every owner but `own` that is gone:
/// its lock file can be locked, or it has none. The lock files of the
/// owners found gone go too, and `.claiming` files left by a claim that
/// died ([`left_claim`]).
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
        if name.ends_with(&format!(".{CLAIMING}")) {
            let claiming = dir.join(name);
            if left_claim(&claiming) {
                remove(&claiming);
            }
            continue;
        }
        if name.ends_with(&format!(".{LOCK}")) {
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

/// Whether `claiming` was left by a claim that died: nobody holds it, and
/// it is older than any claim under way. One being claimed is held, or
/// was made a moment ago.
fn left_claim(claiming: &Path) -> bool {
    let old = std::fs::metadata(claiming)
        .and_then(|m| m.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > CLAIM_LEFT_AFTER));
    old && File::open(claiming).is_ok_and(|file| file.try_lock().is_ok())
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
        // A claim that died long ago, and one as old but still held.
        let a_while_ago = std::time::SystemTime::now() - 2 * CLAIM_LEFT_AFTER;
        let dead = File::create(dir.join("pdead.claiming")).expect("a claim");
        dead.set_modified(a_while_ago).expect("aged");
        drop(dead);
        let slow = File::create(dir.join("pslow.claiming")).expect("a claim");
        slow.set_modified(a_while_ago).expect("aged");
        slow.try_lock().expect("held");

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
        assert!(!left("pdead.claiming"), "a claim that died is cleared");
        assert!(left("pslow.claiming"), "a held claim is not");
        drop(slow);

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

    #[test]
    fn a_copy_that_cannot_be_made_beside_the_library_is_made_in_the_temporary_folder() {
        let dir = fanalor_testkit::scratch_root();
        let library = dir.join("libgame.so");
        std::fs::write(&library, b"not really a library").expect("written");
        // The folder there, and in it something this process's lock file
        // cannot be renamed onto: the claim fails, as in a folder another
        // user made or a read-only mount (which root, running this, would
        // write to all the same).
        let folder = dir.join(FOLDER);
        let blocked = folder.join(format!("{}.{LOCK}", owner()));
        std::fs::create_dir_all(blocked.join("inside")).expect("in the way");

        let copy = copy_to_load(&library).expect("copied all the same");

        let temporary = temporary::folder().expect("this user's temporary folder");
        assert_eq!(copy.parent(), Some(temporary.as_path()));
        let claiming = folder.join(format!("{}.{CLAIMING}", owner()));
        assert!(!claiming.exists(), "a failed claim leaves nothing behind");
        remove(&copy);

        // Out of the way again: the next load claims the folder beside it.
        std::fs::remove_dir_all(&blocked).expect("cleared");
        let copy = copy_to_load(&library).expect("copied");
        assert_eq!(copy.parent(), Some(folder.as_path()));
    }
}
