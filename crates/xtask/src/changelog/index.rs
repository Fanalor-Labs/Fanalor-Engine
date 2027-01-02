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

/// Where the index's `[Unreleased]` link points, when it compares from
/// the newest release: the repository's address and the tag's prefix,
/// which every other link follows.
#[derive(Debug, PartialEq, Eq)]
pub struct Origin<'a> {
    /// The link's 1-based line.
    pub line: usize,
    /// The repository's address: `https://github.com/owner/repo`.
    pub base: &'a str,
    /// What comes before a version in a tag: `v`.
    pub prefix: &'a str,
}

impl Origin<'_> {
    /// Release `version`'s tag link: `{base}/releases/tag/{prefix}X.Y.Z`.
    pub fn tag(&self, version: &Version) -> String {
        format!("{}/releases/tag/{}{version}", self.base, self.prefix)
    }

    /// `[Unreleased]`'s link once `version` is the newest release.
    pub fn compare(&self, version: &Version) -> String {
        format!("{}/compare/{}{version}...HEAD", self.base, self.prefix)
    }

    /// Whether `url` is `version`'s tag link, the prefix's letter case
    /// aside: 0.4.0 was tagged `V0.4.0`.
    pub fn is_tag(&self, url: &str, version: &Version) -> bool {
        url.strip_prefix(&format!("{}/releases/tag/", self.base))
            .and_then(|tag| tag.strip_suffix(&version.to_string()))
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(self.prefix))
    }
}

/// The `[Unreleased]` link of `text`, which must be
/// `{base}/compare/{prefix}{newest}...HEAD`.
pub fn origin<'a>(text: &'a str, newest: &Version) -> Result<Origin<'a>, Problem> {
    let tail = format!("{newest}...HEAD");
    let Some((line, url)) = link(text, "Unreleased") else {
        return Err(Problem::file(
            INDEX,
            format!("no `[Unreleased]: <repository>/compare/<prefix>{tail}` link"),
        ));
    };
    url.strip_suffix(&tail)
        .and_then(|head| head.split_once("/compare/"))
        .filter(|(base, prefix)| base.starts_with("https://") && !prefix.contains('/'))
        .map(|(base, prefix)| Origin { line, base, prefix })
        .ok_or_else(|| {
            Problem::at(
                INDEX,
                line,
                format!(
                    "`[Unreleased]: {url}` is not `https://<repository>/compare/<prefix>{tail}`, \
                     comparing from the newest release"
                ),
            )
        })
}

/// `text` with release `version` of `date` added in its place, newest
/// first: its line and its tag's link each right above those of the
/// release before it. A version newer than every one listed also moves
/// `[Unreleased]` to compare from it; the next patch of an older minor
/// leaves that link at the newest release. The repository's address and
/// the tag's prefix come from the `[Unreleased]` link ([`origin`]), which
/// must compare from the newest release listed.
pub fn add(text: &str, version: &Version, date: &str) -> Result<String, String> {
    let (listed, problems) = parse(text);
    if let Some(problem) = problems.first() {
        return Err(problem.to_string());
    }
    if listed.iter().any(|entry| &entry.version == version) {
        return Err(format!("{INDEX} lists {version} already"));
    }
    let newest = listed
        .first()
        .ok_or_else(|| format!("{INDEX} lists no release"))?;
    let previous = listed
        .iter()
        .find(|entry| &entry.version < version)
        .ok_or_else(|| format!("{INDEX} lists no release before {version}"))?;
    let origin = origin(text, &newest.version).map_err(|problem| problem.to_string())?;
    let (previous_link, _) = link(text, &previous.version.to_string())
        .ok_or_else(|| format!("{INDEX} has no `[{}]: ` link", previous.version))?;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if version > &newest.version {
        lines[origin.line - 1] = format!("[Unreleased]: {}", origin.compare(version));
    }
    let mut inserts = [
        (
            previous_link - 1,
            format!("[{version}]: {}", origin.tag(version)),
        ),
        (previous.line - 1, line(version, date)),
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
    fn the_origin_is_the_unreleased_link_s_address_and_prefix() {
        let origin = origin(TEXT, &v("0.5.1")).expect("an origin");
        assert_eq!(
            origin,
            Origin {
                line: 15,
                base: "https://example.com/engine",
                prefix: "v"
            }
        );
        assert!(origin.is_tag(
            "https://example.com/engine/releases/tag/V0.4.0",
            &v("0.4.0")
        ));
        assert!(!origin.is_tag("https://example.com/engine/releases/tag/0.4.0", &v("0.4.0")));
        assert!(!origin.is_tag(
            "https://example.com/engine/releases/tag/v0.4.0",
            &v("0.4.1")
        ));
        assert!(!origin.is_tag("https://other.org/engine/releases/tag/v0.4.0", &v("0.4.0")));
        assert!(super::origin(TEXT, &v("0.5.0")).is_err(), "not the newest");
        let plain = TEXT.replace(
            "https://example.com/engine/compare",
            "example.com/engine/compare",
        );
        assert!(super::origin(&plain, &v("0.5.1")).is_err(), "no https://");
    }

    #[test]
    fn a_release_is_added_first_with_its_links() {
        let out = add(TEXT, &v("0.5.2"), "2026-12-20").expect("added");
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
    fn an_older_minor_s_patch_goes_between_and_leaves_unreleased_alone() {
        let out = add(TEXT, &v("0.4.1"), "2026-12-20").expect("added");
        let expected = TEXT
            .replace(
                "- [0.4.0]",
                "- [0.4.1](changelog/0.x/0.4/0.4.1.md) — 2026-12-20 · [tag][0.4.1]\n- [0.4.0]",
            )
            .replace(
                "[0.4.0]: ",
                "[0.4.1]: https://example.com/engine/releases/tag/v0.4.1\n[0.4.0]: ",
            );
        assert_eq!(out, expected);
        assert!(out.contains("[Unreleased]: https://example.com/engine/compare/v0.5.1...HEAD\n"));
    }

    #[test]
    fn adding_refuses_an_index_it_cannot_follow() {
        let stale = TEXT.replace("compare/v0.5.1...HEAD", "compare/v0.5.0...HEAD");
        let error = add(&stale, &v("0.5.2"), "2026-12-20").expect_err("stale");
        assert!(
            error.contains("comparing from the newest release"),
            "{error}"
        );
        let error = add(TEXT, &v("0.5.0"), "2026-12-20").expect_err("listed");
        assert!(error.contains("lists 0.5.0 already"), "{error}");
        let error = add(TEXT, &v("0.3.0"), "2026-12-20").expect_err("nothing before");
        assert!(error.contains("lists no release before 0.3.0"), "{error}");
        let unlinked = TEXT.replace("[0.5.1]: ", "[5.1]: ");
        let error = add(&unlinked, &v("0.5.2"), "2026-12-20").expect_err("no link");
        assert!(error.contains("has no `[0.5.1]: ` link"), "{error}");
        let none = TEXT.replace("[Unreleased]: ", "[Later]: ");
        assert!(add(&none, &v("0.5.2"), "2026-12-20").is_err());
    }
}
