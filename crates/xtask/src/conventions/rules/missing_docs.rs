//! `missing-docs`: every library root sets `#![warn(missing_docs)]`, so
//! clippy's `-D warnings` fails on a public item with no doc comment.
//! `deny` or `forbid` serves as well, and the lint may share its list.

use crate::conventions::krate::{Crate, Role};
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "missing-docs";

/// The levels that make a missing doc fail under `-D warnings`.
const LEVELS: [&str; 3] = ["warn", "deny", "forbid"];

/// The lint every library root raises.
const LINT: &str = "missing_docs";

/// The member's library root, when it does not warn on missing docs.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.role == Role::Library && file.is_crate_root(krate))
        .filter(|file| {
            let code: String = file
                .non_test()
                .flat_map(|(_, line)| line.code.chars())
                .filter(|c| !c.is_whitespace())
                .collect();
            !raises_lint(&code)
        })
        .map(|file| {
            Violation::at(
                &file.path,
                1,
                NAME,
                "a library root without `#![warn(missing_docs)]`: add it after the crate doc",
            )
        })
        .collect()
}

/// Whether `code` (whitespace taken out) holds an inner attribute that
/// warns on, denies or forbids [`LINT`].
fn raises_lint(code: &str) -> bool {
    code.match_indices("#![").any(|(at, _)| {
        let rest = &code[at + 3..];
        LEVELS.iter().any(|level| {
            rest.strip_prefix(level)
                .and_then(|rest| rest.strip_prefix('('))
                .and_then(|rest| rest.split_once(")]"))
                .is_some_and(|(list, _)| list.split(',').any(|lint| lint == LINT))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn a_library_without_the_warning_is_caught_and_a_binary_is_not_asked() {
        let warned = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", "//! A.\n\n#![warn(missing_docs)]\n"),
                ("src/main.rs", "//! The binary.\nfn main() {}\n"),
            ],
        );
        assert!(check(&warned).is_empty());
        let bare = krate(
            "games/g",
            "g",
            &[("src/lib.rs", "//! G.\n// #![warn(missing_docs)]\n")],
        );
        let found = check(&bare);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "games/g/src/lib.rs");
    }

    #[test]
    fn deny_forbid_and_a_shared_list_serve() {
        for root in [
            "#![deny(missing_docs)]\n",
            "#![forbid(missing_docs)]\n",
            "#![warn(missing_debug_implementations, missing_docs)]\n",
            "#![warn(\n    missing_docs,\n    unreachable_pub,\n)]\n",
        ] {
            let member = krate("crates/a", "a", &[("src/lib.rs", root)]);
            assert!(check(&member).is_empty(), "{root}");
        }
        for root in [
            "#![allow(missing_docs)]\n",
            "#![warn(missing_docs_in_private_items)]\n",
            "#[cfg(test)]\nmod t {\n    #![warn(missing_docs)]\n}\n",
        ] {
            let member = krate("crates/a", "a", &[("src/lib.rs", root)]);
            assert_eq!(check(&member).len(), 1, "{root}");
        }
    }
}
