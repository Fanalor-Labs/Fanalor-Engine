//! A node named for collision (stage 174): Godot's suffixes and Unreal's
//! prefixes, read from a model's node names.
//!
//! - **Godot's suffixes** — `-col`, `-convcol`, `-colonly`,
//!   `-convcolonly` — are matched as Godot documents them: in any case,
//!   after a `-`, `_` or `$` (`Rock-CONVCOL`, `Wall_col`). Digits, spaces,
//!   dots and underscores after the suffix — Blender's numbering of a
//!   duplicate, `Wall-col.001` — are set aside first and put back on the
//!   name left (`Wall.001`), as Godot's `_teststr` and `_fixstr` do.
//! - **Unreal's prefixes** — `UCX_`, `UBX_`, `USP_`, `UCP_` — are matched
//!   at the start of the name in any case, as UE5's Interchange importer
//!   finds them (`StartsWith`, which ignores case:
//!   `docs/decisions/174-a-models-collision-meshes-are-named-col-and-ucx.md`):
//!   `ubx_Box` is a box. A prefix is read before a suffix, so
//!   `UBX_Wall-col` is a box named `Wall-col`.
//!
//! What is left of the name is the entity's `Name` (unless a sibling holds
//! it: [`super::node_names`]); the record's id stays the node's path,
//! suffix and prefix included.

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollisionName {
    /// What the node's mesh becomes.
    pub(crate) kind: CollisionKind,
    /// The name without its suffix or prefix: the entity's `Name`.
    pub(crate) name: String,
    /// Whether an Unreal prefix named it: such a node is one of a render
    /// mesh's own collision meshes ([`super::node_names`]).
    pub(crate) prefixed: bool,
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

/// What may follow Godot's suffix and is set aside before it is looked
/// for: an art tool's numbering of a duplicate (`.001`, `1`, `_2`).
fn numbering(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b' ' | b'.' | b'_')
}

/// `name` read for collision: `None` for a plain node.
pub(crate) fn parse(name: &str) -> Option<CollisionName> {
    let bytes = name.as_bytes();
    for (prefix, kind) in PREFIXES {
        let len = prefix.len();
        if bytes.len() >= len && bytes[..len].eq_ignore_ascii_case(prefix.as_bytes()) {
            // The prefix is ASCII, so `len` is a character boundary.
            return Some(CollisionName {
                kind,
                name: name[len..].to_owned(),
                prefixed: true,
            });
        }
    }
    let end = bytes.len() - bytes.iter().rev().take_while(|&&b| numbering(b)).count();
    let (stem, tail) = (&bytes[..end], &name[end..]);
    for (suffix, kind) in SUFFIXES {
        let Some(at) = stem.len().checked_sub(suffix.len() + 1) else {
            continue;
        };
        if SEPARATORS.contains(&stem[at]) && stem[at + 1..].eq_ignore_ascii_case(suffix.as_bytes())
        {
            // The separator is ASCII, so `at` is a character boundary.
            return Some(CollisionName {
                kind,
                name: format!("{}{tail}", &name[..at]),
                prefixed: false,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Option<(CollisionKind, String)> {
        parse(name).map(|n| (n.kind, n.name))
    }

    fn is(kind: CollisionKind, name: &str) -> Option<(CollisionKind, String)> {
        Some((kind, name.to_owned()))
    }

    #[test]
    fn each_suffix_and_prefix_is_read_and_stripped() {
        use CollisionKind::*;
        assert_eq!(read("Wall-col"), is(Triangles, "Wall"));
        assert_eq!(read("Rock-convcol"), is(Hull, "Rock"));
        assert_eq!(read("Floor-colonly"), is(TrianglesOnly, "Floor"));
        assert_eq!(read("Hull-convcolonly"), is(HullOnly, "Hull"));
        assert_eq!(read("UCX_Crate_01"), is(HullOnly, "Crate_01"));
        assert_eq!(read("UBX_Box"), is(Box, "Box"));
        assert_eq!(read("USP_Ball"), is(Sphere, "Ball"));
        assert_eq!(read("UCP_Pole"), is(Capsule, "Pole"));
        assert_eq!(read("Crate"), None);
        assert_eq!(read("Plain"), None);
        assert!(parse("UBX_Box").is_some_and(|n| n.prefixed));
        assert!(parse("Wall-col").is_some_and(|n| !n.prefixed));
    }

    #[test]
    fn suffixes_and_prefixes_in_any_case_prefixes_only_at_the_start() {
        use CollisionKind::*;
        assert_eq!(read("Rock-CONVCOL"), is(Hull, "Rock"));
        assert_eq!(read("Wall_col"), is(Triangles, "Wall"));
        assert_eq!(read("Wall$ColOnly"), is(TrianglesOnly, "Wall"));
        assert_eq!(read("ubx_Box"), is(Box, "Box"), "Interchange ignores case");
        assert_eq!(read("Ucx_Crate"), is(HullOnly, "Crate"));
        assert_eq!(read("Crate_UCX_01"), None, "a prefix starts the name");
        assert_eq!(read("UBX_Wall-col"), is(Box, "Wall-col"), "prefix first");
    }

    #[test]
    fn blenders_numbering_after_a_suffix_is_set_aside_and_kept() {
        use CollisionKind::*;
        assert_eq!(read("Wall-col.001"), is(Triangles, "Wall.001"));
        assert_eq!(read("Wall-col1"), is(Triangles, "Wall1"));
        assert_eq!(read("Wall-col_2"), is(Triangles, "Wall_2"));
        assert_eq!(read("Rock-convcolonly.012"), is(HullOnly, "Rock.012"));
        assert_eq!(read("Wall-col 3"), is(Triangles, "Wall 3"));
        assert_eq!(read("Wall.001"), None);
        assert_eq!(read("Protocol.001"), None);
    }

    #[test]
    fn a_name_merely_ending_in_col_is_plain() {
        for plain in [
            "Protocol", "col", "-", "Carcol", "Wallcol", "Écol", "ÉCOL", "", "007",
        ] {
            assert_eq!(read(plain), None, "{plain}");
        }
        assert_eq!(read("-col"), is(CollisionKind::Triangles, ""));
        assert_eq!(read("É-col"), is(CollisionKind::Triangles, "É"));
    }
}
