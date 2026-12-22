[package]
name = "{{package}}-editor"
description = "{{title_literal}}'s editor: the engine's, built in this workspace with the game."
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

[dependencies]
fanalor-editor.workspace = true

# tests/play.rs drives the editor through its bridge, as the MCP server does.
[dev-dependencies]
fanalor-bridge.workspace = true
fanalor-scene.workspace = true
serde_json.workspace = true
