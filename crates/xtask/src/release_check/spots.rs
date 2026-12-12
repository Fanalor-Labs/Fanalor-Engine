//! The spots that name the current release — a footer, a status line, a
//! release button — each naming it, in every file that holds one.

use super::finding::{At, Finding};
use super::repo::Repo;
use super::rules::{Names, Spot};
use super::version::{token_at, Version};

/// One occurrence of a spot's text: its line and the version in it.
#[derive(Debug, PartialEq)]
pub struct Occurrence {
    /// 1-based.
    pub line: usize,
    /// As written.
    pub version: String,
}

/// Every place in `text` where `before`, a version and `after` follow each
/// other on one line.
pub fn occurrences(text: &str, before: &str, after: &str) -> Vec<Occurrence> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(at) = line[from..].find(before) {
            let start = from + at + before.len();
            if let Some(token) = token_at(&line[start..]) {
                if line[start + token.len()..].starts_with(after) {
                    found.push(Occurrence {
                        line: index + 1,
                        version: token.to_owned(),
                    });
                }
            }
            // An empty `before` matches everywhere: step a character on.
            from = start + line[start..].chars().next().map_or(1, char::len_utf8);
            if from > line.len() {
                break;
            }
        }
    }
    found
}

/// Whether `written` is what `names` asks of an occurrence for `release`.
fn fits(names: Names, written: &Version, release: &Version) -> bool {
    match names {
        Names::Release => written == release,
        // The line as two numbers: `0.5.0` is a release, not 0.5.1's line.
        Names::Series => written == release || (written.is_line() && *written == release.series()),
        Names::Listed => true,
    }
}

/// `spot` in each of its files: one failure per occurrence that names the
/// wrong version and per file without one, else one pass for the spot.
pub fn check(repo: &Repo, spot: &Spot, release: &Version) -> Vec<Finding> {
    let section = spot.section;
    let (before, after) = match spot.split() {
        Ok(parts) => parts,
        Err(error) => return vec![Finding::fail(section, None, error)],
    };
    let paths = spot.paths(repo);
    if paths.is_empty() {
        let files = spot.files.join(", ");
        return vec![Finding::fail(
            section,
            None,
            format!("{}: no file matches {files}", spot.name),
        )];
    }
    let wanted = match spot.names {
        Names::Series => format!("{release} or {}", release.series()),
        _ => release.to_string(),
    };
    let mut findings = Vec::new();
    for path in &paths {
        let text = match repo.read(path) {
            Ok(text) => text,
            Err(error) => {
                findings.push(Finding::fail(section, Some(At::file(path)), error));
                continue;
            }
        };
        let found = occurrences(&text, before, after);
        if found.is_empty() {
            let message = format!("{}: no `{}` here", spot.name, spot.text);
            findings.push(Finding::fail(section, Some(At::file(path)), message));
            continue;
        }
        let mut named = false;
        for occurrence in found {
            let Ok(written) = Version::parse(&occurrence.version) else {
                continue;
            };
            named |= written == *release;
            if !fits(spot.names, &written, release) {
                let message = format!("{} names {}, not {wanted}", spot.name, occurrence.version);
                findings.push(Finding::fail(
                    section,
                    Some(At::line(path, occurrence.line)),
                    message,
                ));
            }
        }
        if spot.names == Names::Listed && !named {
            let message = format!("{}: {release} is not among the versions here", spot.name);
            findings.push(Finding::fail(section, Some(At::file(path)), message));
        }
    }
    if findings.is_empty() {
        let files = match paths.as_slice() {
            [one] => one.clone(),
            many => format!("{} files", many.len()),
        };
        let verb = if spot.names == Names::Listed {
            "lists"
        } else {
            "names"
        };
        findings.push(Finding::pass(
            section,
            None,
            format!("{} {verb} {wanted} in {files}", spot.name),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::finding::Section;
    use super::*;

    fn spot(files: &[&str], text: &str, names: Names) -> Spot {
        Spot {
            section: Section::Website,
            name: "footer".into(),
            files: files.iter().map(|f| f.to_string()).collect(),
            except: vec!["site/og.html".into()],
            text: text.into(),
            names,
        }
    }

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    fn site(pages: &[(&str, &str)]) -> fanalor_testkit::Scratch {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-spots");
        for (path, text) in pages {
            let path = scratch.join(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("dir");
            std::fs::write(path, text).expect("page");
        }
        scratch
    }

    #[test]
    fn occurrences_need_the_words_on_both_sides() {
        let text = "a\n<p>Fanalor Engine 0.5 · MIT · 2D</p>\nFanalor Engine</div>\n";
        let found = occurrences(text, "Fanalor Engine ", " · MIT");
        assert_eq!(
            found,
            [Occurrence {
                line: 2,
                version: "0.5".into()
            }]
        );
        assert!(occurrences("Fanalor Engine 0.5 · GPL", "Fanalor Engine ", " · MIT").is_empty());
    }

    #[test]
    fn a_stale_footer_fails_at_its_line_and_the_fixed_one_passes() {
        let footer = spot(
            &["site/*.html"],
            "Fanalor Engine {version} · MIT",
            Names::Release,
        );
        let scratch = site(&[
            ("site/a.html", "x\n<p>Fanalor Engine 0.5 · MIT</p>\n"),
            ("site/b.html", "<p>Fanalor Engine 0.5.1 · MIT</p>\n"),
            ("site/og.html", "no footer"),
        ]);
        let found = check(&Repo::new(&scratch), &footer, &v("0.5.1"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(!found[0].pass);
        assert_eq!(found[0].at, Some(At::line("site/a.html", 2)));
        assert!(found[0].message.contains("names 0.5, not 0.5.1"));

        std::fs::write(
            scratch.join("site/a.html"),
            "<p>Fanalor Engine 0.5.1 · MIT</p>",
        )
        .expect("fixed");
        let found = check(&Repo::new(&scratch), &footer, &v("0.5.1"));
        assert!(found.iter().all(|f| f.pass), "{found:#?}");
        assert!(found[0].message.contains("in 2 files"), "{found:#?}");
    }

    #[test]
    fn a_minor_s_short_form_names_its_zero_release() {
        let footer = spot(&["site/a.html"], "Engine {version} ·", Names::Release);
        let scratch = site(&[("site/a.html", "Engine 0.6 ·")]);
        let found = check(&Repo::new(&scratch), &footer, &v("0.6.0"));
        assert!(found.iter().all(|f| f.pass), "{found:#?}");
    }

    #[test]
    fn a_file_without_the_spot_fails_and_so_does_a_pattern_matching_none() {
        let footer = spot(&["site/*.html"], "Engine {version} ·", Names::Release);
        let scratch = site(&[("site/a.html", "no footer at all")]);
        let found = check(&Repo::new(&scratch), &footer, &v("0.5.1"));
        assert!(!found[0].pass && found[0].at == Some(At::file("site/a.html")));
        let none = spot(&["elsewhere/*.html"], "Engine {version} ·", Names::Release);
        let found = check(&Repo::new(&scratch), &none, &v("0.5.1"));
        assert!(!found[0].pass && found[0].message.contains("no file matches"));
    }

    #[test]
    fn a_series_spot_takes_the_minor_line_and_no_older_one() {
        let card = spot(&["site/a.html"], "v{version} · MIT", Names::Series);
        let scratch = site(&[("site/a.html", "v0.5 · MIT")]);
        let repo = Repo::new(&scratch);
        assert!(check(&repo, &card, &v("0.5.1"))[0].pass);
        let found = check(&repo, &card, &v("0.6.0"));
        assert!(!found[0].pass, "{found:#?}");
        assert!(found[0].message.contains("not 0.6.0 or 0.6"), "{found:#?}");
    }

    #[test]
    fn a_listed_spot_needs_the_release_among_older_ones() {
        let entry = spot(&["site/a.html"], "tag/v{version}\"", Names::Listed);
        let scratch = site(&[("site/a.html", "tag/v0.5.0\"\ntag/v0.4.0\"")]);
        let repo = Repo::new(&scratch);
        let found = check(&repo, &entry, &v("0.5.1"));
        assert!(!found[0].pass && found[0].message.contains("not among"));
        std::fs::write(scratch.join("site/a.html"), "tag/v0.5.1\"\ntag/v0.5.0\"").expect("w");
        assert!(check(&repo, &entry, &v("0.5.1"))[0].pass);
    }

    #[test]
    fn a_series_spot_takes_two_numbers_not_the_line_s_first_release() {
        let card = spot(&["site/a.html"], "v{version} · MIT", Names::Series);
        let scratch = site(&[("site/a.html", "v0.5.0 · MIT")]);
        let found = check(&Repo::new(&scratch), &card, &v("0.5.1"));
        assert!(
            !found[0].pass,
            "0.5.0 is a release, not the line: {found:#?}"
        );
    }

    #[test]
    fn a_version_inside_a_longer_number_is_not_an_occurrence() {
        assert!(occurrences("v10.5.1 · MIT", "v", " · MIT").len() == 1);
        assert_eq!(
            occurrences("v10.5.1 · MIT", "v", " · MIT")[0].version,
            "10.5.1"
        );
    }
}
