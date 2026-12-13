//! `module-size`: a module aims at about 300 lines and splits by concept
//! once its code passes 400 lines — code, not its comments, blank lines or
//! tests, so documenting a type never forces it apart. The lines of a
//! multi-line string literal are code: the program holds them. Test files group the
//! cases of one behaviour and split on a second behaviour, not on length.

use crate::conventions::krate::{Crate, Role};
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "module-size";

/// The most lines of code — comments, blank lines and tests left out — a
/// module under `src/` may hold.
pub const MAX_LINES: usize = 400;

/// Each file under the member's `src/`, test files aside, whose lines of
/// code that is not test code pass [`MAX_LINES`].
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.local.starts_with("src/") && file.role != Role::Test)
        .filter_map(|file| {
            let lines = file
                .non_test()
                .filter(|(_, line)| line.literal || !line.code.trim().is_empty())
                .count();
            (lines > MAX_LINES).then(|| {
                Violation::at(
                    &file.path,
                    1,
                    NAME,
                    format!(
                        "{lines} lines of code (comments, blanks and tests aside), past \
                         {MAX_LINES}: split it by concept, in a move-only commit"
                    ),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn code_past_the_limit_is_caught_and_comments_and_tests_do_not_count() {
        let long = "fn f() {}\n".repeat(MAX_LINES + 1);
        let at_limit = format!(
            "{}{}\n\n#[cfg(test)]\nmod tests {{\n{}}}\n",
            "/// A doc.\n// A comment.\n".repeat(100),
            "fn f() {}\n".repeat(MAX_LINES),
            "fn t() {}\n".repeat(50)
        );
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", "mod long;\nmod at_limit;\n"),
                ("src/long.rs", &long),
                ("src/at_limit.rs", &at_limit),
                ("src/long/tests.rs", &long),
                ("tests/long.rs", &long),
            ],
        );
        let found = check(&member);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].path, "crates/a/src/long.rs");
        assert!(
            found[0].message.starts_with("401 lines"),
            "{}",
            found[0].message
        );
    }

    #[test]
    fn a_long_string_constant_is_code() {
        let text = format!("const TABLE: &str = \"\n{}\";\n", "row\n".repeat(600));
        let member = krate(
            "crates/a",
            "a",
            &[("src/lib.rs", "mod table;\n"), ("src/table.rs", &text)],
        );
        let found = check(&member);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].message.starts_with("602 lines"),
            "{}",
            found[0].message
        );
    }
}
