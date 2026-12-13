//! `mod-rs`: a module with children is `foo.rs` beside `foo/`, never
//! `foo/mod.rs`, so no two open files are called `mod.rs`. The one place
//! `mod.rs` stays is `tests/<dir>/mod.rs` (and `benches/<dir>/mod.rs`):
//! helpers integration tests (or benchmarks) share, which cargo would
//! otherwise build as a target of their own.

use crate::conventions::krate::Crate;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "mod-rs";

/// Each `mod.rs` of the member outside `tests/<dir>/` and `benches/<dir>/`.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .files
        .iter()
        .filter(|file| file.name() == "mod.rs")
        .filter(|file| {
            let parts: Vec<&str> = file.local.split('/').collect();
            !(parts.len() == 3 && matches!(parts[0], "tests" | "benches"))
        })
        .map(|file| {
            Violation::at(
                &file.path,
                1,
                NAME,
                "a `mod.rs`: make it `<folder>.rs` beside the folder",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn only_a_shared_test_helper_is_a_mod_rs() {
        let member = krate(
            "crates/a",
            "a",
            &[
                ("src/net/mod.rs", ""),
                ("tests/common/mod.rs", ""),
                ("benches/common/mod.rs", ""),
                ("tests/deep/er/mod.rs", ""),
            ],
        );
        let found: Vec<String> = check(&member).into_iter().map(|v| v.path).collect();
        assert_eq!(
            found,
            ["crates/a/src/net/mod.rs", "crates/a/tests/deep/er/mod.rs"]
        );
    }
}
