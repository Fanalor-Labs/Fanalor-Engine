//! {{title}}'s editor: the engine's (`fanalor_editor::main`), built in this
//! workspace so that the game's library and the editor that loads it are
//! one build — the editor's stamp refuses a library built anywhere else.
//!
//! `cargo build -p {{package}}-editor -p {{package}}`, then
//! `cargo run -p {{package}}-editor -- --game game/build.ron scenes/main.ron`.

fn main() {
    fanalor_editor::main();
}
