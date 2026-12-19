[package]
name = "{{package}}-xtask"
description = "{{title}}'s build tasks: `cargo xtask dist` packages the game."
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

[dependencies]
fanalor-build.workspace = true
