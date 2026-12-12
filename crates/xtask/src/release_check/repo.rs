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

    /// Whether `path` is a folder.
    pub fn is_dir(&self, path: &str) -> bool {
        self.path(path).is_dir()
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

    /// The names of the folders directly in folder `dir`, sorted, hidden
    /// ones (a leading `.`) left out; none when it is not a folder.
    pub fn dirs_in(&self, dir: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.path(dir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        names
    }

    /// The files `pattern` names, sorted: a path any part of which may hold
    /// `*` (any run of characters), as `website/*/*.html` for every
    /// language's pages; a path with none names itself, when it is a file.
    pub fn glob(&self, pattern: &str) -> Vec<String> {
        let mut found = self.matching(pattern, false);
        found.sort();
        found
    }

    /// The folders `pattern` names, sorted, as [`glob`](Self::glob) does
    /// files: `crates/*` for every member of a workspace.
    pub fn glob_dirs(&self, pattern: &str) -> Vec<String> {
        let mut found = self.matching(pattern, true);
        found.sort();
        found
    }

    fn matching(&self, pattern: &str, dirs: bool) -> Vec<String> {
        let mut bases = vec![String::new()];
        let parts: Vec<&str> = pattern.split('/').collect();
        for (index, part) in parts.iter().enumerate() {
            let last = index + 1 == parts.len();
            let mut next = Vec::new();
            for base in &bases {
                if !part.contains('*') {
                    next.push(join(base, part));
                    continue;
                }
                let listed = if dirs || !last {
                    self.dirs_in(if base.is_empty() { "." } else { base })
                } else {
                    self.files_in(if base.is_empty() { "." } else { base })
                };
                next.extend(
                    listed
                        .into_iter()
                        .filter(|name| wildcard(part, name))
                        .map(|name| join(base, &name)),
                );
            }
            bases = next;
        }
        bases
            .into_iter()
            .filter(|path| {
                let path = self.path(path);
                if dirs {
                    path.is_dir()
                } else {
                    path.is_file()
                }
            })
            .collect()
    }
}

/// The folder `path` is in: `docs/superpowers` for
/// `docs/superpowers/STATUS.md`, `.` at the root.
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(dir, _)| dir)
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
            repo.glob("site/*/*.html"),
            ["site/es/a.html"],
            "every language"
        );
        assert_eq!(repo.glob_dirs("site/*"), ["site/es"]);
        assert_eq!(
            repo.read("site/a.html").expect("read"),
            "x",
            "the BOM dropped"
        );
    }
}
