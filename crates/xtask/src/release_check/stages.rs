//! The README's roadmap rows for the release: every stage of its range has
//! a row, done, with its decision (but the stages the rules list as having
//! none). A release made of pull requests, not stages (a patch of fixes,
//! as 0.5.2), declares `(no stages)` instead of a range.

use super::finding::{At, Finding, Section};
use super::repo::{join, Repo};
use super::rules::Rules;
use crate::version::{token_at, Version};

/// What a release's paragraph says when it has no stages, in place of
/// `(stages A–B)`.
pub const NO_STAGES: &str = "(no stages)";

/// The release's paragraph in the roadmap: from the line holding
/// `**Version <release> …` to the next blank line, joined into one line.
/// The paragraph and its first line, 1-based.
pub fn paragraph(readme: &str, release: &Version) -> Option<(String, usize)> {
    let lines: Vec<&str> = readme.lines().collect();
    let start = lines.iter().position(|line| {
        line.find("**Version ")
            .and_then(|at| token_at(&line[at + "**Version ".len()..]))
            .and_then(|token| Version::parse(token).ok())
            .is_some_and(|version| version == *release)
    })?;
    let end = (start..lines.len())
        .find(|&i| lines[i].trim().is_empty())
        .unwrap_or(lines.len());
    Some((lines[start..end].join(" "), start + 1))
}

/// The `(stages A–B)` a paragraph names, if it names one.
pub fn stages_in(paragraph: &str) -> Option<(u32, u32)> {
    let rest = &paragraph[paragraph.find("(stages ")? + "(stages ".len()..];
    let from = token_at(rest)?;
    let rest = rest[from.len()..]
        .strip_prefix('–')
        .or_else(|| rest[from.len()..].strip_prefix('-'))?;
    let to = token_at(rest)?;
    Some((from.parse().ok()?, to.parse().ok()?))
}

/// A roadmap row: `| 170a | what | done |`.
#[derive(Debug)]
pub struct Row {
    /// The stage as written: `170a`.
    pub stage: String,
    /// Its number: 170.
    pub number: u32,
    /// The last cell.
    pub status: String,
    /// 1-based.
    pub line: usize,
}

/// Every row whose first cell is a stage number, with an optional
/// lowercase letter.
pub fn rows(readme: &str) -> Vec<Row> {
    readme
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let cells: Vec<&str> = line.strip_prefix('|')?.split('|').map(str::trim).collect();
            let stage = *cells.first()?;
            let digits = stage.trim_end_matches(|c: char| c.is_ascii_lowercase());
            let letters = stage.len() - digits.len();
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || letters > 1 {
                return None;
            }
            let status = cells.iter().rev().find(|cell| !cell.is_empty())?;
            Some(Row {
                stage: stage.to_owned(),
                number: digits.parse().ok()?,
                status: (*status).to_owned(),
                line: index + 1,
            })
        })
        .collect()
}

/// The release's stages each a done row with its decision.
pub fn check(repo: &Repo, rules: &Rules, release: &Version) -> Vec<Finding> {
    let path = rules.readme.as_str();
    let readme = match repo.read(path) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Docs, None, error)],
    };
    let Some((paragraph, line)) = paragraph(&readme, release) else {
        return vec![Finding::fail(
            Section::Docs,
            Some(At::file(path)),
            format!(
                "no roadmap paragraph `**Version {release} …` naming `(stages A–B)` \
                 or `{NO_STAGES}`"
            ),
        )];
    };
    let at = Some(At::line(path, line));
    let none = paragraph.contains(NO_STAGES);
    let (from, to) = match (stages_in(&paragraph), none) {
        (Some(_), true) => {
            return vec![Finding::fail(
                Section::Docs,
                at,
                format!("{release}'s paragraph names both `(stages A–B)` and `{NO_STAGES}`"),
            )]
        }
        (None, true) => {
            return vec![Finding::pass(
                Section::Docs,
                at,
                format!("{release} declares `{NO_STAGES}`: no stage rows to check"),
            )]
        }
        (None, false) => {
            return vec![Finding::fail(
                Section::Docs,
                at,
                format!("{release}'s paragraph names neither `(stages A–B)` nor `{NO_STAGES}`"),
            )]
        }
        (Some(range), false) => range,
    };
    let decisions = repo.files_in(&rules.decisions);
    let rows: Vec<Row> = rows(&readme)
        .into_iter()
        .filter(|row| (from..=to).contains(&row.number))
        .collect();
    let mut findings = Vec::new();
    for number in from..=to {
        if !rows.iter().any(|row| row.number == number) {
            findings.push(Finding::fail(
                Section::Docs,
                Some(At::line(path, line)),
                format!("stage {number} is in {release}'s range but has no roadmap row"),
            ));
        }
    }
    for row in &rows {
        let at = Some(At::line(path, row.line));
        if row.status != "done" {
            findings.push(Finding::fail(
                Section::Docs,
                at.clone(),
                format!("stage {} is `{}`, not done", row.stage, row.status),
            ));
        }
        let prefix = format!("{}-", row.stage);
        let decided = decisions.iter().any(|name| name.starts_with(&prefix));
        let exempt = rules.stages_without_decision.contains(&row.stage);
        if !decided && !exempt {
            findings.push(Finding::fail(
                Section::Docs,
                at,
                format!(
                    "stage {} has no decision {}",
                    row.stage,
                    join(&rules.decisions, &format!("{prefix}*.md"))
                ),
            ));
        }
    }
    if findings.is_empty() {
        let exempt: Vec<&str> = rows
            .iter()
            .filter(|row| rules.stages_without_decision.contains(&row.stage))
            .map(|row| row.stage.as_str())
            .collect();
        let none = if exempt.is_empty() {
            String::new()
        } else {
            format!(" (none by design: {})", exempt.join(", "))
        };
        findings.push(Finding::pass(
            Section::Docs,
            Some(At::line(path, line)),
            format!(
                "stages {from}–{to}: {} rows, all done, each with its decision{none}",
                rows.len()
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, v, Fake};
    use super::*;

    /// The release's paragraph's `(stages A–B)`: the range and its line.
    fn range(readme: &str, release: &Version) -> Option<(u32, u32, usize)> {
        let (paragraph, line) = paragraph(readme, release)?;
        let (from, to) = stages_in(&paragraph)?;
        Some((from, to, line))
    }

    fn failures(fake: &Fake) -> Vec<Finding> {
        check(&fake.repo(), &rules(), &v("0.5.1"))
            .into_iter()
            .filter(|f| !f.pass)
            .collect()
    }

    #[test]
    fn the_range_is_read_from_the_release_s_paragraph() {
        let readme = std::fs::read_to_string(Fake::create().repo().path("README.md")).expect("r");
        assert_eq!(range(&readme, &v("0.5.1")), Some((164, 166, 9)));
        assert_eq!(
            range(&readme, &v("0.5.0")),
            Some((160, 163, 7)),
            "0.5 names 0.5.0"
        );
        assert_eq!(range(&readme, &v("0.6.0")), None);
    }

    #[test]
    fn rows_are_stage_numbers_with_one_letter_at_most() {
        let found = rows("| 12 | a | done |\n| 170a | b | planned |\n| Stage | x |\n| 1ab | c |");
        let stages: Vec<&str> = found.iter().map(|r| r.stage.as_str()).collect();
        assert_eq!(stages, ["12", "170a"]);
        assert_eq!(found[1].status, "planned");
    }

    #[test]
    fn done_rows_with_decisions_pass_and_listed_exemptions_count() {
        let found = check(&Fake::create().repo(), &rules(), &v("0.5.1"));
        assert!(found[0].pass, "{found:#?}");
        assert!(
            found[0].message.contains("none by design: 165"),
            "{found:#?}"
        );
    }

    #[test]
    fn a_missing_decision_a_missing_row_and_an_open_row_fail() {
        let fake = Fake::create();
        fake.remove("docs/decisions/166b-their-images.md");
        fake.edit("README.md", "| 164 | A readback that fails | done |\n", "");
        fake.edit(
            "README.md",
            "| 165 | Small fixes | done |",
            "| 165 | Small fixes | open |",
        );
        let found = failures(&fake);
        let messages: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(found.len(), 3, "{messages:#?}");
        assert!(messages[0].contains("stage 164 is in 0.5.1's range"));
        assert!(messages[1].contains("stage 165 is `open`"));
        assert!(messages[2].contains("stage 166b has no decision"));
        assert_eq!(found[2].at, Some(At::line("README.md", 17)));
    }

    #[test]
    fn a_release_may_declare_no_stages() {
        let fake = Fake::create();
        fake.edit(
            "README.md",
            "(stages 164–166), with no new\nsubsystem.",
            "(no stages): fixes merged as pull\nrequests.",
        );
        let found = check(&fake.repo(), &rules(), &v("0.5.1"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].pass, "{found:#?}");
        assert!(found[0].message.contains("declares `(no stages)`"));
        assert_eq!(found[0].at, Some(At::line("README.md", 9)));
    }

    #[test]
    fn no_stages_and_a_range_together_or_neither_fail() {
        let fake = Fake::create();
        fake.edit("README.md", "with no new\nsubsystem.", "(no stages)\n");
        let both = failures(&fake);
        assert_eq!(both.len(), 1, "{both:#?}");
        assert!(both[0].message.contains("names both"), "{both:#?}");

        fake.edit("README.md", " (stages 164–166), (no stages)", ",");
        let neither = failures(&fake);
        assert_eq!(neither.len(), 1, "{neither:#?}");
        assert!(neither[0].message.contains("names neither"), "{neither:#?}");
    }

    #[test]
    fn no_paragraph_for_the_release_fails() {
        let fake = Fake::create();
        fake.edit("README.md", "**Version 0.5.1 pays", "**0.5.1 pays");
        assert!(failures(&fake)[0].message.contains("no roadmap paragraph"));
    }
}
