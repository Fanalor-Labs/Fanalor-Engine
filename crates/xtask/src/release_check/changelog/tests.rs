use super::super::fixture::{rules, v, Fake};
use super::*;

const REPOSITORY: &str = "https://example.com/engine";
const NOTES: &str = "changelog/0.x/0.5/0.5.1.md";
const INDEX: &str = "CHANGELOG.md";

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
        7,
        "heading, intro, breaking, index line, two links, no fragment: {found:#?}"
    );
}

#[test]
fn every_older_release_is_listed_newest_first() {
    let fake = Fake::create();
    let older = |release: &str| older(&fake.repo(), &v(release)).expect("release files");
    assert_eq!(older("0.5.1"), [v("0.5.0")]);
    assert_eq!(older("0.6.0"), [v("0.5.1"), v("0.5.0")], "not yet written");
    assert!(older("0.5.0").is_empty(), "the first release");
    fake.remove_dir("changelog");
    assert!(super::older(&fake.repo(), &v("0.5.1")).is_err());
}

#[test]
fn a_missing_release_file_fails_and_names_the_command() {
    let fake = Fake::create();
    let found = failures(&fake, "0.5.2");
    assert_eq!(found[0].at, Some(At::file("changelog/0.x/0.5/0.5.2.md")));
    assert!(
        found[0]
            .message
            .contains("`cargo xtask changelog release 0.5.2`"),
        "{found:#?}"
    );
    // Its index line, and both links, are missing too.
    assert!(found.iter().any(|f| f
        .message
        .starts_with("no `- [0.5.2](changelog/0.x/0.5/0.5.2.md) — YYYY-MM-DD · [tag][0.5.2]`")));
    assert_eq!(found.len(), 4, "{found:#?}");
}

#[test]
fn an_undated_heading_fails_at_line_one() {
    let fake = Fake::create();
    fake.edit(NOTES, "## [0.5.1] — 2026-12-12", "## [0.5.1] - 2026-12-12");
    let found = failures(&fake, "0.5.1");
    // The heading, and the index line that cannot match a date it lacks.
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line(NOTES, 1)));
    assert!(found[0].message.contains("em dash"));

    fake.edit(NOTES, "- 2026-12-12", "— 2026-13-12");
    assert_eq!(failures(&fake, "0.5.1").len(), 2, "month 13");
    fake.edit(NOTES, "## [0.5.1] — 2026-13-12", "## [0.5.2] — 2026-12-12");
    let found = failures(&fake, "0.5.1");
    assert!(
        found[0].message.contains("is not `## [0.5.1]"),
        "{found:#?}"
    );
}

#[test]
fn an_intro_left_as_todo_or_missing_fails() {
    let fake = Fake::create();
    fake.edit(
        NOTES,
        "0.5.1 pays 0.5.0's debt. This patch release breaks APIs, each one below.",
        "TODO: intro",
    );
    let found = failures(&fake, "0.5.1");
    let intro: Vec<&Finding> = found
        .iter()
        .filter(|f| f.message.contains("introduction"))
        .collect();
    assert_eq!(intro[0].at, Some(At::line(NOTES, 3)), "{found:#?}");
    assert!(intro[0].message.contains("still `TODO: intro`"));

    fake.edit(NOTES, "TODO: intro\n", "");
    let found = failures(&fake, "0.5.1");
    assert!(
        found
            .iter()
            .any(|f| f.message.starts_with("no introduction")),
        "{found:#?}"
    );
}

#[test]
fn the_index_line_must_carry_the_file_s_date() {
    let fake = Fake::create();
    fake.edit(
        INDEX,
        "— 2026-12-12 · [tag][0.5.1]",
        "— 2026-12-11 · [tag][0.5.1]",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line(INDEX, 5)));
    assert!(found[0].message.contains("as of 2026-12-11"));

    let fake = Fake::create();
    fake.edit(
        INDEX,
        "- [0.5.1](changelog/0.x/0.5/0.5.1.md) — 2026-12-12 · [tag][0.5.1]\n",
        "",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::file(INDEX)));
}

#[test]
fn links_must_tag_and_compare_from_the_release() {
    let fake = Fake::create();
    fake.edit(INDEX, "compare/v0.5.1...HEAD", "compare/v0.5.0...HEAD");
    fake.edit(
        INDEX,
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
fn an_older_minor_s_patch_leaves_unreleased_at_the_newest() {
    let fake = Fake::create();
    fake.write(
        "changelog/0.x/0.4/0.4.1.md",
        "## [0.4.1] — 2026-12-20\n\n0.4.1 fixes a fall.\n\n### Fixed\n- It.\n",
    );
    fake.edit(
        INDEX,
        "\n[Unreleased]: ",
        "- [0.4.1](changelog/0.x/0.4/0.4.1.md) — 2026-12-20 · [tag][0.4.1]\n\n\
         [0.4.1]: https://example.com/engine/releases/tag/v0.4.1\n[Unreleased]: ",
    );
    let found = failures(&fake, "0.4.1");
    assert!(found.is_empty(), "{found:#?}");
    // Moved back to it, `[Unreleased]` would list 0.5's work again.
    fake.edit(INDEX, "compare/v0.5.1...HEAD", "compare/v0.4.1...HEAD");
    let found = failures(&fake, "0.4.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("compare/v0.5.1...HEAD"));
}

#[test]
fn a_fragment_left_unreleased_fails() {
    let fake = Fake::create();
    fake.write("changelog/unreleased/late.md", "### Added\n- Late.\n");
    fake.write("changelog/unreleased/later.md", "### Fixed\n- Later.\n");
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::file("changelog/unreleased")));
    assert!(
        found[0]
            .message
            .starts_with("2 fragments are left: late.md, later.md"),
        "{found:#?}"
    );
}

#[test]
fn a_patch_that_breaks_must_say_so_and_one_that_says_so_must_break() {
    let fake = Fake::create();
    fake.edit(
        NOTES,
        " This patch release breaks APIs, each one below.",
        "",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line(NOTES, 1)));
    assert!(found[0].message.contains("lines 9"), "{found:#?}");

    let fake = Fake::create();
    fake.edit(
        NOTES,
        "- **Breaking, `core`:** `a` is `b`.",
        "- `a` is `b`.",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found[0].at, Some(At::line(NOTES, 3)), "{found:#?}");
}

#[test]
fn a_breaking_entry_belongs_under_changed() {
    let fake = Fake::create();
    fake.edit(NOTES, "- A thing.", "- **Breaking:** a thing.");
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, Some(At::line(NOTES, 6)));
}

#[test]
fn an_en_dash_or_trailing_space_in_the_heading_says_which() {
    let fake = Fake::create();
    fake.edit(NOTES, "## [0.5.1] — 2026-12-12", "## [0.5.1] – 2026-12-12");
    let found = failures(&fake, "0.5.1");
    assert!(
        found[0].message.ends_with("`–` where an em dash `—` goes"),
        "{found:#?}"
    );
    fake.edit(
        NOTES,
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
    let text = std::fs::read_to_string(fake.repo().path(NOTES))
        .expect("read")
        .replace("## [0.5.1]", "## [1.1.0]")
        .replace(" This patch release breaks APIs, each one below.", "");
    fake.write("changelog/1.x/1.1/1.1.0.md", &text);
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
    fake.write(
        "changelog/2.x/2.0/2.0.0.md",
        &text.replace("## [1.1.0]", "## [2.0.0]"),
    );
    assert!(breaking("2.0.0").is_empty());
}

#[test]
fn a_notice_that_says_never_is_no_notice() {
    let fake = Fake::create();
    fake.edit(
        NOTES,
        "This patch release breaks APIs, each one below.",
        "This patch release never breaks APIs.",
    );
    let found = failures(&fake, "0.5.1");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("does not say so"));
}

#[test]
fn an_unreadable_release_file_says_why_not_that_it_is_missing() {
    let fake = Fake::create();
    std::fs::write(fake.repo().path(NOTES), [0xff, 0xfe, b'\n']).expect("written");
    let found = failures(&fake, "0.5.1");
    assert_eq!(found[0].at, Some(At::file(NOTES)), "{found:#?}");
    assert!(
        found[0]
            .message
            .starts_with(&format!("cannot read {NOTES}: ")),
        "{found:#?}"
    );
}
