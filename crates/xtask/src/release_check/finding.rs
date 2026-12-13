//! One item of the release check, passed or failed, and where it was seen.

use std::fmt;

/// The group a finding is reported under, in the order they are printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
pub enum Section {
    /// The workspace's version and its lockfile.
    Version,
    /// `CHANGELOG.md`.
    Changelog,
    /// The public site under `website/`.
    Website,
    /// The README, the working files and the decisions' index.
    Docs,
    /// The code against `docs/CONVENTIONS.md`.
    Conventions,
    /// The release's git tag.
    Tag,
}

impl fmt::Display for Section {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Section::Version => "Version",
            Section::Changelog => "CHANGELOG",
            Section::Website => "Website",
            Section::Docs => "Docs",
            Section::Conventions => "Conventions",
            Section::Tag => "Not yet tagged",
        })
    }
}

/// A file and a 1-based line in it, as `path:line`; line 0 is the file as a
/// whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    /// The file, relative to the repository's root, with `/` separators.
    pub path: String,
    /// The line, from 1; 0 when the finding is about the whole file.
    pub line: usize,
}

impl At {
    /// `path:line`.
    pub fn line(path: &str, line: usize) -> Self {
        Self {
            path: path.to_owned(),
            line,
        }
    }

    /// The whole file.
    pub fn file(path: &str) -> Self {
        Self::line(path, 0)
    }
}

impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            f.write_str(&self.path)
        } else {
            write!(f, "{}:{}", self.path, self.line)
        }
    }
}

/// One checked item.
#[derive(Clone, Debug)]
pub struct Finding {
    /// Where it is reported.
    pub section: Section,
    /// Whether it holds.
    pub pass: bool,
    /// The file and line it is about, when it is about one.
    pub at: Option<At>,
    /// What was checked, or what is wrong.
    pub message: String,
}

impl Finding {
    /// An item that holds.
    pub fn pass(section: Section, at: Option<At>, message: impl Into<String>) -> Self {
        Self {
            section,
            pass: true,
            at,
            message: message.into(),
        }
    }

    /// An item that does not.
    pub fn fail(section: Section, at: Option<At>, message: impl Into<String>) -> Self {
        Self {
            section,
            pass: false,
            at,
            message: message.into(),
        }
    }
}

/// The findings grouped by section, each `pass` or `FAIL` with its place,
/// and a last line counting them.
pub fn report(findings: &[Finding]) -> String {
    let mut sorted: Vec<&Finding> = findings.iter().collect();
    // Stable: within a section, the order the checks found them in.
    sorted.sort_by_key(|finding| finding.section);
    let mut out = String::new();
    let mut section = None;
    for finding in sorted {
        if section != Some(finding.section) {
            section = Some(finding.section);
            out.push_str(&format!("\n{}\n", finding.section));
        }
        let verdict = if finding.pass { "pass" } else { "FAIL" };
        match &finding.at {
            Some(at) => out.push_str(&format!("  {verdict}  {at}: {}\n", finding.message)),
            None => out.push_str(&format!("  {verdict}  {}\n", finding.message)),
        }
    }
    let failed = findings.iter().filter(|f| !f.pass).count();
    out.push_str(&format!(
        "\n{} items, {} passed, {} failed\n",
        findings.len(),
        findings.len() - failed,
        failed
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_groups_by_section_and_counts() {
        let findings = [
            Finding::fail(Section::Website, Some(At::line("a.html", 3)), "stale"),
            Finding::pass(Section::Version, Some(At::file("Cargo.toml")), "0.5.1"),
            Finding::pass(Section::Website, None, "pages mirrored"),
        ];
        let text = report(&findings);
        let version = text.find("Version\n").expect("a Version section");
        let website = text.find("Website\n").expect("a Website section");
        assert!(version < website, "{text}");
        assert!(text.contains("  FAIL  a.html:3: stale\n"), "{text}");
        assert!(text.contains("  pass  Cargo.toml: 0.5.1\n"), "{text}");
        assert!(text.ends_with("3 items, 2 passed, 1 failed\n"), "{text}");
    }
}
