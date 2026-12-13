//! `package-name`: a member's folder and its package are one string, so a
//! rename is one `git mv` and one `Cargo.toml` line.

use crate::conventions::krate::Crate;
use crate::conventions::manifest::line_of;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "package-name";

/// The member's package, when it is not named as its folder.
pub fn check(krate: &Crate) -> Vec<Violation> {
    let package = &krate.manifest.package;
    if package == krate.folder() {
        return Vec::new();
    }
    vec![Violation::at(
        &krate.manifest_path(),
        line_of(&krate.manifest_text, "name"),
        NAME,
        format!(
            "package `{package}` is in folder `{}`: name one after the other",
            krate.folder()
        ),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::fixture::krate;

    #[test]
    fn a_package_named_unlike_its_folder_is_caught() {
        assert!(check(&krate("games/platformer", "platformer", &[])).is_empty());
        let found = check(&krate("games/platformer", "fanalor-platformer", &[]));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "games/platformer/Cargo.toml");
        assert_eq!(found[0].line, 2);
    }
}
