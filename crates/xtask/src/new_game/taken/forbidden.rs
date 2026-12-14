//! The names no game can take in any workspace: cargo's, Windows's and
//! Rust's.

/// Names cargo forbids a binary target, as its build directory's own
/// folders: cargo 1.100 refuses the manifest ("the binary target name
/// `deps` is forbidden, it conflicts with cargo's build directory names"),
/// and a member it refuses fails every command in the workspace. Checked
/// against it one by one: `debug`, `release`, `doc` and `target` are
/// allowed.
pub(super) const CARGO_BUILD_DIRECTORIES: [&str; 4] = ["build", "deps", "examples", "incremental"];

/// Windows's device names, lowercase: no file or folder can be called one,
/// with any extension and in any case (`games/con`, `con.exe`). `COM0` and
/// `LPT0` are on Microsoft's list too.
pub(super) fn windows_devices() -> impl Iterator<Item = String> {
    let ports = ["com", "lpt"]
        .into_iter()
        .flat_map(|port| (0..=9).map(move |n| format!("{port}{n}")));
    ["con", "prn", "aux", "nul"]
        .into_iter()
        .map(str::to_owned)
        .chain(ports)
}

/// Rust's strict keywords a game's name can spell — lowercase, without
/// `_` — as the Reference lists them for edition 2024 (`_` and `Self` it
/// cannot spell; `Self` as a type is refused by the template's reserved
/// names). A game's library is named by its crate ident (`my_game`) in its
/// binary and tests (`use my_game::…`), so one called `fn` does not parse
/// there, and `self`, `super` and `crate` name another module: only that
/// game fails to build, and with it `cargo build --workspace`.
pub(super) const RUST_KEYWORDS: [&str; 37] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while",
];

/// Rust's reserved keywords, unused by the language but refused as an
/// identifier all the same, of every edition up to 2024: `try` since
/// 2018, `gen` since 2024. A game inherits the workspace's edition, so a
/// `gen` that builds in 2021 would stop building the day the workspace
/// moves to 2024. Weak keywords (`union`, `raw`, `safe`, `macro_rules`)
/// are identifiers as a path's first segment, and are free.
pub(super) const RUST_RESERVED_KEYWORDS: [&str; 14] = [
    "abstract", "become", "box", "do", "final", "gen", "macro", "override", "priv", "try",
    "typeof", "unsized", "virtual", "yield",
];

/// The crates of Rust's built-in library a program names without a
/// dependency: `std` and `core` in every crate's scope, `alloc` and
/// `proc_macro` by an `extern crate`, `test` by every test's harness. A
/// game's library of one of these names is passed by that name to its
/// binary and tests, and stands for the built-in one there: `std` and
/// `test` do not build at all (`std::path` and the harness's
/// `test::test_main_env_args` are not found), `core`, `alloc` and
/// `proc_macro` stop building at the first `core::mem` or `alloc::vec`
/// there, or a dependency's macro expanding to `::core::…`. The rest of the
/// sysroot (`libc`, `hashbrown`, `compiler_builtins`, …) stable Rust
/// cannot name, and a game of their name builds.
pub(super) const BUILT_IN_CRATES: [&str; 5] = ["std", "core", "alloc", "proc_macro", "test"];
