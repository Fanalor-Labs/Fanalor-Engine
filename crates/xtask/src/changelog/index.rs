//! `CHANGELOG.md`, the index: one line per release, newest first —
//! `- [X.Y.Z](changelog/…/X.Y.Z.md) — YYYY-MM-DD · [tag][X.Y.Z]` — and the
//! link references, `[X.Y.Z]: …/releases/tag/vX.Y.Z` and
//! `[Unreleased]: …/compare/vX.Y.Z...HEAD`.

use super::layout::{release_path, INDEX};
use super::problem::Problem;
use crate::version::Version;

/// A release's line in the index.
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    /// The release.
    pub version: Version,
    /// The file it links to.
    pub path: String,
    /// Its date, as written.
    pub date: String,
    /// The 1-based line.
    pub line: usize,
}

/// The line that lists release `version` of `date`.
pub fn line(version: &Version, date: &str) -> String {
    format!(
        "- [{version}]({}) — {date} · [tag][{version}]",
        release_path(version)
    )
}

/// Every release line, in order, and a problem for each line that starts
/// like one (`- [` and a digit) but is not.
pub fn parse(text: &str) -> (Vec<Listed>, Vec<Problem>) {
    let mut listed = Vec::new();
    let mut problems = Vec::new();
    for (index, text) in text.lines().enumerate() {
        let Some(rest) = text.strip_prefix("- [") else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        match parse_line(rest) {
            Some((version, path, date)) if text == line(&version, date) => listed.push(Listed {
                version,
                path: path.to_owned(),
                date: date.to_owned(),
                line: index + 1,
            }),
            _ => problems.push(Problem::at(
                INDEX,
                index + 1,
                "not a release's line, `- [X.Y.Z](changelog/<major>.x/<major>.<minor>/X.Y.Z.md) \
                 — YYYY-MM-DD · [tag][X.Y.Z]`",
            )),
        }
    }
    (listed, problems)
}

/// `X.Y.Z](path) — date · …` read into its parts.
fn parse_line(rest: &str) -> Option<(Version, &str, &str)> {
    let (version, rest) = rest.split_once("](")?;
    let version = Version::release(version).ok()?;
    let (path, rest) = rest.split_once(") — ")?;
    let (date, _) = rest.split_once(" · ")?;
    Some((version, path, date))
}

/// The link reference `[key]: url`: its 1-based line and its URL.
pub fn link<'a>(text: &'a str, key: &str) -> Option<(usize, &'a str)> {
    let prefix = format!("[{key}]: ");
    text.lines()
        .enumerate()
        .find_map(|(index, line)| Some((index + 1, line.strip_prefix(&prefix)?.trim_end())))
}

/// `text` with release `version` of `date` added after `previous`, the
/// newest release it lists: its line first in the list, `[Unreleased]`
/// comparing from it, and its tag's link above the previous one's. The
/// repository's address and the tag's prefix come from the
/// `[Unreleased]` link, which must compare from `previous`.
pub fn add(
    text: &str,
    version: &Version,
    date: &str,
    previous: &Version,
) -> Result<String, String> {
    let (listed, problems) = parse(text);
    if let Some(problem) = problems.first() {
        return Err(problem.to_string());
    }
    let first = listed
        .first()
        .filter(|newest| &newest.version == previous)
        .ok_or_else(|| format!("{INDEX} does not list {previous} first"))?;
    let (unreleased, url) =
        link(text, "Unreleased").ok_or_else(|| format!("{INDEX} has no `[Unreleased]: ` link"))?;
    let tail = format!("{previous}...HEAD");
    let (base, prefix) = url
        .strip_suffix(&tail)
        .and_then(|head| head.split_once("/compare/"))
        .ok_or_else(|| {
            format!(
                "{INDEX}:{unreleased}: `[Unreleased]: {url}` does not compare from {previous} \
                 (`…/compare/<prefix>{tail}`)"
            )
        })?;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    lines[unreleased - 1] = format!("[Unreleased]: {base}/compare/{prefix}{version}...HEAD");
    let mut inserts = [
        (
            unreleased,
            format!("[{version}]: {base}/releases/tag/{prefix}{version}"),
        ),
        (first.line - 1, line(version, date)),
    ];
    // The lower one first, so the upper one's index holds.
    inserts.sort_by_key(|insert| std::cmp::Reverse(insert.0));
    for (at, text) in inserts {
        lines.insert(at, text);
    }
    let mut out = lines.join("\n");
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::fixture::INDEX as TEXT;
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn every_release_line_is_read_in_order() {
        let (listed, problems) = parse(TEXT);
        assert!(problems.is_empty(), "{problems:#?}");
        let versions: Vec<String> = listed.iter().map(|l| l.version.to_string()).collect();
        assert_eq!(versions, ["0.5.1", "0.5.0", "0.4.0"]);
        assert_eq!(listed[0].path, "changelog/0.x/0.5/0.5.1.md");
        assert_eq!(listed[0].date, "2026-12-12");
        assert_eq!(listed[0].line, 11);
        assert_eq!(
            link(TEXT, "0.4.0"),
            Some((18, "https://example.com/engine/releases/tag/V0.4.0"))
        );
    }

    #[test]
    fn a_line_out_of_shape_is_reported_and_prose_lists_are_not() {
        let text = TEXT
            .replace("— 2026-12-09 · [tag][0.5.0]", "- 2026-12-09 · [tag][0.5.0]")
            .replace("changelog/0.x/0.4/0.4.0.md", "changelog/0.4.0.md")
            .replace("A pull request adds", "- [a link](x) and\n- [1st] adds");
        let (listed, problems) = parse(&text);
        assert_eq!(listed.len(), 1);
        let lines: Vec<usize> = problems.iter().map(|p| p.line).collect();
        assert_eq!(lines, [8, 13, 14], "{problems:#?}");
    }

    #[test]
    fn a_release_is_added_first_with_its_links() {
        let out = add(TEXT, &v("0.5.2"), "2026-12-20", &v("0.5.1")).expect("added");
        let expected = TEXT
            .replace(
                "- [0.5.1]",
                "- [0.5.2](changelog/0.x/0.5/0.5.2.md) — 2026-12-20 · [tag][0.5.2]\n- [0.5.1]",
            )
            .replace(
                "compare/v0.5.1...HEAD\n",
                "compare/v0.5.2...HEAD\n[0.5.2]: https://example.com/engine/releases/tag/v0.5.2\n",
            );
        assert_eq!(out, expected);
        let (listed, problems) = parse(&out);
        assert!(problems.is_empty());
        assert_eq!(listed[0].version, v("0.5.2"));
    }

    #[test]
    fn adding_refuses_an_index_it_cannot_follow() {
        let stale = TEXT.replace("compare/v0.5.1...HEAD", "compare/v0.5.0...HEAD");
        let error = add(&stale, &v("0.5.2"), "2026-12-20", &v("0.5.1")).expect_err("stale");
        assert!(error.contains("does not compare from 0.5.1"), "{error}");
        let error = add(TEXT, &v("0.5.2"), "2026-12-20", &v("0.5.0")).expect_err("not first");
        assert!(error.contains("does not list 0.5.0 first"), "{error}");
        let none = TEXT.replace("[Unreleased]: ", "[Later]: ");
        assert!(add(&none, &v("0.5.2"), "2026-12-20", &v("0.5.1")).is_err());
    }
}
