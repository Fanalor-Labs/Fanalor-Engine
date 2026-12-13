//! `crate-doc`: every crate root — `lib.rs`, `main.rs`, a binary under
//! `src/bin/` — opens with a `//!` header that says what the crate or the
//! binary is.

use crate::conventions::krate::Crate;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "crate-doc";

/// Each crate root of the member whose first line that is not blank is
/// not a `//!` comment.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.is_crate_root(krate))
        .filter_map(|file| {
            let first = file
                .lines
                .iter()
                .position(|line| !line.text.trim().is_empty());
            let headed = first.is_some_and(|i| file.lines[i].text.trim_start().starts_with("//!"));
            (!headed).then(|| {
                Violation::at(
                    &file.path,
                    first.map_or(1, |i| i + 1),
                    NAME,
                    "a crate root opens with a `//!` header saying what it is",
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
    fn a_root_without_a_header_is_caught_and_a_module_is_not_asked() {
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", "\n//! A.\nmod x;\n"),
                ("src/x.rs", "fn f() {}\n"),
                ("src/main.rs", "use a::x;\n"),
                ("src/bin/tool.rs", "/// Not a crate doc.\nfn main() {}\n"),
            ],
        );
        let found: Vec<(String, usize)> = check(&member)
            .into_iter()
            .map(|v| (v.path, v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/a/src/bin/tool.rs".to_owned(), 1),
                ("crates/a/src/main.rs".to_owned(), 1),
            ]
        );
        let empty = krate("crates/b", "b", &[("src/lib.rs", "")]);
        assert_eq!(check(&empty).len(), 1);
    }
}
