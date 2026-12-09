//! What a failed GPU test leaves to look at: its pictures as PNGs, the
//! adapter that drew them and what was logged, in one folder per test
//! under [`artifacts_root`] — the folder CI uploads when a job fails
//! (stage 164).
//!
//! A test keeps its pictures and its adapter as it goes and writes them
//! only when it fails; writing never panics, since it runs while the
//! failure unwinds, and what could not be written is said in the report.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use fanalor_render::wgpu;

/// The environment variable naming the folder failed tests write into;
/// see [`artifacts_root`].
pub const ARTIFACTS_VAR: &str = "FANALOR_TEST_ARTIFACTS";

/// The report's file in a test's folder, beside its pictures.
pub const REPORT_FILE: &str = "report.txt";

/// The folder failed tests write into: [`ARTIFACTS_VAR`] when set, else
/// `test-artifacts/` in the cargo target folder the test binary was built
/// in (the nearest folder above it holding cargo's `CACHEDIR.TAG`, which
/// finds it whatever layout cargo builds in), else in the system temp dir.
pub fn artifacts_root() -> PathBuf {
    if let Some(root) = std::env::var_os(ARTIFACTS_VAR).filter(|root| !root.is_empty()) {
        return PathBuf::from(root);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.ancestors()
                .find(|dir| dir.join("CACHEDIR.TAG").is_file())
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(std::env::temp_dir)
        .join("test-artifacts")
}

/// The line a report names its adapter with, starting `adapter: `: the
/// adapter's name, backend and type, and its driver with the driver's own
/// version string — for lavapipe, Mesa's version and its LLVM's.
pub fn adapter_line(info: &wgpu::AdapterInfo) -> String {
    format!(
        "adapter: {} ({:?}, {:?}); driver: {} ({})",
        info.name, info.backend, info.device_type, info.driver, info.driver_info
    )
}

/// One picture kept: tightly packed RGBA, top row first.
#[derive(Debug, Clone)]
struct Picture {
    name: String,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Picture {
    /// Why the bytes cannot be this picture, if they cannot: a size of no
    /// pixels, or not four bytes for each of its pixels.
    fn misfit(&self) -> Option<String> {
        let expected = u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .and_then(|pixels| pixels.checked_mul(4));
        match expected {
            Some(0) => Some(format!(
                "a {}×{} picture has no pixels",
                self.width, self.height
            )),
            Some(bytes) if bytes == self.rgba.len() as u64 => None,
            _ => Some(format!(
                "{} bytes for {}×{} RGBA",
                self.rgba.len(),
                self.width,
                self.height
            )),
        }
    }
}

/// What a GPU test has seen so far, to write if it fails.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    adapter: Option<String>,
    pictures: Vec<Picture>,
}

/// What [`Evidence::write`] did: the report's text (also in
/// [`REPORT_FILE`]) and every file it wrote.
#[derive(Debug, Clone)]
pub struct Report {
    /// The adapter line, the files written or why one was not, then the
    /// log lines given.
    pub text: String,
    /// The files written, pictures first, the report last.
    pub written: Vec<PathBuf>,
}

impl Evidence {
    /// Nothing seen yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The adapter the pictures were drawn with.
    pub fn set_adapter(&mut self, info: &wgpu::AdapterInfo) {
        self.adapter = Some(adapter_line(info));
    }

    /// Keeps a picture, `width` by `height` RGBA bytes, as `name` — in
    /// place of an earlier one of that name.
    pub fn keep(&mut self, name: &str, width: u32, height: u32, rgba: &[u8]) {
        let picture = Picture {
            name: file_stem(name),
            width,
            height,
            rgba: rgba.to_vec(),
        };
        match self.pictures.iter_mut().find(|p| p.name == picture.name) {
            Some(kept) => *kept = picture,
            None => self.pictures.push(picture),
        }
    }

    /// How many pictures are kept.
    pub fn pictures(&self) -> usize {
        self.pictures.len()
    }

    /// Writes every picture as `<name>.png` into `folder` — emptied first,
    /// so it holds this failure's files only — and [`REPORT_FILE`] beside
    /// them: the adapter line, what was written, then `logs`. Never
    /// panics; a file that would not write, or a picture whose bytes are
    /// not its size, is a line of the report.
    pub fn write(&self, folder: &Path, logs: &[String]) -> Report {
        let mut text = String::new();
        let mut written = Vec::new();
        let adapter = self
            .adapter
            .as_deref()
            .unwrap_or("adapter: none (no device was made)");
        let _ = writeln!(text, "{adapter}");
        // An earlier failure's files would read as this one's.
        let _ = std::fs::remove_dir_all(folder);
        if let Err(e) = std::fs::create_dir_all(folder) {
            let _ = writeln!(text, "could not make {}: {e}", folder.display());
        }
        for picture in &self.pictures {
            let path = folder.join(format!("{}.png", picture.name));
            // `image`'s encoder asserts the length: a picture that is not
            // its size would abort the unwinding test, so it is said instead.
            if let Some(why) = picture.misfit() {
                let _ = writeln!(text, "picture {} not written: {why}", path.display());
                continue;
            }
            match image::save_buffer(
                &path,
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            ) {
                Ok(()) => {
                    let _ = writeln!(text, "picture: {}", path.display());
                    written.push(path);
                }
                Err(e) => {
                    let _ = writeln!(text, "picture {} not written: {e}", path.display());
                }
            }
        }
        let _ = writeln!(text, "log ({} lines):", logs.len());
        for line in logs {
            let _ = writeln!(text, "  {line}");
        }
        let report = folder.join(REPORT_FILE);
        match std::fs::write(&report, &text) {
            Ok(()) => written.push(report),
            Err(e) => {
                let _ = writeln!(text, "{} not written: {e}", report.display());
            }
        }
        Report { text, written }
    }
}

/// `name` as a file name: anything but ASCII letters, digits, `-` and `_`
/// becomes `_`, so a picture cannot be written outside its folder.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if stem.is_empty() {
        "picture".to_owned()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lavapipe() -> wgpu::AdapterInfo {
        let mut info = wgpu::AdapterInfo::new(wgpu::DeviceType::Cpu, wgpu::Backend::Vulkan);
        info.name = "llvmpipe (LLVM 21.1.8, 256 bits)".to_owned();
        info.driver = "llvmpipe".to_owned();
        info.driver_info = "Mesa 26.2.4 (LLVM 21.1.8)".to_owned();
        info
    }

    #[test]
    fn a_failure_writes_each_picture_and_names_its_adapter() {
        let root = crate::scratch_root();
        let folder = root.join("a-test");
        let mut evidence = Evidence::new();
        evidence.set_adapter(&lavapipe());
        evidence.keep("first", 2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]);
        evidence.keep("later", 1, 2, &[0, 0, 255, 255, 9, 9, 9, 255]);
        // A second picture under a name kept replaces the first.
        evidence.keep("later", 1, 1, &[1, 2, 3, 255]);
        assert_eq!(evidence.pictures(), 2);

        let report = evidence.write(&folder, &["[WARN wgpu_hal] a line".to_owned()]);
        let pngs: Vec<_> = report
            .written
            .iter()
            .filter(|path| path.extension().is_some_and(|e| e == "png"))
            .collect();
        assert_eq!(pngs.len(), 2, "{}", report.text);
        let later = image::open(folder.join("later.png")).expect("written");
        assert_eq!((later.width(), later.height()), (1, 1));
        assert_eq!(later.to_rgba8().as_raw(), &[1, 2, 3, 255]);
        let adapters = report
            .text
            .lines()
            .filter(|line| line.starts_with("adapter: "))
            .count();
        assert_eq!(adapters, 1, "{}", report.text);
        assert!(report.text.contains("Mesa 26.2.4 (LLVM 21.1.8)"));
        assert!(report
            .text
            .contains("log (1 lines):\n  [WARN wgpu_hal] a line"));
        let on_disk = std::fs::read_to_string(folder.join(REPORT_FILE)).expect("written");
        assert_eq!(on_disk, report.text);
    }

    #[test]
    fn a_picture_that_is_not_its_size_is_said_not_written() {
        let root = crate::scratch_root();
        let folder = root.join("short");
        let mut evidence = Evidence::new();
        evidence.keep("short", 2, 2, &[0; 15]);
        evidence.keep("empty", 0, 3, &[]);
        evidence.keep("huge", u32::MAX, u32::MAX, &[0; 4]);
        evidence.keep("fine", 1, 1, &[0, 0, 0, 255]);
        let report = evidence.write(&folder, &[]);
        assert!(
            report
                .text
                .contains("short.png not written: 15 bytes for 2×2 RGBA"),
            "{}",
            report.text
        );
        assert!(
            report.text.contains("empty.png not written"),
            "{}",
            report.text
        );
        assert!(
            report.text.contains("huge.png not written"),
            "{}",
            report.text
        );
        let pngs = report
            .written
            .iter()
            .filter(|path| path.extension().is_some_and(|e| e == "png"))
            .count();
        assert_eq!(pngs, 1, "{}", report.text);
    }

    #[test]
    fn a_rewrite_leaves_no_earlier_failure_behind() {
        let root = crate::scratch_root();
        let folder = root.join("again");
        let mut evidence = Evidence::new();
        evidence.keep("old", 1, 1, &[0, 0, 0, 255]);
        evidence.write(&folder, &[]);
        let mut evidence = Evidence::new();
        evidence.keep("new", 1, 1, &[0, 0, 0, 255]);
        let report = evidence.write(&folder, &[]);
        assert!(!folder.join("old.png").exists());
        assert!(folder.join("new.png").exists());
        assert!(report.text.starts_with("adapter: none"), "{}", report.text);
    }

    #[test]
    fn the_default_folder_is_in_the_target_folder() {
        if std::env::var_os(ARTIFACTS_VAR).is_some() {
            return;
        }
        let root = artifacts_root();
        assert!(root.ends_with("test-artifacts"), "{}", root.display());
        let parent = root.parent().expect("a folder above it");
        assert!(
            parent.join("CACHEDIR.TAG").is_file(),
            "{} is not a cargo target folder",
            parent.display()
        );
    }

    #[test]
    fn a_picture_name_cannot_leave_its_folder() {
        assert_eq!(file_stem("../../etc/x"), "______etc_x");
        assert_eq!(file_stem(""), "picture");
        assert_eq!(file_stem("first-frame_2"), "first-frame_2");
    }
}
