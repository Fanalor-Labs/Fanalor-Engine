//! `cargo run -p fanalor-editor`: the editor, as the library runs it
//! ([`fanalor_editor::main`]).

// As the library: the editor never unloads a game library (`game.rs`).
#![forbid(unsafe_code)]

fn main() {
    fanalor_editor::main();
}
