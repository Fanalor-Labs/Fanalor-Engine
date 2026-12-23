//! The temporary folder's copies folder, when one beside the library
//! will not do: this user's own.
//!
//! On Unix the temporary folder is shared by every user (`/tmp`, sticky
//! and world-writable). A copies folder there that another user could
//! write to — made by them before this user's first load, or left open —
//! would let them swap a library between its copy and its load, and run
//! their code in this user's editor. So it is named for this user,
//! `fanalor-games-<uid>`, made readable and writable by them alone, and a
//! folder of that name that is not theirs alone is refused, not used.
//! Windows gives each user a temporary folder of their own.

use std::io;
use std::path::{Path, PathBuf};

use super::FOLDER;

/// This user's copies folder in the temporary folder, made if it is not
/// there; refused when one of its name is not this user's alone.
pub(super) fn folder() -> io::Result<PathBuf> {
    folder_in(&std::env::temp_dir())
}

#[cfg(unix)]
fn folder_in(temporary: &Path) -> io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;

    let uid = user(temporary)?;
    let dir = temporary.join(format!("{FOLDER}-{uid}"));
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    check_private(&dir, uid)?;
    Ok(dir)
}

#[cfg(not(unix))]
fn folder_in(temporary: &Path) -> io::Result<PathBuf> {
    let dir = temporary.join(FOLDER);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// This process's user id: the owner of a file it makes in `temporary`
/// — std has no `getuid`, and this crate takes no dependency for one.
#[cfg(unix)]
fn user(temporary: &Path) -> io::Result<u32> {
    use std::os::unix::fs::MetadataExt;
    use std::sync::OnceLock;

    static USER: OnceLock<u32> = OnceLock::new();
    if let Some(&uid) = USER.get() {
        return Ok(uid);
    }
    // Made fresh (`create_new` follows no link), named for this process.
    let probe = temporary.join(format!("{FOLDER}-user-{}", super::owner()));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    let uid = file.metadata()?.uid();
    drop(file);
    let _ = std::fs::remove_file(&probe);
    Ok(*USER.get_or_init(|| uid))
}

/// `Ok` when `dir` is a folder — not a link to one — owned by `uid` that
/// nobody else may write to.
#[cfg(unix)]
fn check_private(dir: &Path, uid: u32) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;

    let meta = std::fs::symlink_metadata(dir)?;
    if meta.is_dir() && meta.uid() == uid && meta.mode() & 0o022 == 0 {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is not this user's own folder (owner {}, mode {:o}): not loading a game \
             library from it",
            dir.display(),
            meta.uid(),
            meta.mode() & 0o7777
        ),
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_folder_others_may_write_to_or_another_user_owns_is_refused() {
        let scratch = fanalor_testkit::scratch_root();
        let uid = user(&scratch).expect("this user");

        let own = folder_in(&scratch).expect("made");
        assert_eq!(own, scratch.join(format!("{FOLDER}-{uid}")));
        let mode = std::fs::metadata(&own).expect("there").permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "made for this user alone");
        assert_eq!(folder_in(&scratch).expect("found again"), own);

        // Left open to everyone — made so by someone, or by a umask.
        std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o777)).expect("opened");
        let open = folder_in(&scratch).expect_err("others may write to it");
        assert_eq!(open.kind(), io::ErrorKind::PermissionDenied, "{open}");

        // Another user's (which the tests, one user, can only pretend).
        std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o700)).expect("closed");
        assert!(check_private(&own, uid).is_ok());
        assert!(
            check_private(&own, uid.wrapping_add(1)).is_err(),
            "not theirs"
        );

        // A link to a folder of theirs is not theirs.
        let link = scratch.join("link");
        std::os::unix::fs::symlink(&own, &link).expect("linked");
        assert!(check_private(&link, uid).is_err(), "a link is refused");
    }
}
