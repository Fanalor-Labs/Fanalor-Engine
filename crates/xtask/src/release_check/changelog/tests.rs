use super::super::fixture::{rules, v, Fake};
use super::*;

const REPOSITORY: &str = "https://example.com/engine";

fn failures(fake: &Fake, release: &str) -> Vec<Finding> {
    check(&fake.repo(), &rules(), &v(release), REPOSITORY)
        .into_iter()
        .filter(|f| !f.pass)
        .collect()
}

#[test]
fn a_ready_changelog_passes() {
    let fake = Fake::create();
    let found = check(&fake.repo(), &rules(), &v("0.5.1"), REPOSITORY);
    assert!(found.iter().all(|f| f.pass), "{found:#?}");
    assert_eq!(
        found.len(),
        5,
        "heading, unreleased, two links, breaking: {found:#?}"
    );
}

#[test]
fn every_older_release_is_listed_newest_first() {
    let text = std::fs::read_to_string(Fake::create().repo().path("CHANGELOG.md")).expect("r");
    assert_eq!(older(&text, &v("0.5.1")), [v("0.5.0")]);
    assert_eq!(
        older(&text, &v("0.6.0")),
        [v("0.5.1"), v("0.5.0")],
        "not yet written"
    );
    assert!(older(&text, &v("0.5.0")).is_empty(), "the first release");
}

#[test]
fn a_missing_or_undated_heading_fails() {
    let fake = Fake::create();
    let found = failures(&fake, "0.6.0");
    assert!(found[0].message.contains("no `## [0.6.0]"), "{found:#?}");

    fake.edit(
        "CHANGELOG.md",
        "## [0.5.1] — 2026-12-12",
        "## [0.5.1] - 2026-12-12",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line("CHANGELOG.md", 5)));
    assert!(found[0].message.contains("em dash"));

    fake.edit("CHANGELOG.md", "- 2026-12-12", "— 2026-13-12");
    assert_eq!(failures(&fake, "0.5.1").len(), 1, "month 13");
}

#[test]
fn entries_left_under_unreleased_fail_at_their_line() {
    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        "## [Unreleased]\n",
        "## [Unreleased]\n\n### Added\n- Late.\n",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line("CHANGELOG.md", 5)));
    assert!(found[0].message.contains("not empty"));

    let fake = Fake::create();
    fake.edit("CHANGELOG.md", "## [Unreleased]\n", "");
    let found = failures(&fake, "0.5.1");
    assert!(
        found[0].message.contains("no `## [Unreleased]`"),
        "{found:#?}"
    );
}

#[test]
fn links_must_tag_and_compare_from_the_release() {
    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        "compare/v0.5.1...HEAD",
        "compare/v0.5.0...HEAD",
    );
    fake.edit(
        "CHANGELOG.md",
        "[0.5.1]: https://example.com/engine/releases/tag/v0.5.1\n",
        "",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found[0].message.starts_with("no `[0.5.1]: "), "{found:#?}");
    assert!(
        found[1].message.contains("is not `[Unreleased]: "),
        "{found:#?}"
    );
}

#[test]
fn a_patch_that_breaks_must_say_so_and_one_that_says_so_must_break() {
    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        " This patch release breaks APIs, each one below.",
        "",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line("CHANGELOG.md", 5)));
    assert!(found[0].message.contains("lines 13"), "{found:#?}");

    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        "- **Breaking, `core`:** `a` is `b`.",
        "- `a` is `b`.",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found[0].at, Some(At::line("CHANGELOG.md", 7)), "{found:#?}");
}

#[test]
fn a_breaking_entry_belongs_under_changed() {
    let fake = Fake::create();
    fake.edit("CHANGELOG.md", "- A thing.", "- **Breaking:** a thing.");
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line("CHANGELOG.md", 10)));
}

#[test]
fn an_en_dash_or_trailing_space_in_the_heading_says_which() {
    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        "## [0.5.1] — 2026-12-12",
        "## [0.5.1] – 2026-12-12",
    );
    let found = failures(&fake, "0.5.1");
    assert!(
        found[0].message.ends_with("`–` where an em dash `—` goes"),
        "{found:#?}"
    );
    fake.edit(
        "CHANGELOG.md",
        "## [0.5.1] – 2026-12-12",
        "## [0.5.1] — 2026-12-12  ",
    );
    let found = failures(&fake, "0.5.1");
    assert!(
        found[0].message.ends_with("whitespace after the date"),
        "{found:#?}"
    );
}

#[test]
fn semver_decides_who_may_break_across_1_0() {
    // 1.1.0 is a minor past 1.0: breaking without saying so fails.
    let fake = Fake::create();
    fake.edit("CHANGELOG.md", "## [0.5.1]", "## [1.1.0]");
    fake.edit(
        "CHANGELOG.md",
        " This patch release breaks APIs, each one below.",
        "",
    );
    let breaking = |release: &str| -> Vec<Finding> {
        failures(&fake, release)
            .into_iter()
            .filter(|f| f.message.contains("Breaking"))
            .collect()
    };
    let found = breaking("1.1.0");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0]
        .message
        .contains("semver lets a 1.1.0 release break nothing"));
    // 2.0.0, a new major, may.
    fake.edit("CHANGELOG.md", "## [1.1.0]", "## [2.0.0]");
    assert!(breaking("2.0.0").is_empty());
}

#[test]
fn a_notice_that_says_never_is_no_notice() {
    let fake = Fake::create();
    fake.edit(
        "CHANGELOG.md",
        "This patch release breaks APIs, each one below.",
        "This patch release never breaks APIs.",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("does not say so"));
}
