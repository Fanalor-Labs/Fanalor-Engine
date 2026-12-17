//! What each file a thumbnail is keyed over holds, as one number: read
//! through a fixed buffer, a large file by its length and time instead,
//! and each file once a session until it changes.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use fanalor_assets::AssetPath;

/// The largest file summed by its bytes. A larger one — a long recording,
/// a huge model — is summed by its length and modified time: a change
/// still changes the key, reading it whole each session does not happen.
pub(super) const READ_LIMIT: u64 = 16 * 1024 * 1024;

/// The buffer a file is read through.
const BUFFER: usize = 64 * 1024;

/// The sum of a file that is not there, or is not a regular file — a
/// folder, a device, a pipe — which is never read.
pub(super) const ABSENT: u64 = 0;

/// One file's sum, and what it was taken at.
#[derive(Debug, Clone, Copy)]
struct Summed {
    len: u64,
    modified: SystemTime,
    sum: u64,
}

/// Every file summed this session, by path: a file a hundred thumbnails
/// share (a font, a texture atlas) is read once.
#[derive(Debug, Default)]
pub(super) struct FileSums {
    known: HashMap<AssetPath, Summed>,
}

impl FileSums {
    /// `file`'s sum under `root`, and how many bytes were read for it:
    /// none when it is known at its length and time, past
    /// [`READ_LIMIT`], or not a regular file ([`ABSENT`]).
    pub(super) fn of(&mut self, root: &Path, file: &AssetPath) -> (u64, u64) {
        let full = root.join(file.as_str());
        // Followed through links: a link to a device is no file.
        let Some(meta) = std::fs::metadata(&full).ok().filter(|m| m.is_file()) else {
            self.known.remove(file);
            return (ABSENT, 0);
        };
        let (len, modified) = (meta.len(), meta.modified().unwrap_or(UNIX_EPOCH));
        if let Some(known) = self.known.get(file) {
            if known.len == len && known.modified == modified {
                return (known.sum, 0);
            }
        }
        let (sum, read) = if len > READ_LIMIT {
            let nanos = modified
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            let mut words = Words::new();
            words.write(&len.to_le_bytes());
            words.write(&nanos.to_le_bytes());
            (words.finish(), 0)
        } else {
            match read_sum(&full, len) {
                Some(summed) => summed,
                None => {
                    self.known.remove(file);
                    return (ABSENT, 0);
                }
            }
        };
        // Never ABSENT for a file that is there.
        let sum = sum.max(1);
        self.known
            .insert(file.clone(), Summed { len, modified, sum });
        (sum, read)
    }

    /// Forgets `file`'s sum: it changed (a hot reload), and is read again.
    pub(super) fn forget(&mut self, file: &AssetPath) {
        self.known.remove(file);
    }
}

/// The sum of the file at `path`, read through [`BUFFER`] and at most
/// `len` bytes of it (what its metadata said), and the bytes read.
fn read_sum(path: &Path, len: u64) -> Option<(u64, u64)> {
    let file = std::fs::File::open(path).ok()?;
    let mut limited = file.take(len);
    let mut buffer = vec![0u8; BUFFER];
    let mut words = Words::new();
    let mut read = 0u64;
    loop {
        let n = match limited.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        words.write(&buffer[..n]);
        read += n as u64;
    }
    words.write(&read.to_le_bytes());
    Some((words.finish(), read))
}

/// A hash eight bytes at a time — a multiply, a rotate and an xor a word,
/// several times FNV-1a's speed, the same number on every machine and
/// build. Not a defence against a crafted collision: a collision shows an
/// older picture, nothing worse.
#[derive(Debug)]
struct Words {
    hash: u64,
    tail: [u8; 8],
    held: usize,
}

impl Words {
    const SEED: u64 = 0x243f_6a88_85a3_08d3;
    const MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;

    fn new() -> Self {
        Self {
            hash: Self::SEED,
            tail: [0; 8],
            held: 0,
        }
    }

    fn word(&mut self, word: u64) {
        self.hash = (self.hash ^ word)
            .wrapping_mul(Self::MULTIPLIER)
            .rotate_left(29);
    }

    fn write(&mut self, mut bytes: &[u8]) {
        if self.held > 0 {
            let take = (8 - self.held).min(bytes.len());
            self.tail[self.held..self.held + take].copy_from_slice(&bytes[..take]);
            self.held += take;
            bytes = &bytes[take..];
            if self.held < 8 {
                return;
            }
            self.word(u64::from_le_bytes(self.tail));
            self.held = 0;
        }
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.word(u64::from_le_bytes(*word));
        }
        self.tail[..rest.len()].copy_from_slice(rest);
        self.held = rest.len();
    }

    fn finish(mut self) -> u64 {
        if self.held > 0 {
            self.tail[self.held..].fill(0);
            self.word(u64::from_le_bytes(self.tail) ^ ((self.held as u64) << 56));
        }
        // A last mix, so the final words reach every bit.
        let mut h = self.hash;
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        h
    }
}

#[cfg(test)]
mod tests;
