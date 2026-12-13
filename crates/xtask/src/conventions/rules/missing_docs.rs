//! `missing-docs`: every library root sets `#![warn(missing_docs)]`, so
//! clippy's `-D warnings` fails on a public item with no doc comment.

use crate::conventions::krate::{Crate, Role};
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "missing-docs";

/// The attribute every library root holds, whitespace taken out.
const ATTRIBUTE: &str = "#![warn(missing_docs)]";

/// The member's library root, when it does not warn on missing docs.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.role == Role::Library && file.is_crate_root(krate))
        .filter(|file| {
            !file.lines.iter().any(|line| {
                let code: String = line.code.chars().filter(|c| !c.is_whitespace()).collect();
                code == ATTRIBUTE
            })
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
}
