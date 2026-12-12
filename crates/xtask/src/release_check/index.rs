//! The architecture index lists every decision file, and every decision
//! it links to is a file.

use super::finding::{At, Finding, Section};
use super::repo::{join, Repo};

/// Every `](<folder>/<name>.md` link in `text`: the name and its line.
fn links<'a>(text: &'a str, folder: &str) -> Vec<(&'a str, usize)> {
    let marker = format!("]({folder}/");
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some(at) = rest.find(&marker) {
            rest = &rest[at + marker.len()..];
            let end = rest.find([')', '#']).unwrap_or(rest.len());
            found.push((&rest[..end], index + 1));
        }
    }
    found
}

/// Each file in `decisions` linked from `index`, each link a file.
pub fn check(repo: &Repo, index: &str, decisions: &str) -> Vec<Finding> {
    let text = match repo.read(index) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Docs, None, error)],
    };
    // Links are relative to the index's own folder.
    let base = index.rsplit_once('/').map_or("", |(dir, _)| dir);
    let folder = decisions
        .strip_prefix(base)
        .map_or(decisions, |rest| rest.trim_start_matches('/'));
    let linked = links(&text, folder);
    let files: Vec<String> = repo
        .files_in(decisions)
        .into_iter()
        .filter(|name| name.ends_with(".md"))
        .collect();
    if files.is_empty() {
        return vec![Finding::fail(
            Section::Docs,
            Some(At::file(decisions)),
            "no decision here: the rules point at the wrong folder",
        )];
    }
    let mut findings = Vec::new();
    for (name, line) in &linked {
        if !files.iter().any(|file| file == name) {
            findings.push(Finding::fail(
                Section::Docs,
                Some(At::line(index, *line)),
                format!("links {}, which is not a file", join(decisions, name)),
            ));
        }
    }
    for file in &files {
        if !linked.iter().any(|(name, _)| name == file) {
            findings.push(Finding::fail(
                Section::Docs,
                Some(At::file(&join(decisions, file))),
                format!("not in {index}'s index"),
            ));
        }
    }
    if findings.is_empty() {
        findings.push(Finding::pass(
            Section::Docs,
            Some(At::file(index)),
            format!("the index lists all {} decisions, each a file", files.len()),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, Fake};
    use super::*;

    #[test]
    fn every_decision_listed_passes_and_a_gap_either_way_fails() {
        let fake = Fake::create();
        let rules = rules();
        let found = check(&fake.repo(), &rules.index, &rules.decisions);
        assert!(
            found[0].pass && found[0].message.contains("all 3"),
            "{found:#?}"
        );

        fake.write("docs/decisions/167-unlisted.md", "x");
        fake.remove("docs/decisions/164-a-readback-fails.md");
        let found = check(&fake.repo(), &rules.index, &rules.decisions);
        let at: Vec<String> = found
            .iter()
            .map(|f| f.at.clone().expect("a file").to_string())
            .collect();
        assert_eq!(
            at,
            ["docs/ARCHITECTURE.md:5", "docs/decisions/167-unlisted.md"],
            "{found:#?}"
        );
    }

    #[test]
    fn no_decision_at_all_fails() {
        let fake = Fake::create();
        let found = check(&fake.repo(), &rules().index, "docs/nowhere");
        assert_eq!(found.len(), 1);
        assert!(!found[0].pass && found[0].message.starts_with("no decision here"));
    }
}
