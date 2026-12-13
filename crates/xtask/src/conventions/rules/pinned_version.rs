//! `pinned-version`: a member names its dependencies; their versions live
//! once, in the root's `[workspace.dependencies]`, or the workspace ends up
//! compiling two copies of one crate.

use crate::conventions::krate::Crate;
use crate::conventions::manifest::line_of;
use crate::conventions::violation::Violation;

/// The rule's name, as a violation prints it.
pub const NAME: &str = "pinned-version";

/// Each dependency entry in the member's manifest that writes a version.
pub fn check(krate: &Crate) -> Vec<Violation> {
    krate
        .manifest
        .pinned
        .iter()
        .map(|pinned| {
            Violation::at(
                &krate.manifest_path(),
                line_of(&krate.manifest_text, &pinned.name),
                NAME,
                format!(
                    "`{}` in [{}] writes a version: move it to the root's \
                     [workspace.dependencies] and write `{}.workspace = true`",
                    pinned.name, pinned.table, pinned.name
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conventions::krate::Crate;

    #[test]
    fn a_version_in_a_member_is_caught_and_a_workspace_one_is_not() {
        let manifest = "[package]\nname = \"a\"\n\n[dependencies]\nlog.workspace = true\n\
                        glam = \"0.30\"\n";
        let krate = Crate::new("crates/a", manifest.to_owned(), Vec::new()).expect("parses");
        let found = check(&krate);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].line, 6);
        assert!(found[0].message.contains("`glam` in [dependencies]"));
    }
}
