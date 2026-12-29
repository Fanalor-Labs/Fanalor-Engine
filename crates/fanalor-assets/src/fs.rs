//! Where every asset's bytes come from: the disk, or a pack mounted in
//! memory.
//!
//! Every store, scene, prefab and settings file reads through here rather
//! than `std::fs`, so the one place that knows how a file is found is this
//! one. A browser has no disk: a web build fetches a pack of the game's
//! assets before it starts and [`mount`]s it, and every read below answers
//! from it. Natively nothing is mounted and reads go to the disk — unless a
//! test mounts a pack, which is how the web path is tested without a
//! browser.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

/// A pack's files by their path relative to its root, `/`-separated: owned,
/// or where they already are for as long as the program runs.
type Files = HashMap<String, Cow<'static, [u8]>>;

/// The mounted packs, each under its root.
static MOUNTED: RwLock<Vec<(PathBuf, Files)>> = RwLock::new(Vec::new());

/// Serves `files` — relative paths, `/`-separated, and their bytes — as if
/// they were on disk under `root`. A later mount of the same root replaces
/// the earlier one.
pub fn mount(root: impl Into<PathBuf>, files: impl IntoIterator<Item = (String, Vec<u8>)>) {
    let files = files.into_iter().map(|(path, bytes)| (path, bytes.into()));
    mount_files(root.into(), files.collect());
}

/// [`mount`], for bytes that stay where they are for as long as the program
/// runs — a pack the system maps from the app's own package: a file is
/// copied when it is read, never before.
pub fn mount_static(
    root: impl Into<PathBuf>,
    files: impl IntoIterator<Item = (String, &'static [u8])>,
) {
    let files = files.into_iter().map(|(path, bytes)| (path, bytes.into()));
    mount_files(root.into(), files.collect());
}

fn mount_files(root: PathBuf, files: Files) {
    let mut mounted = MOUNTED.write().unwrap_or_else(PoisonError::into_inner);
    mounted.retain(|(existing, _)| *existing != root);
    mounted.push((root, files));
}

/// Takes the pack at `root` away again.
pub fn unmount(root: &Path) {
    let mut mounted = MOUNTED.write().unwrap_or_else(PoisonError::into_inner);
    mounted.retain(|(existing, _)| existing != root);
}

/// The bytes of the file at `path`: from a pack mounted over it, else from
/// the disk (natively; the web has none).
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    if let Some(bytes) = from_pack(path) {
        return bytes;
    }
    from_disk(path)
}

/// [`read`], refusing a file over `max` bytes before reading it: its size
/// is the pack entry's length or the disk's metadata, and a file that grows
/// between the two is cut off at `max + 1` bytes and refused all the same.
/// For a file whose size is untrusted input (a model's buffer).
pub fn read_at_most(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let over = |size: u64| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("it is {size} bytes, over the {max} it may be"),
        )
    };
    if let Some(found) = with_pack(path, |root, relative, files, key| {
        let bytes = files.get(key).ok_or_else(|| not_in_pack(root, relative))?;
        if bytes.len() > max {
            return Err(over(bytes.len() as u64));
        }
        Ok(bytes.to_vec())
    }) {
        return found;
    }
    from_disk_at_most(path, max).and_then(|bytes| match bytes {
        Ok(bytes) => Ok(bytes),
        Err(size) => Err(over(size)),
    })
}

/// Up to `len` bytes of the file at `path` from `offset` — fewer when the
/// file ends first, none past its end — from the pack mounted over it,
/// else the disk. For reading a part of a file whose whole may be large:
/// a model's JSON chunk without its binary one.
pub fn read_range(path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    if let Some(found) = with_pack(path, |root, relative, files, key| {
        let bytes = files.get(key).ok_or_else(|| not_in_pack(root, relative))?;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start.saturating_add(len).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }) {
        return found;
    }
    range_from_disk(path, offset, len)
}

/// Whether a file is at `path`: in the pack mounted over it, else on the
/// disk. What `Path::is_file` would answer, for a target with no disk.
pub fn exists(path: &Path) -> bool {
    if let Some(found) = in_pack(path) {
        return found;
    }
    on_disk(path)
}

/// Whether `path` is answered by a mounted pack rather than the disk — so a
/// caller that would open the file and read it a block at a time (a
/// streamed sound) knows its bytes are already in memory instead.
pub fn is_packed(path: &Path) -> bool {
    in_pack(path).is_some()
}

/// The names of the files directly in the folder `dir` — not its folders,
/// nor what is in them — sorted: from the pack mounted over it, else the
/// disk. A folder that is not there is `NotFound`, in a pack as on disk;
/// in a pack, a folder is there when a file is in it. What a list of a
/// game's own files (its languages' tables) is read from, for a target with
/// no disk.
pub fn files_in(dir: &Path) -> io::Result<Vec<String>> {
    if let Some(found) = with_pack(dir, |root, relative, files, key| {
        let prefix = if key.is_empty() {
            String::new()
        } else {
            format!("{key}/")
        };
        let mut names: Vec<String> = files
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter(|name| !name.is_empty() && !name.contains('/'))
            .map(str::to_owned)
            .collect();
        let is_folder = key.is_empty() || files.keys().any(|path| path.starts_with(&prefix));
        if !is_folder {
            return Err(not_in_pack(root, relative));
        }
        names.sort();
        Ok(names)
    }) {
        return found;
    }
    files_on_disk(dir)
}

/// [`read`], as UTF-8 text.
pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// The pack's answer for `path`, when a mounted pack covers it: its bytes,
/// or not found — a path inside a pack's root that the pack lacks is
/// missing, not looked for on disk, so a web build and a test behave alike.
fn from_pack(path: &Path) -> Option<io::Result<Vec<u8>>> {
    with_pack(path, |root, relative, files, key| {
        files
            .get(key)
            .map(|bytes| bytes.to_vec())
            .ok_or_else(|| not_in_pack(root, relative))
    })
}

/// A path inside a pack's root that the pack lacks.
fn not_in_pack(root: &Path, relative: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("{} is not in the asset pack", root.join(relative).display()),
    )
}

/// Whether the pack covering `path` holds it; `None` when no pack covers it.
fn in_pack(path: &Path) -> Option<bool> {
    with_pack(path, |_, _, files, key| files.contains_key(key))
}

/// Runs `answer` against the pack mounted over `path`, with the pack's root,
/// `path` relative to it, its files and the key `path` has among them.
fn with_pack<T>(path: &Path, answer: impl FnOnce(&Path, &Path, &Files, &str) -> T) -> Option<T> {
    let mounted = MOUNTED.read().unwrap_or_else(PoisonError::into_inner);
    let (root, files) = mounted.iter().find(|(root, _)| path.starts_with(root))?;
    let relative = path.strip_prefix(root).ok()?;
    let key = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    Some(answer(root, relative, files, &key))
}

#[cfg(not(target_arch = "wasm32"))]
fn from_disk(path: &Path) -> io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// The file's bytes, or its size when that is over `max`.
#[cfg(not(target_arch = "wasm32"))]
fn from_disk_at_most(path: &Path, max: usize) -> io::Result<Result<Vec<u8>, u64>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > max as u64 {
        return Ok(Err(size));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Ok(Err(bytes.len() as u64));
    }
    Ok(Ok(bytes))
}

/// Up to `len` bytes of the file on disk from `offset`.
#[cfg(not(target_arch = "wasm32"))]
fn range_from_disk(path: &Path, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(len as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(target_arch = "wasm32")]
fn range_from_disk(path: &Path, _offset: u64, _len: usize) -> io::Result<Vec<u8>> {
    from_disk(path)
}

#[cfg(target_arch = "wasm32")]
fn from_disk_at_most(path: &Path, _max: usize) -> io::Result<Result<Vec<u8>, u64>> {
    from_disk(path).map(Ok)
}

#[cfg(not(target_arch = "wasm32"))]
fn files_on_disk(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        // Through a link, as `read` reads one; a broken link is no file.
        let entry = entry?;
        if entry.path().is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// The web has no disk: a folder no pack covers is not there.
#[cfg(target_arch = "wasm32")]
fn files_on_disk(dir: &Path) -> io::Result<Vec<String>> {
    from_disk(dir).map(|_| Vec::new())
}

#[cfg(not(target_arch = "wasm32"))]
fn on_disk(path: &Path) -> bool {
    path.is_file()
}

#[cfg(target_arch = "wasm32")]
fn on_disk(_path: &Path) -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
fn from_disk(path: &Path) -> io::Result<Vec<u8>> {
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!(
            "{}: the web has no disk, and no asset pack covers it",
            path.display()
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mounted_pack_answers_for_its_root_and_the_disk_for_the_rest() {
        let root = std::env::temp_dir().join(format!("fanalor-pack-{}", std::process::id()));
        mount(
            &root,
            [("scenes/a.ron".to_owned(), b"(version: 1)".to_vec())],
        );
        assert_eq!(
            read_to_string(&root.join("scenes").join("a.ron")).expect("in the pack"),
            "(version: 1)"
        );
        assert!(exists(&root.join("scenes/a.ron")));
        assert!(!exists(&root.join("scenes/b.ron")));
        let missing = read(&root.join("scenes/b.ron")).expect_err("not in the pack");
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);

        // Outside every pack: the disk.
        let outside = std::env::temp_dir().join(format!("fanalor-disk-{}.txt", std::process::id()));
        std::fs::write(&outside, "disk").expect("written");
        assert_eq!(read_to_string(&outside).expect("on disk"), "disk");
        assert!(exists(&outside));
        let _ = std::fs::remove_file(&outside);

        unmount(&root);
        assert!(
            read(&root.join("scenes/a.ron")).is_err(),
            "gone with its pack"
        );
    }

    #[test]
    fn the_files_in_a_folder_from_a_pack_and_from_the_disk() {
        let root = std::env::temp_dir().join(format!("fanalor-pack-list-{}", std::process::id()));
        mount(
            &root,
            [
                ("locale/es.ron".to_owned(), Vec::new()),
                ("locale/en.ron".to_owned(), Vec::new()),
                ("locale/old/fr.ron".to_owned(), Vec::new()),
                ("top.txt".to_owned(), Vec::new()),
            ],
        );
        assert_eq!(
            files_in(&root.join("locale")).expect("in the pack"),
            ["en.ron", "es.ron"],
            "sorted, and not what is in a folder inside"
        );
        assert_eq!(files_in(&root).expect("the pack's root"), ["top.txt"]);
        let missing = files_in(&root.join("fonts")).expect_err("no such folder");
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        unmount(&root);

        let disk = std::env::temp_dir().join(format!("fanalor-list-{}", std::process::id()));
        std::fs::create_dir_all(disk.join("inner")).expect("made");
        std::fs::write(disk.join("b.ron"), "").expect("written");
        std::fs::write(disk.join("a.ron"), "").expect("written");
        assert_eq!(files_in(&disk).expect("on disk"), ["a.ron", "b.ron"]);
        let _ = std::fs::remove_dir_all(&disk);
        assert_eq!(
            files_in(&disk).expect_err("gone").kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn read_at_most_refuses_a_file_over_its_size_before_reading_it() {
        let root = std::env::temp_dir().join(format!("fanalor-pack-max-{}", std::process::id()));
        mount(&root, [("big.bin".to_owned(), vec![0; 10])]);
        assert_eq!(
            read_at_most(&root.join("big.bin"), 10).expect("fits").len(),
            10
        );
        let e = read_at_most(&root.join("big.bin"), 9).expect_err("over");
        assert!(e.to_string().contains("10 bytes, over the 9"), "{e}");
        unmount(&root);

        let disk = std::env::temp_dir().join(format!("fanalor-max-{}.bin", std::process::id()));
        std::fs::write(&disk, [1; 10]).expect("written");
        assert_eq!(read_at_most(&disk, 10).expect("fits"), vec![1; 10]);
        assert!(read_at_most(&disk, 9).is_err());
        let _ = std::fs::remove_file(&disk);
    }

    #[test]
    fn a_range_is_cut_at_the_files_end_in_a_pack_and_on_disk() {
        let root = std::env::temp_dir().join(format!("fanalor-pack-range-{}", std::process::id()));
        mount(&root, [("f.bin".to_owned(), (0..10).collect())]);
        assert_eq!(
            read_range(&root.join("f.bin"), 2, 3).expect("read"),
            vec![2, 3, 4]
        );
        assert_eq!(
            read_range(&root.join("f.bin"), 8, 5).expect("read"),
            vec![8, 9]
        );
        assert!(read_range(&root.join("f.bin"), 20, 5)
            .expect("read")
            .is_empty());
        unmount(&root);

        let disk = std::env::temp_dir().join(format!("fanalor-range-{}.bin", std::process::id()));
        std::fs::write(&disk, (0..10).collect::<Vec<u8>>()).expect("written");
        assert_eq!(read_range(&disk, 2, 3).expect("read"), vec![2, 3, 4]);
        assert_eq!(read_range(&disk, 8, 5).expect("read"), vec![8, 9]);
        let _ = std::fs::remove_file(&disk);
    }

    #[test]
    fn files_left_where_they_are_answer_as_the_copied_ones_do() {
        static PACKED: &[u8] = b"0123456789";
        let root = Path::new("/fanalor-static-pack");
        mount_static(root, [("sounds/a.ogg".to_owned(), PACKED)]);
        let at = root.join("sounds/a.ogg");
        assert_eq!(read(&at).expect("whole"), PACKED);
        assert_eq!(read_range(&at, 4, 3).expect("a part"), b"456");
        assert!(read_at_most(&at, 9).is_err(), "over what it may be");
        assert_eq!(files_in(&root.join("sounds")).expect("listed"), ["a.ogg"]);
        assert!(is_packed(&at));
        unmount(root);
    }
}
