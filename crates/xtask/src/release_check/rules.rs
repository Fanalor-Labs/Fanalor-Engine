//! The release check's data: which files hold the current release, which
//! keep history, which stages have no decision. Read from
//! `docs/release-check.ron`, so a release changes the data, not the code.

use serde::Deserialize;

use super::finding::Section;
use super::repo::Repo;

/// Where the rules live, from the repository's root.
pub const RULES_FILE: &str = "docs/release-check.ron";

/// Everything the check reads that a release may change.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// The changelog, Keep a Changelog's shape.
    pub changelog: String,
    /// A tag's prefix: `v` makes `v0.5.1`.
    pub tag_prefix: String,
    /// How a changelog entry that breaks an API starts.
    pub breaking_marker: String,
    /// Any of these in a patch release's introduction says it breaks APIs.
    pub breaking_notice: Vec<String>,
    /// The spots that name the current release.
    pub spots: Vec<Spot>,
    /// Where the previous release may not be named, and where it may.
    pub stale: Stale,
    /// Folders whose pages are one site in two languages.
    pub mirrors: Vec<Mirror>,
    /// A script that checks the site, run with Python.
    pub site_script: Option<Script>,
    /// The README: its roadmap paragraph and stage rows.
    pub readme: String,
    /// The working file that says where the work stands.
    pub status: String,
    /// The folders of the working files — specs, plans — whose release's
    /// are deleted once it ships.
    pub working: Vec<String>,
    /// The decisions' folder.
    pub decisions: String,
    /// The file whose index lists every decision.
    pub index: String,
    /// Stages done without a decision of their own (small fixes said in
    /// their row; a release stage).
    pub stages_without_decision: Vec<String>,
}

/// A place that names a release: `text` with `{version}` where the version
/// goes, in every file `files` names but `except`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// Where it is reported.
    pub section: Section,
    /// What it is, for the report: "footer".
    pub name: String,
    /// Paths, any part of each may hold `*`.
    pub files: Vec<String>,
    /// Paths `files` matches that do not hold it.
    #[serde(default)]
    pub except: Vec<String>,
    /// The text around the version, `{version}` once in it, on one line.
    pub text: String,
    /// What each file's occurrences must name.
    pub names: Names,
}

impl Spot {
    /// The text before and after `{version}`.
    pub fn split(&self) -> Result<(&str, &str), String> {
        around_version(&format!("spot {}", self.name), &self.text)
    }

    /// The files it is checked in, sorted.
    pub fn paths(&self, repo: &Repo) -> Vec<String> {
        let mut paths: Vec<String> = self
            .files
            .iter()
            .flat_map(|pattern| repo.glob(pattern))
            .filter(|path| !self.except.contains(path))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

/// Where a spot's version goes in its text.
pub const VERSION: &str = "{version}";

/// What a spot's occurrences must name, each file holding at least one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Names {
    /// Every occurrence the release itself: a footer, a "current release".
    Release,
    /// Every occurrence the release's minor line or the release: "What you
    /// get in 0.5", a share card's `v0.5` image, "0.5.x" supported.
    Series,
    /// The release among others: a changelog page's entries.
    Listed,
}

/// Every older release's version is stale in `files` but the
/// `historical` pages and the `allowed` places.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stale {
    /// Paths, any part of each may hold `*`.
    pub files: Vec<String>,
    /// Pages whose subject is history (changelog, roadmap): older versions
    /// are their content. Paths, any part of each may hold `*`.
    pub historical: Vec<String>,
    /// Places in the other pages where a version-shaped token is not the
    /// current release's: CSS, a card listing past releases, a library's
    /// version.
    #[serde(default)]
    pub allowed: Vec<Allowed>,
}

/// A place the stale scan leaves alone.
#[derive(Debug, Deserialize)]
pub enum Allowed {
    /// Everything from `from` to the next `to`, across lines: a `<style>`
    /// block, a card listing past releases.
    Passage {
        /// Paths, any part of each may hold `*`.
        files: Vec<String>,
        /// Where it starts.
        from: String,
        /// Where it ends, after `from`; the file's end when not found.
        to: String,
    },
    /// The version in `text`, around `{version}` as a spot's is: a
    /// library's, `symphonia {version}`.
    Mention {
        /// Paths, any part of each may hold `*`.
        files: Vec<String>,
        /// The text around the version.
        text: String,
    },
}

impl Allowed {
    /// The files it applies in.
    pub fn files(&self) -> &[String] {
        match self {
            Allowed::Passage { files, .. } | Allowed::Mention { files, .. } => files,
        }
    }
}

/// `text`'s words before and after its one `{version}`; `name` says whose
/// in an error. Text before it is needed, or a version would be found
/// inside a longer number (`0.5.1` in `10.5.1`).
pub fn around_version<'a>(name: &str, text: &'a str) -> Result<(&'a str, &'a str), String> {
    let (before, after) = text
        .split_once(VERSION)
        .ok_or_else(|| format!("`{name}`: its text has no {VERSION}"))?;
    if after.contains(VERSION) || before.is_empty() {
        return Err(format!(
            "`{name}`: its text needs {VERSION} once, with words before it"
        ));
    }
    Ok((before, after))
}

/// A site in one language and its translation in a folder of its own: the
/// same file names, but `except`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mirror {
    /// The original's folder.
    pub original: String,
    /// The translation's folder.
    pub translation: String,
    /// The pages' extension, with its dot.
    pub extension: String,
    /// Names in the original that are not pages (a share card's source).
    #[serde(default)]
    pub except: Vec<String>,
}

/// A script run as `python3 -I <script> <args>` from the root.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// The script, from the root.
    pub script: String,
    /// Its arguments.
    pub args: Vec<String>,
}

impl Rules {
    /// The rules in `repo`'s [`RULES_FILE`].
    pub fn read(repo: &Repo) -> Result<Self, String> {
        Self::parse(&repo.read(RULES_FILE)?).map_err(|error| format!("{RULES_FILE}: {error}"))
    }

    /// Rules from RON text, each spot's text checked.
    pub fn parse(text: &str) -> Result<Self, String> {
        let rules: Rules = ron::from_str(text).map_err(|error| error.to_string())?;
        for spot in &rules.spots {
            spot.split()?;
        }
        for allowed in &rules.stale.allowed {
            if let Allowed::Mention { text, .. } = allowed {
                around_version("allowed mention", text)?;
            }
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_rules_parse() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let rules = Rules::read(&Repo::new(std::path::Path::new(root))).expect("the rules parse");
        assert!(
            rules.spots.iter().any(|spot| spot.name == "footer"),
            "the footers are checked"
        );
    }

    #[test]
    fn a_spot_needs_its_version_once() {
        let spot = |text: &str| Spot {
            section: Section::Website,
            name: "x".into(),
            files: vec![],
            except: vec![],
            text: text.into(),
            names: Names::Release,
        };
        assert_eq!(spot("v{version} ·").split(), Ok(("v", " ·")));
        assert!(spot("no version").split().is_err());
        assert!(spot("{version}").split().is_err());
        assert!(
            spot("{version} · MIT").split().is_err(),
            "nothing before it"
        );
        assert!(spot("{version} and {version}").split().is_err());
    }

    #[test]
    fn malformed_rules_and_unknown_fields_are_refused() {
        let shipped = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/release-check.ron"
        ))
        .expect("the shipped rules");
        assert!(Rules::parse(&shipped).is_ok());
        let unknown = shipped.replacen("tag_prefix:", "tag_prefixes: \"v\",\n    tag_prefix:", 1);
        let error = Rules::parse(&unknown).expect_err("an unknown field");
        assert!(error.contains("tag_prefixes"), "{error}");
        assert!(
            Rules::parse("(changelog: \"CHANGELOG.md\"").is_err(),
            "unclosed"
        );
        let no_version = shipped.replacen("Fanalor Engine {version} · MIT", "Fanalor Engine", 1);
        let error = Rules::parse(&no_version).expect_err("a spot with no version");
        assert!(error.contains("footer"), "{error}");
        let bad_mention =
            shipped.replacen("text: \"symphonia {version}\"", "text: \"{version}\"", 1);
        assert!(
            Rules::parse(&bad_mention).is_err(),
            "a mention with nothing before it"
        );
    }
}
