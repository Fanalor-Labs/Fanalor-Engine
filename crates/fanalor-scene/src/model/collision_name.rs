//! A node named for collision (stage 174): Godot's suffixes and Unreal's
//! prefixes, read from a model's node names.
//!
//! - **Godot's suffixes** — `-col`, `-convcol`, `-colonly`,
//!   `-convcolonly` — are matched as Godot documents them: in any case,
//!   after a `-`, `_` or `$` (`Rock-CONVCOL`, `Wall_col`).
//! - **Unreal's prefixes** — `UCX_`, `UBX_`, `USP_`, `UCP_` — are matched
//!   at the start of the name in any case, as UE5's Interchange importer
//!   finds them (`StartsWith`, which ignores case:
//!   `docs/decisions/174-a-models-collision-meshes-are-named-col-and-ucx.md`):
//!   `ubx_Box` is a box. A prefix is read before a suffix, so
//!   `UBX_Wall-col` is a box named `Wall-col`.
//!
//! What is left of the name is the entity's `Name`; the record's id stays
//! the node's path, suffix and prefix included.

/// What a node's name asks its mesh to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CollisionKind {
    /// `-col`: drawn, and its triangles collide.
    Triangles,
    /// `-convcol`: drawn, and the hull round it collides.
    Hull,
    /// `-colonly`: its triangles collide; never drawn.
    TrianglesOnly,
    /// `-convcolonly` or `UCX_`: its hull collides; never drawn.
    HullOnly,
    /// `UBX_`: a box fitted to its mesh's bounds; never drawn.
    Box,
    /// `USP_`: a sphere round its mesh's bounds; never drawn.
    Sphere,
    /// `UCP_`: a capsule along y fitted to its mesh's bounds; never drawn.
    Capsule,
}

impl CollisionKind {
    /// Whether the node's mesh is drawn as well as collided with.
    pub(crate) fn drawn(self) -> bool {
        matches!(self, Self::Triangles | Self::Hull)
    }
}

/// A node's name read for collision: what it asks for, and the name left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CollisionName<'a> {
    /// What the node's mesh becomes.
    pub(crate) kind: CollisionKind,
    /// The name without its suffix or prefix: the entity's `Name`.
    pub(crate) name: &'a str,
}

/// Unreal's prefixes, matched in any case.
const PREFIXES: [(&str, CollisionKind); 4] = [
    ("UCX_", CollisionKind::HullOnly),
    ("UBX_", CollisionKind::Box),
    ("USP_", CollisionKind::Sphere),
    ("UCP_", CollisionKind::Capsule),
];

/// Godot's suffixes, in lower case.
const SUFFIXES: [(&str, CollisionKind); 4] = [
    ("convcolonly", CollisionKind::HullOnly),
    ("colonly", CollisionKind::TrianglesOnly),
    ("convcol", CollisionKind::Hull),
    ("col", CollisionKind::Triangles),
];

/// What may stand between a name and Godot's suffix.
const SEPARATORS: &[u8; 3] = b"-_$";

/// `name` read for collision: `None` for a plain node.
pub(crate) fn parse(name: &str) -> Option<CollisionName<'_>> {
    let bytes = name.as_bytes();
    for (prefix, kind) in PREFIXES {
        let len = prefix.len();
        if bytes.len() >= len && bytes[..len].eq_ignore_ascii_case(prefix.as_bytes()) {
            // The prefix is ASCII, so `len` is a character boundary.
            return Some(CollisionName {
                kind,
                name: &name[len..],
            });
        }
    }
    for (suffix, kind) in SUFFIXES {
        let Some(at) = bytes.len().checked_sub(suffix.len() + 1) else {
            continue;
        };
        if SEPARATORS.contains(&bytes[at])
            && bytes[at + 1..].eq_ignore_ascii_case(suffix.as_bytes())
        {
            // The separator is ASCII, so `at` is a character boundary.
            return Some(CollisionName {
                kind,
                name: &name[..at],
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Option<(CollisionKind, &str)> {
        parse(name).map(|n| (n.kind, n.name))
    }

    #[test]
    fn each_suffix_and_prefix_is_read_and_stripped() {
        use CollisionKind::*;
        assert_eq!(read("Wall-col"), Some((Triangles, "Wall")));
        assert_eq!(read("Rock-convcol"), Some((Hull, "Rock")));
        assert_eq!(read("Floor-colonly"), Some((TrianglesOnly, "Floor")));
        assert_eq!(read("Hull-convcolonly"), Some((HullOnly, "Hull")));
        assert_eq!(read("UCX_Crate_01"), Some((HullOnly, "Crate_01")));
        assert_eq!(read("UBX_Box"), Some((Box, "Box")));
        assert_eq!(read("USP_Ball"), Some((Sphere, "Ball")));
        assert_eq!(read("UCP_Pole"), Some((Capsule, "Pole")));
        assert_eq!(read("Crate"), None);
        assert_eq!(read("Plain"), None);
    }

    #[test]
    fn suffixes_and_prefixes_in_any_case_prefixes_only_at_the_start() {
        use CollisionKind::*;
        assert_eq!(read("Rock-CONVCOL"), Some((Hull, "Rock")));
        assert_eq!(read("Wall_col"), Some((Triangles, "Wall")));
        assert_eq!(read("Wall$ColOnly"), Some((TrianglesOnly, "Wall")));
        assert_eq!(
            read("ubx_Box"),
            Some((Box, "Box")),
            "Interchange ignores case"
        );
        assert_eq!(read("Ucx_Crate"), Some((HullOnly, "Crate")));
        assert_eq!(read("Crate_UCX_01"), None, "a prefix starts the name");
        assert_eq!(
            read("UBX_Wall-col"),
            Some((Box, "Wall-col")),
            "prefix first"
        );
    }

    #[test]
    fn a_name_merely_ending_in_col_is_plain() {
        for plain in ["Protocol", "col", "-", "Carcol", "Wallcol", "Écol", "ÉCOL"] {
            assert_eq!(read(plain), None, "{plain}");
        }
        assert_eq!(read("-col"), Some((CollisionKind::Triangles, "")));
        assert_eq!(read("É-col"), Some((CollisionKind::Triangles, "É")));
    }
}
