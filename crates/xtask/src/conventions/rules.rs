//! The conventions `cargo xtask conventions` checks, one per file, each a
//! function from a member to the places it breaks the rule.
//! `docs/CONVENTIONS.md` says what each one is for.

mod allow_comment;
mod crate_affix;
mod crate_doc;
mod lib_logic;
mod missing_docs;
mod mod_rs;
mod module_size;
mod package_name;
mod pinned_version;
mod print;
mod unwrap;

use super::krate::Crate;
use super::violation::Violation;

/// A rule: every place a member breaks it.
pub type Rule = fn(&Crate) -> Vec<Violation>;

/// Every rule, by name, in the order a member is checked.
pub const RULES: [(&str, Rule); 11] = [
    (package_name::NAME, package_name::check),
    (crate_affix::NAME, crate_affix::check),
    (pinned_version::NAME, pinned_version::check),
    (crate_doc::NAME, crate_doc::check),
    (missing_docs::NAME, missing_docs::check),
    (lib_logic::NAME, lib_logic::check),
    (mod_rs::NAME, mod_rs::check),
    (module_size::NAME, module_size::check),
    (unwrap::NAME, unwrap::check),
    (print::NAME, print::check),
    (allow_comment::NAME, allow_comment::check),
];
