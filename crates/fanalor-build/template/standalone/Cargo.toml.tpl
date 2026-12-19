# {{title}}: the game, its editor, its build tasks and its MCP server — one
# workspace, so that the editor and the game's library it loads are one
# build (the editor's stamp refuses a library built anywhere else).
#
# The engine is every `fanalor-*` line below, all at one {{engine_kind}}. To
# upgrade it: {{engine_move}};
# then `cargo xtask migrate`, build, and follow the changelog's "Migrating
# from" (README.md, "Upgrading the engine"). Not `cargo update`: it moves
# every crate past the versions the release was tested with.
[workspace]
resolver = "2"
members = ["game", "editor", "xtask", "mcp"]
# A plain `cargo build`, `test` or `run` builds the game and its editor
# together, as the editor's stamp asks. `--workspace` builds the tools too
# (xtask, mcp), which turn on engine features the editor is built without;
# the editor then rebuilds the game with itself when it opens it.
default-members = ["game", "editor"]

[workspace.package]
version = "0.1.0"
edition = "{{edition}}"
# Yours to choose; `publish = false` keeps every crate here off crates.io.
license = "LicenseRef-Proprietary"

[workspace.dependencies]
# The engine.
{{engine_dependencies}}
# Third-party crates, at the versions and features the engine's own root
# Cargo.toml gives them.
{{dependencies}}
# The engine's profiles: a dependency's profiles do not apply to the
# workspace that builds it, so these are the engine's, copied. `dev` builds
# the engine optimised (wgpu is painfully slow at opt-level 0); `dist` is
# what `cargo xtask dist` ships with.
{{profiles}}
