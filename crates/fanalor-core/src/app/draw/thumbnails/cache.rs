//! Thumbnails kept on disk, in the project's `.fanalor/thumbnails/` —
//! beside `editor-state.ron` (stage 145), ignored by git — so a project
//! opened again shows every picture it drew before without drawing it.
//!
//! One 128-pixel PNG a picture, named by its key (`key.rs`), so a file
//! changed since is simply another name and the stale picture is never
//! read. Kept under [`LIMIT`] bytes: past it, the least recently shown
//! go first, a file's modified time being when it was last shown — no
//! index beside them to fall out of step or be corrupt.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::SIZE;

/// The most the folder holds, in bytes.
pub(super) const LIMIT: u64 = 64 * 1024 * 1024;

/// What the cache holds under a key.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// The picture: straight-alpha sRGB RGBA, [`SIZE`] a side.
    Picture(Vec<u8>),
    /// Nothing.
    Missing,
    /// A file that would not read as a picture of [`SIZE`]: said once,
    /// removed, to be drawn again.
    Corrupt,
}

/// One kept file's size and when it was last shown.
#[derive(Debug, Clone, Copy)]
struct File {
    bytes: u64,
    shown: SystemTime,
}

/// The pictures in one folder.
#[derive(Debug)]
pub(super) struct DiskCache {
    dir: PathBuf,
    limit: u64,
    /// What the folder holds, read on first use.
    files: Option<HashMap<u64, File>>,
    /// Keys whose file was said to be corrupt, each said once.
    warned: HashSet<u64>,
    /// Whether a write that failed was said: once a session, as a folder
    /// that cannot be written to fails every write.
    write_said: bool,
}

impl DiskCache {
    /// The cache in `dir`, holding at most `limit` bytes; nothing is read
    /// or made until it is used.
    pub(super) fn new(dir: PathBuf, limit: u64) -> Self {
        Self {
            dir,
            limit,
            files: None,
            warned: HashSet::new(),
            write_said: false,
        }
    }

    /// The folder.
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file `key` is kept in.
    fn path(&self, key: u64) -> PathBuf {
        self.dir.join(format!("{key:016x}.png"))
    }

    /// Every picture in the folder, by key: its size and its modified time.
    fn files(&mut self) -> &mut HashMap<u64, File> {
        let dir = &self.dir;
        self.files.get_or_insert_with(|| {
            let mut files = HashMap::new();
            let Ok(entries) = std::fs::read_dir(dir) else {
                return files;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(key) = name
                    .to_str()
                    .and_then(|n| n.strip_suffix(".png"))
                    .filter(|hex| hex.len() == 16)
                    .and_then(|hex| u64::from_str_radix(hex, 16).ok())
                else {
                    continue;
                };
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                files.insert(
                    key,
                    File {
                        bytes: meta.len(),
                        shown: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    },
                );
            }
            files
        })
    }

    /// The picture kept under `key`, marked shown now — or why there is
    /// none.
    pub(super) fn read(&mut self, key: u64) -> Kept {
        if !self.files().contains_key(&key) {
            return Kept::Missing;
        }
        let path = self.path(key);
        let decoded = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())
            })
            .and_then(|picture| {
                let picture = picture.to_rgba8();
                if picture.dimensions() == (SIZE, SIZE) {
                    Ok(picture.into_raw())
                } else {
                    let (w, h) = picture.dimensions();
                    Err(format!("it is {w} × {h}, not {SIZE} × {SIZE}"))
                }
            });
        match decoded {
            Ok(rgba) => {
                let now = SystemTime::now();
                // Best effort: a picture whose time will not change is only
                // let go sooner.
                let _ = std::fs::File::options()
                    .write(true)
                    .open(&path)
                    .and_then(|file| file.set_modified(now));
                if let Some(file) = self.files().get_mut(&key) {
                    file.shown = now;
                }
                Kept::Picture(rgba)
            }
            Err(why) => {
                if self.warned.insert(key) {
                    log::warn!(
                        "the kept thumbnail {} does not read ({why}); it is drawn again",
                        path.display()
                    );
                }
                let _ = std::fs::remove_file(&path);
                self.files().remove(&key);
                Kept::Corrupt
            }
        }
    }

    /// Keeps `rgba` — straight-alpha sRGB, [`SIZE`] a side — under `key`,
    /// then lets go of the least recently shown until the folder is under
    /// its limit. A write that fails is said once a session: the picture
    /// is still shown, and drawn again next session.
    pub(super) fn write(&mut self, key: u64, rgba: &[u8]) {
        let path = self.path(key);
        let written = std::fs::create_dir_all(&self.dir)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                let mut png = Vec::new();
                image::write_buffer_with_format(
                    &mut std::io::Cursor::new(&mut png),
                    rgba,
                    SIZE,
                    SIZE,
                    image::ExtendedColorType::Rgba8,
                    image::ImageFormat::Png,
                )
                .map_err(|e| e.to_string())?;
                // Whole or not at all: a session ended mid-write leaves a
                // temporary file, never a cut-short picture under its key.
                let partial = path.with_extension("png.tmp");
                std::fs::write(&partial, &png)
                    .and_then(|()| std::fs::rename(&partial, &path))
                    .map_err(|e| e.to_string())?;
                Ok(png.len() as u64)
            });
        match written {
            Ok(bytes) => {
                let shown = SystemTime::now();
                self.files().insert(key, File { bytes, shown });
                self.trim();
            }
            Err(why) => {
                if !std::mem::replace(&mut self.write_said, true) {
                    log::warn!(
                        "thumbnails cannot be kept in {} ({why}); they are drawn again next session",
                        self.dir.display()
                    );
                }
            }
        }
    }

    /// Lets go of the least recently shown pictures until the folder holds
    /// at most its limit. Answers how many went.
    pub(super) fn trim(&mut self) -> usize {
        let limit = self.limit;
        let dir = self.dir.clone();
        let files = self.files();
        let mut total: u64 = files.values().map(|f| f.bytes).sum();
        if total <= limit {
            return 0;
        }
        let mut oldest: Vec<(SystemTime, u64)> =
            files.iter().map(|(&key, f)| (f.shown, key)).collect();
        oldest.sort();
        let mut gone = 0;
        for (_, key) in oldest {
            if total <= limit {
                break;
            }
            let path = dir.join(format!("{key:016x}.png"));
            if std::fs::remove_file(&path).is_ok() || !path.exists() {
                if let Some(file) = files.remove(&key) {
                    total -= file.bytes;
                    gone += 1;
                }
            }
        }
        gone
    }

    /// The bytes the folder's pictures take.
    #[cfg(test)]
    pub(super) fn bytes(&mut self) -> u64 {
        self.files().values().map(|f| f.bytes).sum()
    }
}

#[cfg(test)]
mod tests;
