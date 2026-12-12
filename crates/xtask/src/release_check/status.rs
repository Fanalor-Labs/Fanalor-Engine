//! The working file that says where the work stands (`STATUS.md`) is about
//! the release: its title names it and no other version.

use super::finding::{At, Finding, Section};
use super::repo::{parent, Repo};
use crate::version::{tokens, Version};

/// The file's first `# ` title names `release`, and every version in that
/// title is it. A file deleted because nothing is open passes; a folder
/// that is not there either is rules pointing nowhere, and fails.
pub fn check(repo: &Repo, path: &str, release: &Version) -> Vec<Finding> {
    if !repo.is_file(path) && !repo.is_dir(parent(path)) {
        return vec![Finding::fail(
            Section::Docs,
            Some(At::file(path)),
            format!("neither it nor its folder {} is there", parent(path)),
        )];
    }
    if !repo.is_file(path) {
        return vec![Finding::pass(
            Section::Docs,
            None,
            format!("{path} is deleted: nothing is open"),
        )];
    }
    let text = match repo.read(path) {
        Ok(text) => text,
        Err(error) => return vec![Finding::fail(Section::Docs, None, error)],
    };
    let Some((index, title)) = text
        .lines()
        .enumerate()
        .find(|(_, line)| line.starts_with("# "))
    else {
        return vec![Finding::fail(
            Section::Docs,
            Some(At::file(path)),
            "no `# ` title to say which release it is about",
        )];
    };
    let at = Some(At::line(path, index + 1));
    let versions: Vec<&str> = tokens(title).into_iter().map(|(_, token)| token).collect();
    let about = |token: &&str| Version::parse(token).ok().as_ref() == Some(release);
    if !versions.is_empty() && versions.iter().all(about) {
        vec![Finding::pass(Section::Docs, at, format!("`{title}`"))]
    } else {
        vec![Finding::fail(
            Section::Docs,
            at,
            format!("`{title}` is not about {release}: rewrite it for this release"),
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{rules, v, Fake};
    use super::*;

    #[test]
    fn a_title_about_the_release_passes_and_an_older_one_fails() {
        let fake = Fake::create();
        let path = &rules().status;
        assert!(check(&fake.repo(), path, &v("0.5.1"))[0].pass);

        fake.edit(path, "# After 0.5.1", "# After 0.5.0");
        let found = check(&fake.repo(), path, &v("0.5.1"));
        assert!(!found[0].pass);
        assert_eq!(found[0].at, Some(At::line(path, 1)));

        fake.edit(path, "# After 0.5.0", "# Where to pick up");
        assert!(
            !check(&fake.repo(), path, &v("0.5.1"))[0].pass,
            "names none"
        );
        fake.remove(path);
        assert!(check(&fake.repo(), path, &v("0.5.1"))[0].pass, "deleted");
        let nowhere = check(&fake.repo(), "docs/elsewhere/STATUS.md", &v("0.5.1"));
        assert!(!nowhere[0].pass, "a folder that is not there: {nowhere:#?}");
    }
}
