# 0. Starting with Fanalor Hub

Fanalor Hub is the window you open first: it lists your projects, makes
new ones, opens each in the editor, and moves a project to a newer engine.
Each project is a repository of its own, pinned to an engine version by a
git tag, the way a Unity project names its editor version. The chapters
after this one work inside the engine's own repository with `cargo`; the
Hub is the way in that needs neither.

## Getting it

Every GitHub release has the Hub attached, for Windows and Linux:
`fanalor-hub-vX.Y.Z-windows-x86_64.zip` and
`fanalor-hub-vX.Y.Z-linux-x86_64.tar.gz`. Unpack it anywhere and run
`fanalor-hub`. On Windows it opens no console and writes its log to
`log.txt` beside the executable.

From the engine's repository it runs as any other binary:

```sh
cargo run -p fanalor-hub
```

macOS has no release archive yet; run it from source there.

The Hub builds the editor from source, so it needs Rust. When `cargo` is
missing it says so at the top of the window, with what to install for
the platform ([chapter 1](01-install.md) has the same). It looks on
`PATH`, then in `$CARGO_HOME/bin` and `~/.cargo/bin`, so a Rust installed
after the Hub started is found by its next start.

## The list

Each row is a project: its name, its folder, the engine version it is
pinned to (`v0.6.0`, or `path` for a project on an engine checkout of
your own) and when it was last opened. A project whose folder is gone,
moved, renamed or deleted, is shown as **missing**, with **Remove from
list** as its only action. Removing a project only takes it off the
list: the Hub never deletes a folder.

The list lives in the Hub's own folder, in the per-user data folder
(`%APPDATA%\fanalor` on Windows, `~/.local/share/fanalor` on Linux,
`~/Library/Application Support/fanalor` on macOS). `FANALOR_HUB_DIR`, an
absolute path, moves it: a second Hub for tests, or one on a USB stick.

## A new project

**New project…** asks for a name, 2D or 3D, the folder to make it in and
the engine version, the Hub's own by default. The project it writes is
the one `cargo xtask new-game --standalone` writes: a workspace with the
game crate, an editor crate of its own, the project's MCP server and its
CI, the engine named by tag. The Hub lists it and starts building its
editor at once, so the first **Open** is quick.

## Opening a project

**Open** builds the project's editor together with its game, then starts
the editor on `game/build.ron`. The panel at the bottom shows the build
as it goes, *N of M crates*; a build that fails shows the compiler's
errors with **Copy errors**, and the Hub never starts an editor older
than your code. The editor runs on its own: closing the Hub leaves it
open, and its output goes to `logs/<project>.log` in the Hub's folder.

The first project on an engine version compiles the engine, which takes
minutes. Every project on that version shares that work, in
`build/<version>/` in the Hub's folder: a second project on the same
version compiles only its own crates, and opening a project that did not
change takes seconds. A project on a `path` engine builds alone, in its
own `target/`.

**Add existing…** lists a project that is on disk already, made on
another machine or cloned. A folder that is not a standalone project is
refused with the reason: no engine in its `Cargo.toml`, no
`game/build.ron`, no `editor/` crate.

## Upgrading the engine

**Upgrade engine…** offers the engine's released versions, read from its
repository with `git ls-remote`; offline, the Hub's own version is
offered and any other can be typed. The upgrade:

1. refuses a project with uncommitted changes, so it can always be
   undone: commit or stash them first;
2. changes every `fanalor-*` tag in the project's `Cargo.toml`, leaving
   the rest of the file as it was, comments included;
3. runs `cargo update`, then the project's `cargo xtask migrate`, which
   brings its scenes and prefabs to the new format;
4. builds the editor on the new version.

When a step fails the panel shows the failure and how to go back:
`git checkout -- .` in the project's folder. A project on a `path`
engine has no tag to move; edit the path instead.

## Checked

The Hub's own tests, as CI runs them:

<!-- ci -->
```sh
cargo test -p fanalor-hub --lib
```
