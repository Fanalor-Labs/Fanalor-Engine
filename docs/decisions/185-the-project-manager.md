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
| `paths` | the Hub's folders: `fanalor/` in the per-user data folder for the list and logs (`fanalor_core::saves::dir::data_dir`, new, the saves folder's base) and in the per-user cache folder for builds (`cache_dir`, new beside it), or both in `FANALOR_HUB_DIR` |
| `projects` | the list (`projects.ron`, versioned, saved under a lock by merging into what is on disk), a project's layout (`game/build.ron`, `editor/Cargo.toml`, the root manifest), last opened |
| `engine` | the engine a root manifest names — one tag over every `fanalor-*` entry of `[workspace.dependencies]`, or one path — and the tag rewrite |
| `git` | `ls-remote --tags` into versions, the clean-tree check |
| `toolchain` | `cargo` and `rustup` on `PATH`, `$CARGO_HOME/bin`, `~/.cargo/bin`; the platform's install instructions when missing |
| `build` | the build's folders and command, its progress from cargo's JSON, the shared folder's owners |
| `jobs`, `process` | a thread per job: its steps, its output streamed; every program in a process group of its own, cancel stops the group |
| `lock` | an advisory file lock (`std::fs::File::lock`) between Hubs |
| `upgrade`, `launch`, `generator` | an upgrade's steps and its backup; the editor started detached; the seam to 184's template |
| `hub`, `ui` | the state and its actions, queued a build folder at a time; the window |

## The list

A project is a name, a folder and when it was last opened. Each frame
the list is drawn from the folders as last read (Refresh reads them
again): a folder that is gone is **missing**, red, with Remove from list
as its only action; a folder that no longer reads as a standalone project
is **not a project**, with the reason on hover. Nothing the Hub does
deletes a folder. A list that does not parse is kept aside as
`projects.ron.unreadable-<seconds>` (never over an earlier one) and the
Hub starts empty with a notice. The list's `version` is read before the
rest, so a list from a newer Hub — or one that cannot be read — leaves
the Hub read-only: shown, never saved over, every change refused with
the reason.

Two Hubs can run at once. A save takes `projects.ron.lock`, reads the
file again and applies to it only this Hub's changes since it last read
(removals, additions, later opens), then writes it through
`projects.ron.<pid>.partial` and a rename — so neither Hub's additions
are lost, and two writers never share a temporary file.

## Versions and upgrades

The engine's version is the tag every `fanalor-*` entry in the root
manifest's `[workspace.dependencies]` names. A path engine reads as
`path`; two tags, a path beside a tag, a branch, a commit or a registry
version are refused with what was found, since the Hub cannot say what
version that is.

An upgrade rewrites the tags with `toml_edit`: only each tag's string
changes, its quoting and the file's comments, spacing and other entries
are kept byte for byte, a `'…'` tag stays single-quoted (pinned by
tests). An upgrade is refused while the project's editor is open or a
task for it runs: the editor holds the files it rewrites, and a build
would race the rewrite. In a git repository, the job (not the window)
refuses uncommitted tracked changes under the project's folder
(`git status --porcelain -- .`), so `git checkout` always undoes an
upgrade. A project in no repository is upgraded only after the user
confirms it, and first copies `Cargo.toml`, `Cargo.lock` and, just
before migrating, every file `cargo xtask migrate --check` names into
`.fanalor/upgrade-backups/<UTC date>-from-<tag>/`. Then `cargo update`,
the project's `cargo xtask migrate`, and the build. A failure says how
to go back from the step it reached: nothing changed; the manifests
(`git checkout -- Cargo.toml Cargo.lock`, or the backup's two files); or
everything (`git checkout -- .`, or every file of the backup).

The versions offered are `git ls-remote --tags` of the engine's
repository (the Hub's `CARGO_PKG_REPOSITORY`): `vX.Y.Z[-pre]` tags,
newest first, pre-releases ordered as semver orders them (`rc.10` after
`rc.2`). `git` runs with `GIT_TERMINAL_PROMPT=0` and an `ssh` in batch
mode, so it never waits on a password, and is stopped after 20 seconds.
Offline, the Hub's own version is offered, any tag can be typed, and the
read can be asked again.

## Builds shared per version

The editor and the game are built in one `cargo build -p <editor> -p
<game> --message-format json` (the stamp accepts only a game built with
its editor). Progress is *done of total*: the total is the closure of the
two packages over normal and build dependencies in `cargo metadata
--filter-platform <host>` (dev-dependencies are not built), the done
count the distinct package ids of `compiler-artifact` messages, fresh
ones included. A total too small grows to what was done; a finished
build's total is what it did, since the closure can count packages a
feature set leaves out. The editor's
binary is the one the build's artifact names; a build that did not end
in `build-finished` success hands on nothing, even when it linked the
editor before the game failed (a test reads that stream).

**Where.** Compiling the engine is the long part, and every project on
version V compiles the same engine. Cargo's `build.build-dir` (stable;
measured with cargo 1.100) splits intermediate files from final ones: every project on
V compiles in `<cache>/build/<V>/` (`CARGO_BUILD_BUILD_DIR`) — the
per-user cache folder, `%LOCALAPPDATA%` and not the roaming `%APPDATA%`
on Windows, `$XDG_CACHE_HOME` or `~/.cache` on Linux, `~/Library/Caches`
on macOS — and its final
files — the editor's binary and the game's library beside it, where the
editor looks — land in the project's own `target/` (`CARGO_TARGET_DIR`).
A second project on V compiles only its own crates. A project on a path
engine builds alone in its `target/`. The editor the Hub starts gets the
same two variables, so its hot reload builds where the Hub did, and
`CARGO` with the toolchain's folder first on its `PATH`, so it builds
with the cargo the Hub found even when that is not on the user's
`PATH`.

**Measured hazard: same-named members.** Cargo keys a workspace member's
files by its name, version and path in the workspace, not by which
workspace, and calls them fresh by file times. Two toy projects with the
same member names in one build folder: the second, its sources older
than the first's build, got the first project's binary. Same-named
members are common: every project's `xtask`, a game cloned twice, and
184's template names every editor crate `editor`.

So each build folder keeps `owners.ron`: per local package name (every
package with no registry or git source — workspace members and path
packages outside the workspace alike) the project that last built it
there and what its files in the folder were then — each unit folder's
fingerprint and output files with their modification time and size,
in cargo 1.100's `build/<name>/<hash>/` layout and the older
`.fingerprint/<name>-<hash>/`. A name is *foreign* to a project unless
the record names that project **and** the folder still holds exactly
those files: a build the Hub never saw — another project's editor's
hot reload, its MCP server, a `cargo build` in a terminal with the
editor's environment — changes them, so it is caught however it ran.
Foreign names are `cargo clean -p name@version`ed (a package id URL is
ignored by `cargo clean`, which then cleans every version) before the
build, and every name is claimed after it, as the folder holds it at
the build's end; a name with a file written after that end is left
unclaimed. A folder with files but no record hands everything over.

Hubs serialise on `<build>/hub.lock`, held from the check through the
build and the claim; cargo's own `.cargo-build-lock` cannot be the one,
since the cargo the Hub runs takes it. A build the Hub does not run
takes only cargo's lock, so it can still land between a check and the
build; after compiling, a package whose files changed since the check
— other than by this build — is handed back and the build run once
more, and a second time is an error.

The tests that pin it fail with the check removed: the first project's
binary is handed out, after a Hub build of the other project and after
a `cargo build` of it with the editor's environment.

**The editor crate should be named for its game.** With the guard,
same-named members are correct but rebuilt each time two projects
alternate. On Windows it is worse: final files are hard links of the
build folder's, and a running editor locks its executable, so with one
name the second project's build would relink over a file in use. The
Hub reads the editor's package name from `editor/Cargo.toml`, so 184's
template naming it `<game>-editor` is all it takes (see *Not yet*).

## Running

Jobs run on a thread each and report steps, output lines, progress and
errors over a channel the Hub polls on a thread of its own every 100 ms,
and once a frame — a minimised window draws no frames, and a build that
ends then still opens its editor and starts the next task. The last 2000
output lines are kept. One task runs per build folder at a time — two
builds of one folder would wait on cargo's lock anyway, and would hand
each other members — and tasks for other folders run at once. Adding or
making a project queues *Preparing engine V…*, so its first Open finds
the engine compiled; Open on a project already building opens when that
build ends; Open on one already open says so.

Every program the Hub runs starts in a process group of its own on Unix
(`process_group(0)`; `CREATE_NO_WINDOW` on Windows). Cancel signals the
whole group — the `kill` program with `TERM`, then `KILL` after two
seconds; `taskkill /T /F` on Windows — so cargo's rustc and build
scripts end with it, and a cancel that lands while the child is being
started is seen under the same lock the child is stored under. The
editor starts detached, with `--game <project>/game/build.ron`, its
output in `<hub>/logs/<name>-<hash of the folder>.log`. Closing the Hub
stops its builds the same way and leaves editors open.

## Release

`.github/workflows/hub-release.yml`, on a published release, builds
`fanalor-hub` with the `dist` profile and `windowed` on `windows-latest`
and `ubuntu-22.04` — the oldest runner, so the Linux binary runs on
glibc 2.35 and later, which the guide states — and keeps
`fanalor-hub-<tag>-windows-x86_64.zip` and `…-linux-x86_64.tar.gz` as
the run's artifacts, with `contents: read`. A second job, only for a
release, attaches them with the run's `GITHUB_TOKEN` and is the one with
`contents: write`. Run by hand (`workflow_dispatch`) only the first runs:
the dry run. Both have a `timeout-minutes`. Not on a
tag push: the release's notes are written by hand after the tag
(docs/RELEASE.md), and a release published later would find its archives
on no release. `docs/RELEASE.md` and the checklist gain the step.

## Its API

`fanalor-hub` is a binary with a library for its tests, `publish =
false`: nothing outside the engine's repository links it. Its error and
report types (`Unclean`, `Missing`, `ListError`, `EngineError`, `LayoutError`) still
follow stage 173b — `#[non_exhaustive]`, a constructor, a `compile_fail`
doctest — so the policy reads the same in every crate; its plain
records (`Project`, `Launch`, `BuildPlan`) are not held to it.

## Acceptance

Library (`cargo test -p fanalor-hub --lib`):
`a_list_of_2_survives_a_save_and_a_load_most_recent_first`,
`no_file_is_an_empty_list_and_1_folder_is_added_once`,
`a_missing_folder_is_flagged_and_removing_it_deletes_0_files`,
`a_malformed_list_is_kept_aside_twice_and_a_newer_one_untouched`,
`a_read_only_list_saves_0_bytes_and_says_why`,
`two_hubs_saving_1_list_keep_both_adds_and_the_later_open`,
`a_standalone_folder_reads_as_its_4_parts`,
`a_folder_without_an_engine_or_an_editor_is_refused_with_the_reason`;
`a_tag_is_the_version_of_all_3_engine_crates`,
`a_path_engine_reads_as_path_resolved_from_the_project`,
`malformed_and_engineless_manifests_are_refused_with_2_reasons`,
`two_tags_or_a_path_beside_a_tag_are_mixed`,
`a_branch_a_commit_and_a_registry_version_are_3_unsupported_forms`;
`retag_changes_all_3_engine_tags_and_not_one_other_byte`,
`retag_keeps_1_single_quoted_tag_single_quoted_and_1_double_quoted_double`,
`each_of_3_steps_reached_has_its_own_way_back`,
`a_backup_keeps_2_files_in_their_places_and_refuses_1_outside`,
`a_dirty_tracked_file_refuses_and_1_commit_clears_it`,
`an_upgrade_of_a_dirty_tree_is_refused_and_changes_0_bytes`;
`two_projects_on_1_version_share_its_build_folder_but_not_their_targets`,
`the_command_builds_the_editor_and_the_game_together_as_json`,
`a_recorded_build_counts_3_crates_of_3_and_finds_the_editor`,
`a_failed_build_has_1_readable_error_and_launches_no_editor_it_linked`,
`metadata_counts_3_crates_to_build_and_4_local_packages_leaving_the_dev_dependency_out`,
`a_build_the_hub_never_saw_makes_1_package_foreign_even_to_its_owner`,
`a_file_written_after_the_build_ended_is_not_claimed_and_stays_foreign`,
`a_finished_build_s_total_is_the_3_it_compiled_not_the_5_estimated`;
`stopping_a_program_ends_the_1_child_it_started_within_5_s`,
`a_git_that_never_answers_is_given_up_on_within_its_limit_and_3_s`,
`a_second_lock_waits_until_the_1_held_is_let_go`,
`a_value_is_polled_with_no_frame_and_its_poller_ends_with_it_within_1_s`,
`the_cache_dir_is_local_on_each_of_4_platforms` (`fanalor-core`);
`no_cargo_on_path_or_in_home_is_missing_with_rustups_instructions`;
`ls_remote_gives_4_versions_newest_first`, and the jobs', queue's and
owners' tests beside them.

Real cargo builds of a toy engine in a git repository of its own and
projects shaped as 184's (`tests/shared_build.rs`, `tests/hub_flow.rs`,
seconds each):
`two_projects_on_1_version_compile_the_engine_once_and_keep_their_own_3_crates`,
`a_project_with_the_same_2_member_names_gets_its_own_build_not_the_others`,
`a_build_by_another_projects_editor_outside_the_hub_is_not_taken_for_the_first_s`,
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
- The window test draws offscreen through the engine's egui backend on
  lavapipe, not under Xvfb: it checks the same rows and pixels with no
  display server, and runs wherever the GPU tests run.
- The build folder is in the cache folder, not the Hub's data folder the
  spec names: gigabytes that can be rebuilt do not belong in a roaming
  profile or a backup.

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
  `owners.ron`, so its build is foreign even to its own project: the
  next Hub build of that project cleans and recompiles its own crates
  (never the engine's). Right, but slower than it could be.
- Hot reload builds `-p <game> -p fanalor-editor`
  (`fanalor-editor/src/game/source.rs`) while the Hub builds
  `-p <project-editor> -p <game>`; with resolver 2 the two sets can
  resolve different features, and the stamp would refuse the first hot
  reload. Both are to build the same set once 184 is in the tree.
- A build the Hub does not run can still change a package between the
  Hub's last check and its claim; the check after compiling narrows
  that to the moment between the compile's end and the claim.
- A New project waits for 184: until its template is wired, the Hub's
  New project says so instead of writing one.
- A prebuilt engine or editor download; macOS release archives;
  installing Rust; templates beyond 2D and 3D; deleting projects from
  disk (all out of the stage).
