//! The workspace's version in the root manifest, and every workspace
//! member in `Cargo.lock` at it.

mod members;

use toml_edit::{DocumentMut, Item};

use super::finding::{At, Finding, Section};
use super::repo::Repo;
use crate::version::Version;

/// The root manifest and the lockfile, from the root.
const MANIFEST: &str = "Cargo.toml";
const LOCK: &str = "Cargo.lock";

/// What the root manifest's `[workspace.package]` says of every member.
pub struct WorkspacePackage {
    /// `version`.
    pub version: Version,
    /// `repository`, without a trailing `/`.
    pub repository: String,
    /// The line `version` is on.
    pub line: usize,
}

/// `[workspace.package]`'s version and repository.
pub fn workspace_package(repo: &Repo) -> Result<WorkspacePackage, String> {
    let text = repo.read(MANIFEST)?;
    let document: DocumentMut = text
        .parse()
        .map_err(|error| format!("{MANIFEST}: {error}"))?;
    let package = document
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .ok_or(format!("{MANIFEST} has no [workspace.package]"))?;
    let field = |name: &str| {
        package
            .get(name)
            .and_then(Item::as_str)
            .ok_or(format!("{MANIFEST}'s [workspace.package] has no `{name}`"))
    };
    let version = Version::release(field("version")?)
        .map_err(|error| format!("{MANIFEST}'s workspace version: {error}"))?;
    let repository = field("repository")?.trim_end_matches('/').to_owned();
    Ok(WorkspacePackage {
        version,
        repository,
        line: line_of_version(&text),
    })
}

/// The line `version = …` is on under `[workspace.package]`, or 0.
fn line_of_version(manifest: &str) -> usize {
    let mut inside = false;
    for (index, line) in manifest.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[workspace.package]";
        } else if inside && line.starts_with("version") {
            return index + 1;
        }
    }
    0
}

/// A `[[package]]` of the lockfile with no `source`: a workspace member.
#[derive(Debug, PartialEq)]
pub struct LockedMember {
    /// Its name.
    pub name: String,
    /// Its version as written.
    pub version: String,
    /// The line its version is on.
    pub line: usize,
}

/// The lockfile's workspace members, in its order. Read line by line,
/// as cargo writes it, to say where each one's version is.
pub fn locked_members(lock: &str) -> Vec<LockedMember> {
    let mut members = Vec::new();
    let mut current: Option<(String, String, usize, bool)> = None;
    let mut finish = |entry: Option<(String, String, usize, bool)>| {
        if let Some((name, version, line, false)) = entry {
            members.push(LockedMember {
                name,
                version,
                line,
            });
        }
    };
    for (index, line) in lock.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('[') {
            finish(current.take());
            if line == "[[package]]" {
                current = Some((String::new(), String::new(), 0, false));
            }
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_owned();
        match key.trim() {
            "name" => entry.0 = value,
            "version" => (entry.1, entry.2) = (value, index + 1),
            "source" => entry.3 = true,
            _ => {}
        }
    }
    finish(current.take());
    members
}

/// The workspace's version is the release, and so is every member's in
/// the lockfile.
pub fn check(repo: &Repo, release: &Version) -> Vec<Finding> {
    let mut findings = Vec::new();
    match workspace_package(repo) {
        Ok(package) if package.version == *release => findings.push(Finding::pass(
            Section::Version,
            Some(At::line(MANIFEST, package.line)),
            format!("the workspace's version is {release}"),
        )),
        Ok(package) => findings.push(Finding::fail(
            Section::Version,
            Some(At::line(MANIFEST, package.line)),
            format!(
                "the workspace's version is {}, not {release}",
                package.version
            ),
        )),
        Err(error) => findings.push(Finding::fail(Section::Version, None, error)),
    }
    let lock = match repo.read(LOCK) {
        Ok(lock) => lock,
        Err(error) => {
            findings.push(Finding::fail(Section::Version, None, error));
            return findings;
        }
    };
    let names = match members::names(repo, MANIFEST) {
        Ok(names) => names,
        Err(error) => {
            findings.push(Finding::fail(Section::Version, None, error));
            return findings;
        }
    };
    // Only the members: a path dependency outside the workspace (a
    // patched crate) has no source either, and keeps its own version.
    let locked: Vec<LockedMember> = locked_members(&lock)
        .into_iter()
        .filter(|entry| names.contains(&entry.name))
        .collect();
    let mut wrong = 0;
    for name in names
        .iter()
        .filter(|name| !locked.iter().any(|e| &e.name == *name))
    {
        wrong += 1;
        findings.push(Finding::fail(
            Section::Version,
            Some(At::file(LOCK)),
            format!("member {name} is not in the lockfile: run `cargo update --workspace`"),
        ));
    }
    for member in &locked {
        if member.version != release.to_string() {
            wrong += 1;
            findings.push(Finding::fail(
                Section::Version,
                Some(At::line(LOCK, member.line)),
                format!(
                    "{} is locked at {}, not {release}",
                    member.name, member.version
                ),
            ));
        }
    }
    if names.is_empty() {
        findings.push(Finding::fail(
            Section::Version,
            Some(At::file(MANIFEST)),
            "no workspace member found from [workspace] members",
        ));
    } else if wrong == 0 {
        findings.push(Finding::pass(
            Section::Version,
            Some(At::file(LOCK)),
            format!(
                "all {} workspace members are locked at {release}",
                locked.len()
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK_TEXT: &str = "\
version = 4

[[package]]
name = \"anyhow\"
version = \"1.0.0\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"

[[package]]
name = \"fanalor-core\"
version = \"0.5.1\"
dependencies = [
 \"anyhow\",
]

[[package]]
name = \"xtask\"
version = \"0.5.0\"

[[package]]
name = \"patched\"
version = \"2.0.0\"
";

    fn repo_with(manifest: &str, lock: &str) -> fanalor_testkit::Scratch {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-version");
        std::fs::write(scratch.join(MANIFEST), manifest).expect("manifest");
        std::fs::write(scratch.join(LOCK), lock).expect("lock");
        for (dir, name) in [("crates/core", "fanalor-core"), ("crates/xtask", "xtask")] {
            std::fs::create_dir_all(scratch.join(dir)).expect("dir");
            std::fs::write(
                scratch.join(dir).join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\n"),
            )
            .expect("member");
        }
        scratch
    }

    const MANIFEST_TEXT: &str =
        "\u{feff}[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\n\
        version = \"0.5.1\"\nrepository = \"https://example.com/engine/\"\n";

    #[test]
    fn the_lock_s_members_are_its_packages_without_a_source() {
        let members = locked_members(LOCK_TEXT);
        let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["fanalor-core", "xtask", "patched"]);
        assert_eq!(members[1].line, 17);
    }

    #[test]
    fn a_member_locked_at_another_version_fails_at_its_line() {
        let scratch = repo_with(MANIFEST_TEXT, LOCK_TEXT);
        let repo = Repo::new(&scratch);
        let package = workspace_package(&repo).expect("reads past the BOM");
        assert_eq!(package.repository, "https://example.com/engine");
        assert_eq!(package.line, 5);
        let found = check(&repo, &Version::parse("0.5.1").expect("v"));
        let failed: Vec<&Finding> = found.iter().filter(|f| !f.pass).collect();
        assert_eq!(failed.len(), 1, "patched is no member: {found:#?}");
        assert_eq!(failed[0].at, Some(At::line(LOCK, 17)));
    }

    #[test]
    fn a_bumped_workspace_passes_and_another_version_fails() {
        let scratch = repo_with(MANIFEST_TEXT, &LOCK_TEXT.replace("0.5.0", "0.5.1"));
        let repo = Repo::new(&scratch);
        let found = check(&repo, &Version::parse("0.5.1").expect("v"));
        assert!(found.iter().all(|f| f.pass), "{found:#?}");
        let found = check(&repo, &Version::parse("0.6.0").expect("v"));
        assert_eq!(found.iter().filter(|f| !f.pass).count(), 3, "{found:#?}");
    }

    #[test]
    fn a_workspace_version_that_is_not_x_y_z_is_refused() {
        for bad in ["0.5", "05.1.0", "0.5.1.0"] {
            let manifest = MANIFEST_TEXT.replace("\"0.5.1\"", &format!("\"{bad}\""));
            let scratch = repo_with(&manifest, LOCK_TEXT);
            let error = workspace_package(&Repo::new(&scratch))
                .err()
                .expect("refused");
            assert!(error.contains("workspace version"), "{bad}: {error}");
        }
    }

    #[test]
    fn a_member_missing_from_the_lock_fails_and_so_do_no_members() {
        let lock = LOCK_TEXT.replace("name = \"xtask\"", "name = \"renamed\"");
        let scratch = repo_with(MANIFEST_TEXT, &lock);
        let found = check(&Repo::new(&scratch), &Version::parse("0.5.1").expect("v"));
        assert!(found
            .iter()
            .any(|f| !f.pass && f.message.starts_with("member xtask")));
        let manifest = MANIFEST_TEXT.replace("[\"crates/*\"]", "[]");
        let scratch = repo_with(&manifest, LOCK_TEXT);
        let found = check(&Repo::new(&scratch), &Version::parse("0.5.1").expect("v"));
        assert!(found
            .iter()
            .any(|f| !f.pass && f.message.starts_with("no workspace member")));
    }
}
