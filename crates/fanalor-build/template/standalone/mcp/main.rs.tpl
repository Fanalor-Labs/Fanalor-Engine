//! {{title}}'s MCP server (`fanalor_mcp::cli::main`), which `.mcp.json`
//! starts as `cargo run -q -p {{package}}-mcp -- --project game`: the
//! game's scenes and assets, headless runs and screenshots, builds and
//! tests, and the editor's `editor_*` tools once it runs with `--bridge`.

fn main() {
    fanalor_mcp::cli::main();
}
