//! The repository being checked: its files read as text by their path from
//! the root, and a folder's files matched by a `*` pattern.

use std::path::{Path, PathBuf};

/// A repository's root. Every path in and out is relative to it, with `/`
/// separators, as a finding prints it.
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// The repository at `root`.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// The root on disk.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `path` on disk.
    pub fn path(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// Whether `path` is a file.
    pub fn is_file(&self, path: &str) -> bool {
        self.path(path).is_file()
    }

    /// `path`'s text, a leading byte-order mark dropped (the root manifest
    /// has one).
    pub fn read(&self, path: &str) -> Result<String, String> {
        let text = std::fs::read_to_string(self.path(path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
    }

    /// The names of the files directly in folder `dir`, sorted; none when it
    /// is not a folder.
    pub fn files_in(&self, dir: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.path(dir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect();
        names.sort();
        names
    }

    /// The files `pattern` names, sorted: a path whose last part may hold
    /// `*` (any run of characters), as `website/es/*.html`; a path with
    /// none names itself, when it is a file.
    pub fn glob(&self, pattern: &str) -> Vec<String> {
        let (dir, name) = match pattern.rsplit_once('/') {
            Some((dir, name)) => (dir, name),
            None => ("", pattern),
        };
        if !name.contains('*') {
            return if self.is_file(pattern) {
                vec![pattern.to_owned()]
            } else {
                Vec::new()
            };
        }
        self.files_in(if dir.is_empty() { "." } else { dir })
            .into_iter()
            .filter(|file| wildcard(name, file))
            .map(|file| join(dir, &file))
            .collect()
    }
}

/// `dir/name`, or `name` at the root.
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// Whether `text` matches `pattern`, where `*` is any run of characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, rest)) => {
            let Some(text) = text.strip_prefix(head) else {
                return false;
            };
            (0..=text.len())
                .filter(|&at| text.is_char_boundary(at))
                .any(|at| wildcard(rest, &text[at..]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_is_any_run_of_characters() {
        assert!(wildcard("*.html", "index.html"));
        assert!(wildcard("*.html", ".html"));
        assert!(!wildcard("*.html", "index.htm"));
        assert!(wildcard("0.5*-*.md", "0.5.1-debt.md"));
        assert!(!wildcard("0.5-*.md", "0.5.1-debt.md"));
    }

    #[test]
    fn a_pattern_lists_one_folder_s_files() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-glob");
        std::fs::create_dir_all(scratch.join("site/es")).expect("dirs");
        for file in ["site/a.html", "site/b.html", "site/c.css", "site/es/a.html"] {
            std::fs::write(scratch.join(file), "\u{feff}x").expect("file");
        }
        let repo = Repo::new(&scratch);
        assert_eq!(repo.glob("site/*.html"), ["site/a.html", "site/b.html"]);
        assert_eq!(repo.glob("site/es/*.html"), ["site/es/a.html"]);
        assert_eq!(repo.glob("site/c.css"), ["site/c.css"]);
        assert!(repo.glob("site/d.css").is_empty());
        assert!(repo.glob("nowhere/*.html").is_empty());
        assert_eq!(
            repo.read("site/a.html").expect("read"),
            "x",
            "the BOM dropped"
        );
    }
}
