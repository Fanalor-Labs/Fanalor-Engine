//! Rust's own names: its keywords and its built-in library's crates.

use super::*;

/// The Reference's strict keywords of edition 2024 a game's name can spell
/// (not `_`, not `Self`), written out here apart from the list `new-game`
/// reads.
const STRICT: [&str; 37] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while",
];

/// The Reference's reserved keywords of edition 2024, `try` (2018) and
/// `gen` (2024) among them.
const RESERVED: [&str; 14] = [
    "abstract", "become", "box", "do", "final", "gen", "macro", "override", "priv", "try",
    "typeof", "unsized", "virtual", "yield",
];

/// The built-in library's crates a program names without a dependency:
/// the game's name, and its crate's.
const BUILT_IN: [(&str, &str); 5] = [
    ("std", "std"),
    ("core", "core"),
    ("alloc", "alloc"),
    ("proc-macro", "proc_macro"),
    ("test", "test"),
];

#[test]
fn rust_s_keywords_and_built_in_crates_are_refused_in_both_dimensions() {
    let taken = Taken::always();
    let mut refused = 0;
    for dimension in [Dimension::D2, Dimension::D3] {
        let root = scratch_workspace();
        for (keywords, kind) in [
            (STRICT.as_slice(), "the Rust keyword"),
            (&RESERVED, "the reserved Rust keyword"),
        ] {
            for name in keywords {
                // Well-formed: only what it collides with refuses it.
                let names = Names::new(name, None).expect("a well-formed name");
                let error = create(&root, &names, dimension, &taken).expect_err(name);
                let says = format!(
                    "`{name}` is taken by {kind} `{name}`, by which the game's binary and tests could not name its library (`use {name}::…`); "
                );
                assert!(error.starts_with(&says), "{dimension:?}: {error}");
                refused += 1;
            }
        }
        for (name, krate) in BUILT_IN {
            let names = Names::new(name, None).expect("a well-formed name");
            assert_eq!(names.krate, krate);
            let error = create(&root, &names, dimension, &taken).expect_err(name);
            let says = format!(
                "`{name}` is taken by the crate `{krate}` of Rust's built-in library, which the game's library would stand for in its binary and tests; "
            );
            assert!(error.starts_with(&says), "{dimension:?}: {error}");
            refused += 1;
        }
        assert!(
            !root.join("games").exists(),
            "{dimension:?}: a refused name writes nothing"
        );
    }
    assert_eq!(refused, 2 * (37 + 14 + 5));
    // The whole sentence, once.
    let error = taken.refuses("fn").expect_err("fn");
    assert_eq!(
        error,
        "`fn` is taken by the Rust keyword `fn`, by which the game's binary and tests could not name its library (`use fn::…`); a game of that name would clash with it in the workspace's build, so choose another"
    );
    // And by what this workspace takes, which is read with them.
    let workspace = Taken::read(&workspace()).expect("cargo metadata of this workspace");
    for name in ["fn", "self", "gen", "std", "test", "proc-macro"] {
        assert!(workspace.refuses(name).is_err(), "{name}");
    }
}

#[test]
fn names_that_only_look_like_rust_s_are_made_in_both_dimensions() {
    // Against what any workspace takes: `libc` and `hashbrown` are in this
    // one's Cargo.lock, and refused for that.
    let taken = Taken::always();
    let near = [
        // Keywords and crates inside a longer name.
        "fn2",
        "my-std",
        "test-game",
        "selfie",
        "core-wars",
        "async-game",
        "gen-z",
        "type1",
        // Weak keywords: identifiers as a path's first segment.
        "union",
        "raw",
        "safe",
        "macro-rules",
        // Sysroot crates stable Rust cannot name.
        "libc",
        "hashbrown",
        "compiler-builtins",
        "panic-unwind",
    ];
    let mut made = 0;
    for dimension in [Dimension::D2, Dimension::D3] {
        let root = scratch_workspace();
        for name in near {
            let names = Names::new(name, None).expect("a well-formed name");
            let dir = create(&root, &names, dimension, &taken)
                .unwrap_or_else(|e| panic!("{dimension:?} {name}: {e}"));
            assert!(dir.join("Cargo.toml").is_file(), "{name}");
            made += 1;
        }
    }
    assert_eq!(made, 2 * 16);
}
