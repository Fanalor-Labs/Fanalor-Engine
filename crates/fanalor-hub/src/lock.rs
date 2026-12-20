//! A lock between processes on one file: two Hubs on one machine, or a
//! Hub and itself started twice, take turns on the list and on a shared
//! build folder.

use std::fs::{File, OpenOptions};
use std::path::Path;

/// An exclusive lock on a file, held until dropped.
#[derive(Debug)]
pub struct Lock {
    // Closing the file lets go of the lock.
    _file: File,
}

/// Waits for, then takes, the exclusive lock on `path`, created (with its
/// folder) if it is not there. The file holds nothing; it only is locked.
pub fn lock(path: &Path) -> Result<Lock, String> {
    lock_or(path, || {})
}

/// [`lock`], calling `waiting` first when another holder makes it wait.
pub fn lock_or(path: &Path, waiting: impl FnOnce()) -> Result<Lock, String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    match file.try_lock() {
        Ok(()) => return Ok(Lock { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => waiting(),
        Err(std::fs::TryLockError::Error(e)) => {
            return Err(format!("cannot lock {}: {e}", path.display()))
        }
    }
    file.lock()
        .map_err(|e| format!("cannot lock {}: {e}", path.display()))?;
    Ok(Lock { _file: file })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use fanalor_testkit::Scratch;

    use super::*;

    #[test]
    fn a_second_lock_waits_until_the_1_held_is_let_go() {
        let dir = Scratch::new("hub-lock");
        let path = dir.join("sub").join("a.lock");
        let held = lock(&path).expect("locked");
        let (sent, taken) = mpsc::channel();
        let other = path.clone();
        let waiter = std::thread::spawn(move || {
            let second = lock(&other).expect("locked at last");
            let _ = sent.send(());
            drop(second);
        });
        assert!(
            taken.recv_timeout(Duration::from_millis(200)).is_err(),
            "it waited"
        );
        drop(held);
        assert!(
            taken.recv_timeout(Duration::from_secs(5)).is_ok(),
            "then it took it"
        );
        let _ = waiter.join();
    }
}
