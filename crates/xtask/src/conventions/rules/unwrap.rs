//! `unwrap`: code that ships never calls `.unwrap()`. A failure that can
//! happen is handled or returned; an invariant that cannot fail says why in
//! `.expect("…")`. Only tests may unwrap: examples and the test-support
//! crate are code people copy and call, and handle errors as shipped code
//! does.

use crate::conventions::krate::{Crate, Role};
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "unwrap";

/// Each `.unwrap()` in the member's code that is not test code.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.role != Role::Test)
        .flat_map(|file| {
            file.non_test()
                .filter(|(_, line)| {
                    let code: String = line.code.split_whitespace().collect();
                    code.contains(".unwrap()")
                })
                .map(|(index, _)| {
                    Violation::at(
                        &file.path,
                        index + 1,
                        NAME,
                        "`.unwrap()` outside tests: handle the error, or \
                         `.expect(\"why it cannot fail\")`",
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
    fn an_unwrap_in_shipped_code_is_caught_and_not_in_tests_or_text() {
        let lib = "fn a() { x . unwrap (); }\n\
                   // x.unwrap() in a comment\n\
                   fn b() { log(\"never .unwrap()\"); }\n\
                   fn c() { x.unwrap_or(0); }\n\
                   #[cfg(test)]\nmod tests {\n    fn t() { x.unwrap(); }\n}\n";
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", lib),
                ("src/main.rs", "fn main() { y.unwrap(); }\n"),
                ("src/lib/tests.rs", "fn t() { x.unwrap(); }\n"),
                ("tests/it.rs", "fn t() { x.unwrap(); }\n"),
                ("examples/e.rs", "fn main() { x.unwrap(); }\n"),
                ("benches/b.rs", "fn main() { x.unwrap(); }\n"),
            ],
        );
        let found: Vec<(String, usize)> = check(&member)
            .into_iter()
            .map(|v| (v.path, v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/a/examples/e.rs".to_owned(), 1),
                ("crates/a/src/lib.rs".to_owned(), 1),
                ("crates/a/src/main.rs".to_owned(), 1),
            ]
        );
    }

    #[test]
    fn a_test_support_crate_does_not_unwrap() {
        let kit = krate(
            "crates/a-testkit",
            "a-testkit",
            &[("src/lib.rs", "fn f() { x.unwrap(); }\n")],
        );
        assert_eq!(check(&kit).len(), 1);
    }
}
