//! `allow-comment`: a lint is allowed only where it is wrong, and a `//`
//! comment on the attribute or right above it says why. A crate-wide
//! `#![allow]` in `lib.rs` or `main.rs` is never the answer: allow the one
//! item. (`#[expect(…, reason = "…")]` carries its own why.)

use crate::conventions::krate::{Crate, RustFile};
use crate::conventions::source::Line;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "allow-comment";

/// Each `#[allow(…)]` in the member with no comment saying why, and each
/// `#![allow(…)]` that covers a whole crate.
pub fn check(krate: &Crate) -> Vec<Violation> {
    let mut found = Vec::new();
    for file in &krate.files {
        let root = file.is_crate_root(krate);
        let mut depth = 0i64;
        for (index, line) in file.lines.iter().enumerate() {
            let code = line.code.as_str();
            if code.contains("#![allow(") && root && depth == 0 {
                found.push(Violation::at(
                    &file.path,
                    index + 1,
                    NAME,
                    "`#![allow]` for the whole crate: allow the one item, with a comment",
                ));
            } else if (code.contains("#[allow(") || code.contains("#![allow("))
                && !explained(file, index)
            {
                found.push(Violation::at(
                    &file.path,
                    index + 1,
                    NAME,
                    "`#[allow]` with no `//` comment on it or above it saying why",
                ));
            }
            depth += braces(code);
        }
    }
    found
}

/// Whether the attribute starting on line `index` has a `//` comment on one
/// of its own lines or on the lines right above it, past any other
/// attributes. A doc comment is the item's, not the allow's.
fn explained(file: &RustFile, index: usize) -> bool {
    let lines = &file.lines;
    let attribute_end = (index..lines.len())
        .find(|&i| lines[i].code.contains(']'))
        .unwrap_or(index);
    if lines[index..=attribute_end].iter().any(|line| line.comment) {
        return true;
    }
    for line in lines[..index].iter().rev() {
        if line.comment {
            return true;
        }
        if !is_attribute(line) {
            return false;
        }
    }
    false
}

fn is_attribute(line: &Line) -> bool {
    let code = line.code.trim_start();
    code.starts_with("#[") || code.starts_with("#![")
}

/// How much `code` opens braces, less what it closes.
fn braces(code: &str) -> i64 {
    code.chars()
        .map(|c| match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn an_allow_needs_a_comment_and_a_crate_wide_one_is_refused() {
        let lib = "\
#![allow(dead_code)]
mod x;
// A deprecated alias, kept for one release.
#[allow(deprecated)]
pub use x::Old;
/// A doc comment does not say why.
#[allow(clippy::too_many_arguments)]
fn f() {}
#[allow(unused)] // the reason, beside it
fn g() {}
// The reason, above other attributes.
#[inline]
#[allow(unused)]
fn h() {}
mod inner {
    // Generated names.
    #![allow(missing_docs)]
}
";
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/lib.rs", lib),
                (
                    "src/x.rs",
                    "#![allow(unused)]\n#[allow(\n    unused, // why\n)]\nfn y() {}\n",
                ),
            ],
        );
        let found: Vec<(String, usize)> = check(&member)
            .into_iter()
            .map(|v| (v.path, v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/a/src/lib.rs".to_owned(), 1),
                ("crates/a/src/lib.rs".to_owned(), 7),
                ("crates/a/src/x.rs".to_owned(), 1),
            ]
        );
    }
}
