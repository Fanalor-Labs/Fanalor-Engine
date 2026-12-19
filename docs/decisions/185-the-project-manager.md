# The project manager: Fanalor Hub (stage 185)

Stage 184 lets a game live in a repository of its own, its editor built
from the engine pinned by a git tag. That still asks a user for `cargo`
at every step: make the project, build its editor, start it with the
right `--game`, move the tags by hand and migrate on an upgrade. Fanalor
Hub is the window that does those steps, the one executable a user
downloads.

**What the others do.** Unity Hub lists projects with the editor version
each names, downloads a prebuilt editor per version, and opens a project
in its version's editor; an upgrade opens the project in the newer one,
which migrates its assets. Godot's project manager is the editor binary
itself: one engine, no versions to choose, a project list in the user's
data folder. Fyrox's project manager is the closest: its editor is a
Rust crate built with the game, so it generates a project from a
template, runs `cargo` to build and start the editor, and upgrades by
rewriting the project's engine dependency. Unreal's launcher installs an
engine per version and switches a project's version by its `.uproject`.

**Chosen: Fyrox's shape, with Unity Hub's list.** The editor links the
game (decision 110's stamp), so there is no prebuilt editor to download:
the Hub builds each project's own editor crate with cargo. What a user
sees is Unity Hub's: a list with each project's engine version, New,
Open, Add existing, Upgrade, and the build shown as it goes.

## The crate

`crates/fanalor-hub/`: a library (every part tested without a window)
and a thin `main.rs` that opens it through `fanalor_core::App::with_ui`,
the editor's window and egui backend, so the Hub adds no UI or window
dependency. `windowed` builds it with no console on Windows and the log
in `log.txt` beside the executable, as the player's `windowed` does.

| Module | What it does |
| --- | --- |
| `paths` | the Hub's folder: `fanalor/` in the per-user data folder (`fanalor_core::saves::dir::data_dir`, new, the saves folder's base), or `FANALOR_HUB_DIR` |
| `projects` | the list (`projects.ron`, versioned, written through a `.partial`), a project's layout (`game/build.ron`, `editor/Cargo.toml`, the root manifest), last opened |
| `engine` | the engine a root manifest names — one tag over every `fanalor-*` entry of `[workspace.dependencies]`, or one path — and the tag rewrite |
| `git` | `ls-remote --tags` into versions, the clean-tree check |
| `toolchain` | `cargo` and `rustup` on `PATH`, `$CARGO_HOME/bin`, `~/.cargo/bin`; the platform's install instructions when missing |
| `build` | the build's folders and command, its progress from cargo's JSON, the shared folder's owners |
| `jobs` | a thread per job: its steps, its output streamed, cancel kills the child |
| `upgrade`, `launch`, `generator` | an upgrade's steps; the editor started detached; the seam to 184's template |
| `hub`, `ui` | the state and its actions, queued a build folder at a time; the window |

## The list

A project is a name, a folder and when it was last opened. Each frame
the list is drawn from the folders as last read (Refresh reads them
again): a folder that is gone is **missing**, red, with Remove from list
as its only action; a folder that no longer reads as a standalone project
is **not a project**, with the reason on hover. Nothing the Hub does
deletes a folder. A list that does not parse is kept aside as
`projects.ron.unreadable` and the Hub starts empty with a notice; a list
from a newer Hub is refused untouched.

## Versions and upgrades

The engine's version is the tag every `fanalor-*` entry in the root
manifest's `[workspace.dependencies]` names. A path engine reads as
`path`; two tags, a path beside a tag, a branch, a commit or a registry
version are refused with what was found, since the Hub cannot say what
version that is.

An upgrade rewrites the tags with `toml_edit`: only each tag's string
changes, its quoting and the file's comments, spacing and other entries
are kept byte for byte (pinned by a test). Before it, a project in a git
repository with uncommitted tracked changes is refused, so `git checkout
-- .` always undoes an upgrade; a project in no repository is told to set
the old tag back instead. Then `cargo update`, the project's `cargo xtask
migrate`, and the build. A failure after the rewrite says how to go back.

The versions offered are `git ls-remote --tags` of the engine's
repository (the Hub's `CARGO_PKG_REPOSITORY`): `vX.Y.Z[-pre]` tags,
newest first. Offline, the Hub's own version is offered and any tag can
be typed.

## Builds shared per version

The editor and the game are built in one `cargo build -p <editor> -p
<game> --message-format json` (the stamp accepts only a game built with
its editor). Progress is *done of total*: the total is the closure of the
two packages over normal and build dependencies in `cargo metadata
--filter-platform <host>` (dev-dependencies are not built), the done
count the distinct package ids of `compiler-artifact` messages, fresh
ones included. A total too small grows to what was done. The editor's
binary is the one the build's artifact names; a build that did not end
in `build-finished` success hands on nothing, even when it linked the
editor before the game failed (a test reads that stream).

**Where.** Compiling the engine is the long part, and every project on
version V compiles the same engine. Cargo's `build.build-dir` (stable;
measured with cargo 1.100) splits intermediate files from final ones: every project on
V compiles in `<hub>/build/<V>/` (`CARGO_BUILD_BUILD_DIR`), and its final
files — the editor's binary and the game's library beside it, where the
editor looks — land in the project's own `target/` (`CARGO_TARGET_DIR`).
A second project on V compiles only its own crates. A project on a path
engine builds alone in its `target/`. The editor the Hub starts gets the
same two variables, so its hot reload builds where the Hub did.

**Measured hazard: same-named members.** Cargo keys a workspace member's
files by its name, version and path in the workspace, not by which
workspace, and calls them fresh by file times. Two toy projects with the
same member names in one build folder: the second, its sources older
than the first's build, got the first project's binary. Same-named
members are common: every project's `xtask`, a game cloned twice, and
184's template names every editor crate `editor`. So each build folder
keeps `owners.ron`, per member name the project that last built it
there; before building, a project `cargo clean -p`s the names another
project owns, then claims them all. A folder with files but no record
hands everything over. The test that pins it fails, the first project's
binary handed out, with the check removed.

**The editor crate should be named for its game.** With the guard,
same-named members are correct but rebuilt each time two projects
alternate. On Windows it is worse: final files are hard links of the
build folder's, and a running editor locks its executable, so with one
name the second project's build would relink over a file in use. The
Hub reads the editor's package name from `editor/Cargo.toml`, so 184's
template naming it `<game>-editor` is all it takes (see *Not yet*).

## Running

Jobs run on a thread each and report steps, output lines, progress and
errors over a channel the window polls once a frame; the last 2000
output lines are kept. One task runs per build folder at a time — two
builds of one folder would wait on cargo's lock anyway, and would hand
each other members — and tasks for other folders run at once. Adding or
making a project queues *Preparing engine V…*, so its first Open finds
the engine compiled; Open on a project already building opens when that
build ends; Open on one already open says so.

The editor starts detached (its own process group on Unix,
`CREATE_NO_WINDOW` on Windows for every child), with
`--game <project>/game/build.ron`, its output in `<hub>/logs/<name>.log`.
Closing the Hub cancels its builds and leaves editors open.

## Release

`.github/workflows/hub-release.yml`, on a published release, builds
`fanalor-hub` with the `dist` profile and `windowed` on `windows-latest`
and `ubuntu-latest` and attaches `fanalor-hub-<tag>-windows-x86_64.zip`
and `…-linux-x86_64.tar.gz` with the run's `GITHUB_TOKEN`
(`contents: write`). Run by hand (`workflow_dispatch`) it builds the
same and keeps the archives as the run's artifacts: the dry run. Not on a
tag push: the release's notes are written by hand after the tag
(docs/RELEASE.md), and a release published later would find its archives
on no release. `docs/RELEASE.md` and the checklist gain the step.

## Acceptance

Library (`cargo test -p fanalor-hub --lib`):
`a_list_of_2_survives_a_save_and_a_load_most_recent_first`,
`no_file_is_an_empty_list_and_1_folder_is_added_once`,
`a_missing_folder_is_flagged_and_removing_it_deletes_0_files`,
`a_malformed_list_is_kept_aside_and_a_newer_one_untouched`,
`a_standalone_folder_reads_as_its_4_parts`,
`a_folder_without_an_engine_or_an_editor_is_refused_with_the_reason`;
`a_tag_is_the_version_of_all_3_engine_crates`,
`a_path_engine_reads_as_path_resolved_from_the_project`,
`malformed_and_engineless_manifests_are_refused_with_2_reasons`,
`two_tags_or_a_path_beside_a_tag_are_mixed`,
`a_branch_a_commit_and_a_registry_version_are_3_unsupported_forms`;
`retag_changes_all_3_engine_tags_and_not_one_other_byte`,
`a_dirty_tracked_file_refuses_and_1_commit_clears_it`,
`an_upgrade_of_a_dirty_tree_is_refused_and_changes_0_bytes`;
`two_projects_on_1_version_share_its_build_folder_but_not_their_targets`,
`the_command_builds_the_editor_and_the_game_together_as_json`,
`a_recorded_build_counts_3_crates_of_3_and_finds_the_editor`,
`a_failed_build_has_1_readable_error_and_launches_no_editor_it_linked`,
`metadata_counts_3_crates_to_build_and_4_members_leaving_the_dev_dependency_out`;
`no_cargo_on_path_or_in_home_is_missing_with_rustups_instructions`;
`ls_remote_gives_4_versions_newest_first`, and the jobs', queue's and
owners' tests beside them.

Real cargo builds of a toy engine in a git repository of its own and
projects shaped as 184's (`tests/shared_build.rs`, `tests/hub_flow.rs`,
seconds each):
`two_projects_on_1_version_compile_the_engine_once_and_keep_their_own_3_crates`,
`a_project_with_the_same_2_member_names_gets_its_own_build_not_the_others`,
`the_editor_is_launched_with_its_game_and_the_folders_it_was_built_in_within_30_s`,
`a_made_project_is_listed_built_and_opened_with_1_game_within_5_minutes`,
`a_folder_that_is_no_project_and_a_bad_name_are_refused_writing_0_files`,
`a_removed_project_leaves_the_list_and_keeps_its_1_folder`.

The window (`tests/window.rs`, on lavapipe in CI with
`FANALOR_REQUIRE_GPU`): `the_hub_lists_2_projects_and_draws_the_1_missing_in_red`
draws the Hub through the engine's egui backend and checks both rows,
one Open, two Remove from list, and the red of *missing* in the pixels.

The release workflow passes `actionlint`.

**Pending stage 184's merge:** the generator wired to 184's template,
the end-to-end test (a 3D project on a path engine built with progress
and its editor launched under Xvfb answering on its bridge), the
measurements below, and one dry run of the release workflow.

## Measurements

To be measured once 184's template is in the tree, on CI's Linux runner
and in the container: a clean build of a new project's editor; a second
project on the same version; opening again with nothing changed; after
editing the game crate only; after a patch upgrade.

## Where the spec was off

- *Add existing* also queues *Preparing engine V…*: the spec names it for
  New and Upgrade, but a cloned project's first Open is the same wait.
- The release runs on a published release only, not also on a `v*` tag
  push (above).
- One build folder per version needs the guard above; the spec's "target
  folder per version" would hand projects each other's builds.

## Not yet

- The editor crate named `<game>-editor` in 184's template (the Hub
  reads whatever it is named; `editor` for every project works, rebuilt
  when two alternate, and on Windows fails to relink while the other
  project's editor runs).
- A native folder picker: folders are typed or pasted.
- Old build folders are never cleaned: a version no listed project uses
  keeps its `build/<V>/` until deleted by hand.
- A New project on a version other than the Hub's own is written from
  the Hub's template and then pinned; a template that changed between
  the two versions is not fetched.
- An upgrade moves only the `fanalor-*` entries; another dependency the
  newer engine needs a newer version of is the user's to bump.
- The editor's own hot reload builds into the shared folder without
  `owners.ron`: two projects with a same-named game open at once can
  still rebuild each other's game.
- A prebuilt engine or editor download; macOS release archives;
  installing Rust; templates beyond 2D and 3D; deleting projects from
  disk (all out of the stage).
