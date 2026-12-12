//! A site and its translation hold the same pages: a page added in one
//! language and not the other is half a release.

use super::finding::{At, Finding, Section};
use super::repo::{join, Repo};
use super::rules::Mirror;

/// Every page of `mirror`'s original without its translation, and every
/// translation without its original: one failure each, or one pass.
pub fn check(repo: &Repo, mirror: &Mirror) -> Vec<Finding> {
    let pages = |dir: &str| -> Vec<String> {
        repo.files_in(dir)
            .into_iter()
            .filter(|name| name.ends_with(&mirror.extension) && !mirror.except.contains(name))
            .collect()
    };
    let original = pages(&mirror.original);
    let translation = pages(&mirror.translation);
    if original.is_empty() {
        return vec![Finding::fail(
            Section::Website,
            Some(At::file(&mirror.original)),
            format!("no {} page here", mirror.extension),
        )];
    }
    let mut findings = Vec::new();
    for (pages, dir, other, other_dir) in [
        (
            &original,
            &mirror.original,
            &translation,
            &mirror.translation,
        ),
        (
            &translation,
            &mirror.translation,
            &original,
            &mirror.original,
        ),
    ] {
        for name in pages.iter().filter(|name| !other.contains(name)) {
            findings.push(Finding::fail(
                Section::Website,
                Some(At::file(&join(dir, name))),
                format!("no {} beside it", join(other_dir, name)),
            ));
        }
    }
    if findings.is_empty() {
        findings.push(Finding::pass(
            Section::Website,
            None,
            format!(
                "{} and {} hold the same {} pages",
                mirror.original,
                mirror.translation,
                original.len()
            ),
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, Fake};
    use super::*;

    #[test]
    fn the_same_pages_pass_and_a_page_in_one_language_fails() {
        let fake = Fake::create();
        let mirror = &rules().mirrors[0];
        let found = check(&fake.repo(), mirror);
        assert!(found[0].pass, "og.html is not a page: {found:#?}");
        assert!(found[0].message.contains("same 2 pages"), "{found:#?}");

        fake.write("website/roadmap.html", "x");
        fake.write("website/es/guide.html", "x");
        let found = check(&fake.repo(), mirror);
        let at: Vec<String> = found
            .iter()
            .map(|f| f.at.clone().expect("a file").to_string())
            .collect();
        assert_eq!(
            at,
            ["website/roadmap.html", "website/es/guide.html"],
            "{found:#?}"
        );
        assert!(found.iter().all(|f| !f.pass));
    }
}
