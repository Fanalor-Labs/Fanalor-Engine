//! `allow-comment`: a lint is allowed only where it is wrong, and a `//`
//! comment says why — on the attribute's line, or a comment block right
//! above it (past other attributes). `#[cfg_attr(…, allow(…))]` is an
//! allow too; `#[expect(…)]` explains itself with `reason = "…"`, or takes a
//! comment like an allow. A crate-wide `#![allow]` in `lib.rs` or `main.rs`
//! is never the answer: allow the one item.

use crate::conventions::krate::{Crate, RustFile};
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "allow-comment";

/// What an attribute does to a lint.
#[derive(Clone, Copy, PartialEq)]
enum Lint {
    /// `allow(…)`, bare or under `cfg_attr`.
    Allow,
    /// `expect(…)` with no `reason`.
    Unreasoned,
}

/// An attribute in a file: where it is and what its text is.
struct Attribute {
    /// The line it starts on.
    first: usize,
    /// The line its closing `]` is on.
    last: usize,
    /// `#![…]` rather than `#[…]`.
    inner: bool,
    /// It is the first code on its line.
    leads: bool,
    /// What is between its brackets, whitespace taken out.
    text: String,
}

/// Each `#[allow(…)]` (or reasonless `#[expect(…)]`) in the member with no
/// comment saying why, and each `#![allow(…)]` that covers a whole crate.
pub fn check(krate: &Crate) -> Vec<Violation> {
    let mut found = Vec::new();
    for file in &krate.files {
        let root = file.is_crate_root(krate);
        let attributes = attributes(file);
        let mut on_attribute = vec![false; file.lines.len()];
        for attribute in attributes.iter().filter(|attribute| attribute.leads) {
            on_attribute[attribute.first..=attribute.last].fill(true);
        }
        let mut depth = 0i64;
        let mut line = 0;
        for attribute in &attributes {
            while line < attribute.first {
                depth += braces(&file.lines[line].code);
                line += 1;
            }
            let Some(lint) = lint(&attribute.text) else {
                continue;
            };
            let message = if lint == Lint::Allow && attribute.inner && root && depth == 0 {
                "`#![allow]` for the whole crate: allow the one item, with a comment"
            } else if explained(file, attribute, &on_attribute) {
                continue;
            } else if lint == Lint::Allow {
                "`#[allow]` with no `//` comment on it or above it saying why"
            } else {
                "`#[expect]` with no `reason = \"…\"` and no `//` comment saying why"
            };
            found.push(Violation::at(
                &file.path,
                attribute.first + 1,
                NAME,
                message,
            ));
        }
    }
    found
}

/// Every attribute in `file`, in order.
fn attributes(file: &RustFile) -> Vec<Attribute> {
    let lines = &file.lines;
    let mut found = Vec::new();
    for (first, line) in lines.iter().enumerate() {
        let code = line.code.as_str();
        let mut from = 0;
        while let Some(at) = code[from..].find('#').map(|at| at + from) {
            from = at + 1;
            let rest = &code[at + 1..];
            let inner = rest.starts_with('!');
            let rest = if inner { &rest[1..] } else { rest };
            if !rest.starts_with('[') {
                continue;
            }
            let leads = code[..at].trim().is_empty();
            // The text from the `[`, then on through the lines after it,
            // until the brackets balance.
            let mut text = String::new();
            let mut depth = 0usize;
            let tail = std::iter::once((first, rest))
                .chain((first + 1..lines.len()).map(|i| (i, lines[i].code.as_str())));
            'lines: for (index, part) in tail {
                for c in part.chars() {
                    match c {
                        '[' | '(' | '{' => depth += 1,
                        ']' | ')' | '}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    if depth == 0 {
                        found.push(Attribute {
                            first,
                            last: index,
                            inner,
                            leads,
                            text: text[1..].to_owned(),
                        });
                        break 'lines;
                    }
                    if !c.is_whitespace() {
                        text.push(c);
                    }
                }
            }
        }
    }
    found
}

/// What an attribute's text (whitespace taken out) does to a lint, when it
/// is an allow or a reasonless expect.
fn lint(text: &str) -> Option<Lint> {
    if text.starts_with("allow(") {
        Some(Lint::Allow)
    } else if text.starts_with("expect(") {
        (!text.contains("reason=")).then_some(Lint::Unreasoned)
    } else {
        let list = text.strip_prefix("cfg_attr(")?.strip_suffix(')')?;
        top_level(list).skip(1).filter_map(lint).next()
    }
}

/// The comma-separated parts of `list`, splitting only outside brackets.
fn top_level(list: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in list.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&list[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&list[start..]);
    parts.into_iter()
}

/// Whether `attribute` has a `//` comment on one of its own lines, or a
/// block of whole-line `//` comments right above it, past any other
/// attributes, that is prose and not code commented out. A doc comment is
/// the item's, not the allow's; a trailing comment on other code is that
/// code's.
fn explained(file: &RustFile, attribute: &Attribute, on_attribute: &[bool]) -> bool {
    let lines = &file.lines;
    if lines[attribute.first..=attribute.last]
        .iter()
        .any(|line| line.comment)
    {
        return true;
    }
    let mut prose = false;
    for (index, line) in lines[..attribute.first].iter().enumerate().rev() {
        let text = line.text.trim();
        let whole_comment =
            line.code.trim().is_empty() && line.comment && !line.doc && text.starts_with("//");
        if whole_comment {
            prose |= !is_commented_out(&text[2..]);
        } else if prose || !on_attribute[index] {
            break;
        }
    }
    prose
}

/// Whether a comment's text after `//` reads as code set aside: a statement,
/// a brace, an attribute.
fn is_commented_out(comment: &str) -> bool {
    let comment = comment.trim();
    comment.ends_with([';', '{', '}']) || comment.starts_with("#[") || comment.starts_with("#![")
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

    fn violations(lib: &str) -> Vec<usize> {
        let member = krate("crates/a", "a", &[("src/lib.rs", lib)]);
        check(&member).into_iter().map(|v| v.line).collect()
    }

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

    #[test]
    fn only_a_comment_of_its_own_explains_an_allow() {
        let lib = "\
fn a() {
    let b = 1; // the count
    #[allow(unused)]
    let c = 2;
    // let d = c;
    #[allow(unused)]
    let e = 3;
    // Kept for the next stage,
    // until its caller lands.
    #[rustfmt::skip]
    #[allow(unused)]
    let f = 4;
    // Why, then a blank line.

    #[allow(unused)]
    let g = 5;
}
";
        assert_eq!(violations(lib), [3, 6, 15]);
    }

    #[test]
    fn a_cfg_attr_allow_is_an_allow() {
        let lib = "\
#[cfg_attr(windows, allow(dead_code))]
fn a() {}
// Unused on the web.
#[cfg_attr(target_arch = \"wasm32\", allow(dead_code, unused_imports))]
mod b;
#[cfg_attr(test, derive(Debug))]
struct C;
#![cfg_attr(unix, allow(unused))]
";
        assert_eq!(violations(lib), [1, 8]);
    }

    #[test]
    fn an_expect_needs_a_reason_or_a_comment() {
        let lib = "\
#[expect(dead_code)]
fn a() {}
#[expect(dead_code, reason = \"kept for the next stage\")]
fn b() {}
#[expect(
    clippy::disallowed_methods,
    reason = \"the one poll\"
)]
fn c() {}
// Kept for the next stage.
#[expect(dead_code)]
fn d() {}
#[cfg_attr(unix, expect(dead_code))]
fn e() {}
";
        assert_eq!(violations(lib), [1, 13]);
    }
}
