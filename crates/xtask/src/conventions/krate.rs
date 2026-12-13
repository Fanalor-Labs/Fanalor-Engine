//! One workspace member as the rules read it: its folder, its manifest and
//! its Rust files, each read line by line and placed in the target it
//! belongs to — the library, a binary, the tests, an example or the build
//! script — by following the module tree from each target's root.

use std::collections::VecDeque;

use super::manifest::Manifest;
use super::modules::{candidates, declarations};
use super::source::{lines, Line};
use super::test_code::test_lines;

/// The target a file is compiled into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The library (`src/lib.rs` and its modules but [`CLI_MODULE`]).
    Library,
    /// A binary (`src/main.rs`, `src/bin/`, a `[[bin]]` and their modules,
    /// and the library's [`CLI_MODULE`]).
    Binary,
    /// Test code: `tests/`, `benches/`, `tests.rs`, `*_tests.rs`, and a
    /// module declared under `#[cfg(test)]`.
    Test,
    /// `examples/`.
    Example,
    /// `build.rs`.
    Build,
}

/// One Rust file of a member.
#[derive(Debug)]
pub struct RustFile {
    /// From the repository's root, with `/` separators.
    pub path: String,
    /// From the member's folder: `src/lib.rs`.
    pub local: String,
    /// Its lines, as the rules read them.
    pub lines: Vec<Line>,
    /// One flag per line: test code. All set in a test file.
    pub test: Vec<bool>,
    /// The target it belongs to.
    pub role: Role,
}

impl RustFile {
    /// Its file name: `lib.rs`.
    pub fn name(&self) -> &str {
        self.local.rsplit('/').next().unwrap_or(&self.local)
    }

    /// Whether it is the root of the library or a binary.
    pub fn is_crate_root(&self, krate: &Crate) -> bool {
        krate.roots().iter().any(|(root, _)| *root == self.local)
    }

    /// Its lines that are not test code, 0-based index and line.
    pub fn non_test(&self) -> impl Iterator<Item = (usize, &Line)> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.test[*index])
    }
}

/// A workspace member.
#[derive(Debug)]
pub struct Crate {
    /// Its folder from the repository's root: `crates/fanalor-core`.
    pub dir: String,
    /// `Cargo.toml`'s text.
    pub manifest_text: String,
    /// `Cargo.toml`, parsed.
    pub manifest: Manifest,
    /// Its Rust files, sorted by path.
    pub files: Vec<RustFile>,
}

/// The suffix that names a crate of test support (`fanalor-testkit`): code
/// only tests and benchmarks run, so it may print and unwrap as tests do.
pub const TEST_SUPPORT_SUFFIX: &str = "-testkit";

/// The module a library keeps its binaries' shared `main` in: the
/// command line, its usage and its run (`fanalor_server::cli`). Its code is
/// a binary's, though the library holds it.
pub const CLI_MODULE: &str = "cli";

impl Crate {
    /// The member at `dir` (from the repository's root), from its
    /// manifest's text and each Rust file's path from `dir` and text.
    pub fn new(
        dir: &str,
        manifest_text: String,
        sources: Vec<(String, String)>,
    ) -> Result<Self, String> {
        let manifest =
            Manifest::parse(&manifest_text).map_err(|e| format!("{dir}/Cargo.toml: {e}"))?;
        let mut krate = Self {
            dir: dir.to_owned(),
            manifest_text,
            manifest,
            files: Vec::new(),
        };
        let mut files: Vec<RustFile> = sources
            .into_iter()
            .map(|(local, text)| {
                let lines = lines(&text);
                RustFile {
                    path: format!("{dir}/{local}"),
                    test: vec![false; lines.len()],
                    lines,
                    role: Role::Test,
                    local,
                }
            })
            .collect();
        files.sort_by(|a, b| a.local.cmp(&b.local));
        let roles = krate.roles(&files);
        for (file, role) in files.iter_mut().zip(roles) {
            file.role = role;
            file.test = if role == Role::Test {
                vec![true; file.lines.len()]
            } else {
                test_lines(&file.lines)
            };
        }
        krate.files = files;
        Ok(krate)
    }

    /// Its folder's name: `fanalor-core`.
    pub fn folder(&self) -> &str {
        self.dir.rsplit('/').next().unwrap_or(&self.dir)
    }

    /// Whether it is test support, by [`TEST_SUPPORT_SUFFIX`].
    pub fn is_test_support(&self) -> bool {
        self.manifest.package.ends_with(TEST_SUPPORT_SUFFIX)
    }

    /// Whether it is an engine crate (under `crates/`), not a game.
    pub fn is_engine(&self) -> bool {
        self.dir.starts_with("crates/")
    }

    /// `Cargo.toml`, from the repository's root.
    pub fn manifest_path(&self) -> String {
        format!("{}/Cargo.toml", self.dir)
    }

    /// The library's and the binaries' root files, from its folder, that
    /// exist.
    fn roots(&self) -> Vec<(String, Role)> {
        self.roots_among(&self.files)
    }

    fn roots_among(&self, files: &[RustFile]) -> Vec<(String, Role)> {
        let exists = |local: &str| files.iter().any(|file| file.local == local);
        let mut roots = Vec::new();
        let lib = self.manifest.lib_path.as_deref().unwrap_or("src/lib.rs");
        if exists(lib) {
            roots.push((lib.to_owned(), Role::Library));
        }
        let bins = files
            .iter()
            .map(|file| file.local.as_str())
            .filter(|local| {
                *local == "src/main.rs"
                    || self.manifest.bin_paths.iter().any(|bin| bin == local)
                    || local.strip_prefix("src/bin/").is_some_and(|rest| {
                        !rest.contains('/')
                            || rest.split_once('/').map(|(_, f)| f) == Some("main.rs")
                    })
            });
        roots.extend(bins.map(|local| (local.to_owned(), Role::Binary)));
        roots
    }

    /// Each file's target: its folder's (`tests/`, `examples/`, …) or its
    /// name's (`tests.rs`, `*_tests.rs`), else the target whose root its
    /// module tree hangs from. A module declared in test code, or by a test
    /// file, is test code; the library root's `mod cli;` is a binary's; a
    /// file under `src/` no root reaches belongs to the library when there
    /// is one.
    fn roles(&self, files: &[RustFile]) -> Vec<Role> {
        let mut roles: Vec<Option<Role>> = files.iter().map(|file| placed(&file.local)).collect();
        let index = |local: &str| files.iter().position(|file| file.local == local);
        let roots = self.roots_among(files);
        let mut visited = vec![false; files.len()];
        let mut queue: VecDeque<(usize, bool)> = VecDeque::new();
        for (root, role) in &roots {
            if let Some(i) = index(root) {
                roles[i].get_or_insert(*role);
                visited[i] = true;
                queue.push_back((i, true));
            }
        }
        // Then every test file no root reached, so its own modules
        // (`<module>/tests/<topic>.rs`) are test code too.
        let mut tests = (0..files.len())
            .filter(|&i| roles[i] == Some(Role::Test))
            .collect::<Vec<_>>()
            .into_iter();
        loop {
            let next = match queue.pop_front() {
                Some(next) => next,
                None => match tests.by_ref().find(|&i| !visited[i]) {
                    Some(i) => {
                        visited[i] = true;
                        (i, false)
                    }
                    None => break,
                },
            };
            let (i, is_root) = next;
            let parent = &files[i];
            let parent_role = roles[i].unwrap_or(Role::Library);
            let test = test_lines(&parent.lines);
            for (line, name) in declarations(&parent.lines) {
                let Some(child) = candidates(&parent.local, is_root, &name)
                    .iter()
                    .find_map(|candidate| index(candidate))
                else {
                    continue;
                };
                if visited[child] {
                    continue;
                }
                visited[child] = true;
                let role = if test[line] || parent_role == Role::Test {
                    Role::Test
                } else if is_root && parent_role == Role::Library && name == CLI_MODULE {
                    Role::Binary
                } else {
                    parent_role
                };
                // A file its name or folder places keeps that place.
                roles[child].get_or_insert(role);
                queue.push_back((child, false));
            }
        }
        let unreached = if roots.iter().any(|(_, role)| *role == Role::Library) {
            Role::Library
        } else {
            Role::Binary
        };
        roles
            .into_iter()
            .map(|role| role.unwrap_or(unreached))
            .collect()
    }
}

/// The target a file's folder or name places it in, before any module tree
/// is followed.
fn placed(local: &str) -> Option<Role> {
    let name = local.rsplit('/').next().unwrap_or(local);
    if local.starts_with("tests/")
        || local.starts_with("benches/")
        || name == "tests.rs"
        || name.ends_with("_tests.rs")
    {
        Some(Role::Test)
    } else if local.starts_with("examples/") {
        Some(Role::Example)
    } else if local == "build.rs" {
        Some(Role::Build)
    } else {
        None
    }
}

#[cfg(test)]
pub mod fixture {
    //! Members built from text, for the rules' tests.

    use super::Crate;

    /// A manifest naming package `name` and nothing else.
    pub fn manifest(name: &str) -> String {
        format!("[package]\nname = \"{name}\"\n")
    }

    /// The member at `dir` with package `name` and `files` (path from the
    /// folder, text).
    pub fn krate(dir: &str, name: &str, files: &[(&str, &str)]) -> Crate {
        Crate::new(
            dir,
            manifest(name),
            files
                .iter()
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
        )
        .expect("a fixture crate")
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::krate;
    use super::*;

    fn role(krate: &Crate, local: &str) -> Role {
        krate
            .files
            .iter()
            .find(|file| file.local == local)
            .map(|file| file.role)
            .expect("the file")
    }

    #[test]
    fn each_file_takes_the_target_its_module_tree_hangs_from() {
        let member = krate(
            "crates/demo",
            "demo",
            &[
                (
                    "src/lib.rs",
                    "mod a;\n#[cfg(test)]\nmod fixture;\npub mod cli;\n",
                ),
                ("src/cli.rs", "mod usage;\n"),
                ("src/cli/usage.rs", ""),
                (
                    "src/a.rs",
                    "pub mod deep;\n#[cfg(test)]\nmod tests;\nmod panels;\n",
                ),
                ("src/a/deep.rs", ""),
                ("src/a/tests.rs", "mod topic;\n"),
                ("src/a/tests/topic.rs", ""),
                ("src/a/panels.rs", "mod cli;\n"),
                ("src/a/panels/cli.rs", ""),
                ("src/fixture.rs", "mod helper;\n"),
                ("src/fixture/helper.rs", ""),
                ("src/main.rs", "mod run;\n"),
                ("src/run.rs", ""),
                ("src/bin/tool.rs", ""),
                ("src/orphan.rs", ""),
                ("src/topic_tests.rs", "mod part;\n"),
                ("src/topic_tests/part.rs", ""),
                ("tests/it.rs", ""),
                ("examples/show.rs", ""),
                ("build.rs", ""),
            ],
        );
        for (local, expected) in [
            ("src/lib.rs", Role::Library),
            ("src/a.rs", Role::Library),
            ("src/a/deep.rs", Role::Library),
            ("src/a/tests.rs", Role::Test),
            ("src/a/tests/topic.rs", Role::Test),
            ("src/a/panels.rs", Role::Library),
            ("src/a/panels/cli.rs", Role::Library),
            ("src/fixture.rs", Role::Test),
            ("src/fixture/helper.rs", Role::Test),
            ("src/cli.rs", Role::Binary),
            ("src/cli/usage.rs", Role::Binary),
            ("src/main.rs", Role::Binary),
            ("src/run.rs", Role::Binary),
            ("src/bin/tool.rs", Role::Binary),
            ("src/orphan.rs", Role::Library),
            ("src/topic_tests.rs", Role::Test),
            ("src/topic_tests/part.rs", Role::Test),
            ("tests/it.rs", Role::Test),
            ("examples/show.rs", Role::Example),
            ("build.rs", Role::Build),
        ] {
            assert_eq!(role(&member, local), expected, "{local}");
        }
        let lib = &member.files[member
            .files
            .iter()
            .position(|f| f.local == "src/lib.rs")
            .expect("lib.rs")];
        assert_eq!(lib.test, [false, true, true, false]);
        assert!(lib.is_crate_root(&member));
    }

    #[test]
    fn a_binary_only_members_modules_are_its_and_a_test_kit_is_named_so() {
        let tool = krate(
            "crates/tool",
            "tool",
            &[("src/main.rs", ""), ("src/x.rs", "")],
        );
        assert_eq!(role(&tool, "src/x.rs"), Role::Binary);
        let kit = krate("crates/demo-testkit", "demo-testkit", &[("src/lib.rs", "")]);
        assert_eq!(role(&kit, "src/lib.rs"), Role::Library);
        assert!(kit.is_test_support() && !tool.is_test_support());
    }
}
