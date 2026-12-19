# {{title}}: the game

A library the editor loads, plays and reloads (`src/lib.rs`), and the
binary that ships it (`src/main.rs`). The first scene is
`assets/scenes/main.ron`; `build.ron` is what `cargo xtask dist` packages
and what the editor opens with `--game game/build.ron`. The workspace's
README says how to build, edit, package and upgrade the engine.

`assets/prefabs/options.prefab.ron` and `assets/prefabs/lobby.prefab.ron`
are the engine's options and lobby screens, yours to restyle (keep the
parts' names): open them from a menu with `OptionsScreen::open` and
`LobbyScreen::open` (`tests/lobby.rs`).
