//! `crate-affix`: no package carries a `-rs` or `rust-` affix; every crate
//! here is Rust.

use crate::conventions::krate::Crate;
use crate::conventions::manifest::line_of;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "crate-affix";

/// The member's package, when one of its words is `rs` or `rust`.
pub fn check(krate: &Crate) -> Vec<Violation> {
    let package = &krate.manifest.package;
    let affixed = package
        .split(['-', '_'])
        .any(|word| word == "rs" || word == "rust");
    if !affixed {
        return Vec::new();
    }
    vec![Violation::at(
        &krate.manifest_path(),
        line_of(&krate.manifest_text, "name"),
        NAME,
        format!("package `{package}` says `rs` or `rust`: drop it"),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn an_rs_or_rust_word_is_caught_but_not_inside_a_word() {
        for affixed in ["fanalor-rs", "rust-audio", "net-rs-utils"] {
            assert_eq!(
                check(&krate("crates/x", affixed, &[])).len(),
                1,
                "{affixed}"
            );
        }
        for plain in ["fanalor-render", "trust-store", "rustic", "hrs"] {
            assert!(check(&krate("crates/x", plain, &[])).is_empty(), "{plain}");
        }
    }
}
