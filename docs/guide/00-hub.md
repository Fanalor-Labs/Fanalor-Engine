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
`fanalor-hub`. The released Hub writes its log to `log.txt` beside the
executable, on both platforms; on Windows it opens no console either.
The Linux build runs on glibc 2.35 or newer: Ubuntu 22.04, Debian 12,
Fedora 36 and later.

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
pinned to (`v0.7.0`, or `path` for a project on an engine checkout of
your own) and when it was last opened. A project whose folder is gone,
moved, renamed or deleted, is shown as **missing**, with **Remove from
list** as its only action. Removing a project only takes it off the
list: the Hub never deletes a folder.

The list lives in the Hub's own folder, in the per-user data folder
(`%APPDATA%\fanalor` on Windows, `~/.local/share/fanalor` on Linux,
`~/Library/Application Support/fanalor` on macOS), with the editors'
logs. Its builds, gigabytes that can always be made again, go to the
per-user cache folder instead (`%LOCALAPPDATA%\fanalor`, `~/.cache/fanalor`
or `$XDG_CACHE_HOME/fanalor`, `~/Library/Caches/fanalor`), which a roaming
Windows profile does not copy. `FANALOR_HUB_DIR`, an absolute path, moves
both into one folder: a second Hub for tests, or one on a USB stick.

Two Hubs may run at once: each saves the list by reading it again and
adding its own changes, so neither loses the other's. A list written by
a newer Hub is shown read-only and never overwritten; a list that cannot
be read is set aside as `projects.ron.unreadable-<time>` and a new one
started.

## A new project

**New project…** asks for a name, 2D or 3D, the folder to make it in and
the engine version, the Hub's own by default. Type the name in your own
words (`Feudo`, `Mi Juego`): it is the game's title, its window's and its
build's, and the Hub makes the package name from it, shown under the
field (`package: feudo`, `package: mi-juego`): lower case, accents off
(`Größe` is `grosse`), spaces and other signs as dashes, an apostrophe
dropped. Letters outside the Latin alphabet (Cyrillic, Greek, Japanese,
…) are left out, not transliterated, so a name like `Игра` makes no
package: type one yourself in **Package**, under **Advanced**, and keep
the name as the title. A package typed there stays as typed; cleared,
it follows the name again. A package must start with a letter, a name
the engine's own crates take is refused, and so is one whose folder is
there already; the reason is shown under the field and **Create** stays
off until it is fixed.
**Browse…** beside a folder opens the system's folder dialog; a folder
can be typed or pasted as well. On Linux the dialog is the desktop's
file chooser portal (GNOME, KDE or GTK), or `zenity` where there is no
portal; with neither, the Hub says so under the field. The
project it writes is the one `cargo xtask new-game --standalone` writes
([chapter 1](01-install.md)): a workspace of its own in
`<folder>/<package>/` with `game/`, its editor `<package>-editor`, its
tasks `<package>-xtask` (`cargo xtask dist`, `migrate`) and its MCP
server `<package>-mcp`, its README, CLAUDE.md and CI, the engine named by its git
tag. On the Hub's own version its `Cargo.lock` is the engine's, so it
starts on the crate versions the release was tested with; on another,
cargo resolves them on the first build. Under **Advanced**, **Use a
local engine checkout instead** is for changing the engine itself: the
project builds against the engine's source in a folder on your machine
(**path**) instead of a released version. Leave it off to make a game.
The project must be made outside that folder.

A Hub makes new projects for its own minor version: the one of its
release, and the patches after it. An engine of another minor may not read
what it writes, so the form does not offer one and refuses one typed,
before anything is written. To start a game on an older minor, make the
project with that version's Hub, attached to
[its release](https://github.com/Fanalor-Labs/Fanalor-Engine/releases): both
Hubs keep the same list, and the newer one opens and upgrades the project
like any other.

The Hub lists the project and starts building its editor at once, so the
first **Open** is quick.

## Opening a project

**Open** builds the project's editor together with its game, then starts
the editor on `game/build.ron`. The editor opens on an empty scene in the
game's view, not on the game's first scene, which the game names in its
code (`FIRST_SCENE`); double-click `scenes/main.ron` in the Assets panel (or
**Scene ▸ Open…**, Ctrl+O) to edit it. The panel at the bottom shows the build
as it goes, *N of M crates*; a build that fails shows the compiler's
errors with **Copy errors**, and the Hub never starts an editor older
than your code. The Hub builds exactly what the editor's hot reload
builds — the game and its editor — in the same folders, so a change to
the game, saved while the editor is open, is compiled and swapped in
without the engine compiled again. The editor runs on its own: closing
the Hub leaves it
open, and its output goes to `logs/<project>-<id>.log` in the Hub's
folder (`<id>` tells apart two projects of one name). **Cancel** stops
the build and every compiler it started.

The first project on an engine version compiles the engine, which takes
minutes. Every project on that version shares that work, in
`build/<version>/` in the cache folder: a second project on the same
version compiles only its own crates, and opening a project that did not
change takes seconds. A project on a `path` engine builds alone, in its
own `target/`. The Hub notes which project each crate there was built
for; a crate another project's build — or its editor's hot reload —
left there is compiled again rather than used, so two projects whose
crates share a name never get each other's code. An editor started by
hand, not from the Hub, does not know that folder: its hot reload
builds into the project's own `target/` and compiles the engine there
once.

**Add existing…** lists a project that is on disk already, made on
another machine or cloned; its folder is typed or chosen with
**Browse…**. A folder that is not a standalone project is
refused with the reason: no engine in its `Cargo.toml`, no
`game/build.ron`, no `editor/` crate.

## Upgrading the engine

**Upgrade engine…** offers the engine's released versions, read from its
repository with `git ls-remote` (given up after 20 seconds, never asking
for a password); offline, the Hub's own version is offered, any other
can be typed, and **Ask again** retries. An upgrade waits for the
project's editor to be closed and its build to end. It:

1. refuses a project with uncommitted changes, so it can always be
   undone: commit or stash them first. A project in no git repository
   is upgraded only once you confirm it, and its `Cargo.toml`,
   `Cargo.lock` and every file the migration changes are copied first
   into `.fanalor/upgrade-backups/<date>-from-<version>/` in the project;
   in a repository whose git does not track the project's `Cargo.lock`
   (untracked or ignored), that one file is copied there first;
2. changes every `fanalor-*` tag in the project's `Cargo.toml`, leaving
   the rest of the file as it was, comments included;
3. takes the engine's `Cargo.lock` of the new version, keeping the
   crates the project added itself: the one the Hub carries when the
   version is the Hub's own, otherwise the one at that version's tag in
   the engine's repository (one shallow fetch). When that cannot be read
   — offline, say — it keeps the project's lock and says what that
   risks: crates new in that release take the newest versions allowed,
   not the ones it was tested with. Never `cargo update`, which would
   move every crate past what the release was tested with. The
   third-party versions the project's own `Cargo.toml` names are never
   changed: when a release moves one of them a major version, change
   yours to match, or both versions are built;
4. runs the project's `cargo xtask migrate`, which brings its scenes and
   prefabs to the new format. What it cannot do — a material the new
   version refuses — it says in `by hand:` lines, which the panel lists
   under the build, whether that ends well or not. Each later build of the
   project looks again, until there is none. The Hub forgets them when it is
   closed: `cargo xtask migrate --check` in the project lists them any time;
5. builds the editor on the new version.

When a step fails the panel shows the failure and how to go back from
the step it reached: `git checkout -- Cargo.toml Cargo.lock` after the
tag moved (only `Cargo.toml` when git does not track the lock, which is
copied back from the backup), `git checkout -- .` after the migration —
or, with no git, copying the backup's files back. A project on a `path` engine has no tag
to move; edit the path instead.

## Checked

The Hub's own tests, as CI runs them:

<!-- ci -->
```sh
cargo test -p fanalor-hub --lib
```
