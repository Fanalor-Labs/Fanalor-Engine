//! A crate's module tree, as far as the rules need it: the `mod name;`
//! declarations in a file and the file each one names, so a module is
//! known to belong to the library, a binary or the tests.

use super::source::{is_ident, Line};

/// The `mod name;` declarations in `lines` (not inline `mod name { … }`
/// modules): each one's 0-based line and name.
pub fn declarations(lines: &[Line]) -> Vec<(usize, String)> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| declared(&line.code).map(|name| (index, name)))
        .collect()
}

/// The module a line of code declares, if it is `mod name;` after any
/// attributes and visibility.
fn declared(code: &str) -> Option<String> {
    let mut rest = code.trim();
    // Attributes on the same line: `#[cfg(test)] mod fixture;`.
    while let Some(attribute) = rest.strip_prefix("#[") {
        let end = attribute.find(']')?;
        rest = attribute[end + 1..].trim_start();
    }
    if let Some(public) = rest.strip_prefix("pub") {
        rest = public.trim_start();
        if let Some(scoped) = rest.strip_prefix('(') {
            rest = scoped[scoped.find(')')? + 1..].trim_start();
        }
    }
    let name = rest.strip_prefix("mod ")?.trim_start();
    let name = name.strip_suffix(';')?.trim_end();
    (!name.is_empty() && name.chars().all(is_ident)).then(|| name.to_owned())
}

/// The files module `name`, declared in the file at `parent` (a path from
/// the crate's folder), may be in, in the order cargo tries them. A crate
/// root's and a `mod.rs`'s modules sit beside it; any other file's in the
/// folder named after it.
pub fn candidates(parent: &str, parent_is_root: bool, name: &str) -> [String; 2] {
    let (dir, file) = parent.rsplit_once('/').unwrap_or(("", parent));
    let base = if parent_is_root || file == "mod.rs" {
        dir.to_owned()
    } else {
        let stem = file.strip_suffix(".rs").unwrap_or(file);
        if dir.is_empty() {
            stem.to_owned()
        } else {
            format!("{dir}/{stem}")
        }
    };
    let joined = |tail: &str| {
        if base.is_empty() {
            tail.to_owned()
        } else {
            format!("{base}/{tail}")
        }
    };
    [
        joined(&format!("{name}.rs")),
        joined(&format!("{name}/mod.rs")),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::source::lines;
    use super::*;

    #[test]
    fn declarations_are_found_past_attributes_and_visibility() {
        let text = "mod a;\npub mod b;\npub(crate) mod c;\n#[cfg(test)] mod d;\n\
                    mod inline {}\n// mod e;\nlet s = \"mod f;\";\n";
        let found: Vec<String> = declarations(&lines(text))
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(found, ["a", "b", "c", "d"]);
    }

    #[test]
    fn a_module_file_sits_beside_a_root_and_under_any_other_file() {
        assert_eq!(
            candidates("src/lib.rs", true, "game"),
            ["src/game.rs", "src/game/mod.rs"]
        );
        assert_eq!(
            candidates("src/game.rs", false, "plugin"),
            ["src/game/plugin.rs", "src/game/plugin/mod.rs"]
        );
        assert_eq!(
            candidates("src/net/mod.rs", false, "udp"),
            ["src/net/udp.rs", "src/net/udp/mod.rs"]
        );
        assert_eq!(
            candidates("tests/bridge.rs", true, "common"),
            ["tests/common.rs", "tests/common/mod.rs"]
        );
    }
}
