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
| `upgrade`, `launch`, `generator` | an upgrade's steps, its lock and its backup; the editor started detached; 184's template behind a trait (`EngineTemplate` calls `fanalor_build::new_game::standalone`) |
| `hub`, `ui` | the state and its actions, queued a build folder at a time; the window |
| `picker` | Browse…: the platform's folder dialog on a thread of its own, its answer taken on a later frame (0.6.1) |

## Names and folders, by the first user (0.6.1)

The first user, on Windows, typed `Feudo` and was refused (package names
only) without being told why until Create, typed the folder by hand, and
could not tell what "a local engine checkout" was for. So:

- **The name is a title.** The form takes the name as typed and makes
  the package from it (`generator::package_name`): its NFKD
  decomposition (`ﬁ` is `fi`, a full-width `１` is `1`) with the accents
  dropped, lower case; the Latin letters that do not decompose (`æ`,
  `ø`, `ß`, `ł`, `þ`, …) spelt in a–z by a small table; other letters
  (Cyrillic, Greek, kana) dropped, not transliterated; an apostrophe
  dropped; any other character a dash, one at a time. It is shown under
  the field as `package: feudo`. A title with no Latin letter or digit
  (`Игра`) makes none, and the form says so: the user types one in
  **Package**, under Advanced, prefilled from the name, which stops
  following the name once typed in and follows it again when cleared.
  Whether the package and the title are ones the template takes is the
  template's own check (`Generator::check_request`, `fanalor_build`'s
  `Names::new` and `standalone::refuses`), run when the name, the typed
  package or the kind changes, its reason shown under the field — a
  made package's reason says it was made from the name — and a folder
  already there is said the same way; Create is off until both pass.
  The title goes to the template as `new-game --title` does; a name
  typed as the package itself (`my-game`) gives none, so the title is
  `My Game` as before. The template writes the title escaped only inside
  string literals (`{{title_literal}}`) and as typed in comments and
  Markdown (`{{title}}`), so a README reads `# Feudo "II"`.
- **Browse…** beside every folder field opens `rfd`'s folder dialog
  (docs/api-notes/rfd.md) on a thread, polled once a frame, one dialog at
  a time. Its folder fills the field only while the form it was opened
  from is open: closing that form or opening another (`HubWindow::
  open_form`) orphans the dialog, whose answer is then dropped, so a form
  opened anew starts as the user left it, not with a folder chosen for
  one they closed. Linux takes rfd's `xdg-portal` backend alone —
  libdbus opened at run time, `zenity` behind it — so the Linux build
  gains no system library; GTK would. rfd answers "no dialog" and
  "cancelled" alike. Where no dialog can open — Linux with no session
  bus and no `zenity` on `PATH`, checked before trying — the Hub says so
  under the field; otherwise an answer with no folder within 300 ms is
  said to be a dialog that closed at once and may never have appeared.
  A portal that fails later, or answers its error code, reads as a
  cancel and is not said. Opening a form forgets what was said. The
  dialog is not parented to the window: a parent needs the window's raw
  handle, which only `fanalor-core` holds and its `UiFrame` does not
  hand out, and a new field there would change a published API in a
  patch.
- **The engine checkout is under Advanced**, folded unless it is on,
  with a line saying it is for changing the engine itself, not for a
  game; the fold's title says "local engine on" (or "package typed")
  so folding it hides nothing that is on.

Tests: `titles_make_20_package_names`,
`feudo_is_taken_and_7_titles_are_refused_each_with_its_reason`,
`a_typed_package_keeps_a_title_no_package_can_be_made_of`,
`no_folder_within_300_ms_may_be_no_dialog_and_after_it_a_cancel`,
`no_bus_and_no_zenity_is_no_dialog_and_either_1_of_3_is_one`,
`a_pick_is_answered_on_the_poll_after_its_dialog_answers`;
`fanalor-build`'s
`a_quoted_title_is_escaped_in_4_string_literals_and_written_as_is_in_4_texts`;
`tests/forms.rs`, which lays the New project form out with egui alone
and clicks and types into it:
`the_title_feudo_makes_the_package_feudo_and_create_takes_it`,
`a_name_that_makes_no_package_says_why_beside_it_and_create_does_nothing`,
`a_package_typed_under_advanced_stops_following_the_name_until_cleared`,
`a_package_whose_folder_is_there_says_so_beside_the_name_and_create_does_nothing`,
`the_engine_checkout_is_folded_under_advanced_and_named_on_the_fold_when_on`;
and `tests/browse.rs`, its dialog a stand-in that answers when the test
lets it: `browse_fills_the_folder_on_a_later_frame_and_a_cancel_leaves_it`,
`no_dialog_is_said_under_its_field_until_a_form_is_opened`,
`a_form_closed_and_opened_anew_while_its_dialog_is_open_is_not_filled`,
`browse_fills_add_existing_s_folder`.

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
`.fanalor/upgrade-backups/<UTC date>-from-<tag>/`. In a repository, a
`Cargo.lock` git does not track (untracked or ignored: `git ls-files
--error-unmatch`) is copied into that folder first, since `git
checkout` cannot bring it back. Then the lock, the
project's `cargo xtask migrate`, and the build. A failure says how
to go back from the step it reached: nothing changed; the manifests
(`git checkout --` the tracked ones of `Cargo.toml` and `Cargo.lock`,
plus the backup's path for an untracked lock; or the backup's two
files); or everything (`git checkout -- .`, or every file of the
backup). Test:
`a_lock_git_does_not_track_is_backed_up_and_a_tracked_one_is_not`.
What `migrate` cannot do it prints as `by hand:` lines (a material the new engine
refuses), and the panel lists them under the outcome (`Hub::by_hand`): an upgrade
that says Built would hide them among the build's lines. They are apart from the
output, which drops its oldest, and outlast the build: a later one of the project
runs `migrate --check` first while there is any, and replaces them by its answer.
They are not saved: a Hub started again does not know them, and the command does.

**The lock follows 184's decision: never `cargo update`**, which would
move every third-party crate past what the release was tested with.
After the retag, the engine's lock of the new tag is merged into the
project's, its own additions kept. For the Hub's own release that is the
lock fanalor-build carries (`standalone::reseed_lock`). For another tag
the Hub reads the engine's `Cargo.lock` at that tag — `git init --bare`
in a scratch folder under its cache, `git fetch --depth 1 <url> tag
<tag>` (no prompt, stopped after 120 s), `git show
refs/tags/<tag>:Cargo.lock`, the scratch removed whatever happened — and
merges it with `standalone::reseed_lock_from`, the same merge with the
lock passed in. One commit's objects, not the history: the fetch costs
what the engine's tree does once, the same tree cargo fetches for the
build. When that read fails (offline, a repository whose tag has no
lock), the Hub keeps the project's lock, says so in the job's output and
the log with what it risks, and builds: cargo re-locks only what the
moved pin forces — the engine's git crates (184's reviewer counted the
19) and any crate the new engine needs newer than the lock has; a crate
new in the target release resolves to the newest version its
requirement allows, not the one the release was tested with. Refusing
would have been the other choice, but the read fails mostly offline,
where the user moving the tag by hand gets the same lock, which 184's
guide tells them to do. Either way the third-party versions the
project's root `[workspace.dependencies]` names are never moved (Not
yet). Tests:
`the_hubs_own_tag_takes_the_lock_it_carries_and_keeps_the_projects_2_packages`,
`another_tag_takes_its_lock_from_the_engines_repository`,
`a_tag_whose_lock_cannot_be_read_leaves_it_byte_for_byte_and_says_what_that_risks`,
and the measured upgrade below.

The versions offered are `git ls-remote --tags` of the engine's
repository (the Hub's `CARGO_PKG_REPOSITORY`): `vX.Y.Z[-pre]` tags,
newest first, pre-releases ordered as semver orders them (`rc.10` after
`rc.2`). `git` runs with `GIT_TERMINAL_PROMPT=0` and an `ssh` in batch
mode, so it never waits on a password, and is stopped after 20 seconds.
Offline, the Hub's own version is offered, any tag can be typed, and the
read can be asked again.

## Builds shared per version

The editor and the game are built in one `cargo build --message-format
json` of exactly the set the editor's hot reload builds
(`fanalor-editor/src/game/source.rs`): the game, and every workspace
member that is `fanalor-editor` or takes it as a normal dependency —
`<game>-editor` in 184's template; not `<game>-mcp`, whose dependency on
it is a dev one, nor `<game>-xtask`. Resolver 2 resolves features per
set, so a different set could build the engine with other features and
the stamp would refuse the first reloaded game, or the reload would
compile the engine again. The Hub reads the set from `cargo metadata`
as the editor does; the launched editor is added when it does not take
`fanalor-editor` (only the tests' toy editor), and the job then logs and
says that its hot reload will build a different set. The editor's reload builds
into the target folder its executable is in (`--target-dir`) and the
build folder it inherits (`CARGO_BUILD_BUILD_DIR`, from the launch):
the Hub's two. The end-to-end test proves the agreement on 184's real
template, on a git tag of a `file://` repository holding this
checkout's `HEAD` — so the shared `build/<tag>/`, its `owners.ron`, the
inherited `CARGO_BUILD_BUILD_DIR` and `--target-dir` from the editor's
executable are all in play: the editor starts with no repair of the game
the Hub built (no "building the game with this editor" or "rebuilding"
line in its log), a game edit hot-reloads, the editor's rebuild line
written after the edit names the Hub's set, no engine crate's files in
`build/<tag>/` change and the project's `target/` holds none. With the
Hub building every member instead (`<game>-xtask` and `<game>-mcp` too),
the same test fails as the finding said it would: the editor took the
game the Hub built at startup (built with it, in one set), but its
reload compiled the engine again (541 s instead of 4.2 s) and its stamp
refused the game it made ("its engine types differ from this
editor's"); on the path engine before, the same mutation took 594 s and
failed the same way.
Progress is *done of
total*: the total is the closure of the set over normal and build
dependencies in `cargo metadata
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

**Members are named for their game.** With the guard, same-named
members are correct but rebuilt each time two projects alternate, and on
Windows a running editor's executable, hard-linked from the build
folder, would keep the other project's from being linked. 184's template
names them `<game>-editor`, `<game>-xtask` and `<game>-mcp`; the Hub
reads the editor's package name from `editor/Cargo.toml`.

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

End to end on 184's template (`tests/end_to_end.rs`, ignored by
default; CI's `standalone` job runs it under Xvfb on lavapipe):
`a_3d_project_on_a_git_tag_is_made_built_opened_and_hot_reloaded_in_its_shared_build`
copies this checkout's `HEAD` into a `file://` repository tagged with
this release's tag, makes a 3D project on that tag through the Hub's
`EngineTemplate`, builds it as a task showing its progress into
`build/<tag>/` (its `owners.ron` there, no engine crate in the
project's `target/`), opens it with `--bridge`, waits for the game
loaded with no startup repair in the editor's log, saves a change to
the game, and waits for the editor's hot reload to swap it in, with the
`--package` set the editor logged after the change the Hub's, every
engine crate's files in `build/<tag>/` unchanged and none in
`target/`. That a path engine's project is refused an upgrade before any
job is `hub_flow`'s
`a_project_on_a_path_engine_is_refused_an_upgrade_before_any_job`.
`two_projects_on_a_git_engine_share_its_build_and_1_upgrades_between_2_local_tags`
makes the same repository with a second tag, the next patch (`v0.5.3`
and `v0.5.4`), and times the builds below: the second project compiles
no engine crate (their files in `build/<tag>/` unchanged), and the
upgrade between the tags reads the second's lock from the repository
and builds. It prints `CARGO_INCREMENTAL`, `CARGO_PROFILE_DEV_DEBUG` and
`RUSTFLAGS` beside the numbers, which the Hub's cargo inherits. Also
`a_184_project_builds_its_game_and_1_editor_as_its_hot_reload_does_not_its_mcp_or_xtask`.
The release workflow's dry run waits for this branch on GitHub.

## Measurements

Measured by `tests/end_to_end.rs` on 2026-12-19 in the development
container: 4 cores of an Intel Xeon at 2.1 GHz, 15 GB of RAM, Linux,
cargo 1.100, the `dev`
profile as 184's template sets it, no `CARGO_INCREMENTAL` or debug
override, nothing else building. Each a 3D project from 184's
template, timed from the Hub's action to its build's end.

| What | Time |
| --- | --- |
| A clean build of a new project's editor (engine by git tag, an empty build folder) | 529 s |
| The same on a path engine, in its own `target/` | 553 s |
| A second project on the same version (the engine shared) | 9.9 s |
| Opening again with nothing changed | 0.70 s (0.60 s on the path engine) |
| After a game-only edit | 4.4 s |
| The editor's hot reload, from the saved edit to the game swapped in | 5.7 s |
| An upgrade between two local tags (to `v0.5.3-trial.1`, the lock kept; `migrate`'s xtask and the engine compiled in the new version's folder) | 683 s |

These numbers are from the measuring test's run before this stage's
review: it then upgraded to `v0.5.3-trial.1` and kept the lock (the Hub
now reads the tag's lock), and asserted nothing of the engine's units;
the path-engine rows are the end-to-end test's from when it made its
project on a path engine. They stand: the two tags' locks are the same
file, so reading it changes nothing compiled, and the new assertions
only read the build folder. The tests were not run again for them.

The engine dominates: once a version's folder holds it, every other
project on it builds in seconds. An upgrade costs a clean build, since a
new tag is a new folder, plus compiling the project's xtask for
`migrate`.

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
- The spec's upgrade runs `cargo update`; 184's decision, written after
  it, forbids that, and the upgrade reseeds the engine's lock instead
  (above).
- The spec's "-p <editor> -p <game>" is the set only for 184's template;
  the Hub builds whatever set the editor's hot reload would, read the
  same way.
- The numbers were measured in the development container only, not on a
  CI runner, and the measured upgrade went to `v0.5.3-trial.1`, a
  pre-release, not to a next release; the test now tags `v0.5.4`.

## Not yet

- Old build folders are never cleaned: a version no listed project uses
  keeps its `build/<V>/` until deleted by hand.
- A New project on another patch than the Hub's own gets no `Cargo.lock`.
  (It was written from the Hub's template whatever the version until
  [decision 195a](195a-a-new-project-is-made-for-the-engines-that-read-it.md),
  which refuses one that may not read it.)
- An upgrade whose target tag's lock cannot be read keeps the project's
  lock (above): a crate new in the target release resolves to the
  newest version its requirement allows, not the one the release was
  tested with.
- An upgrade never moves the third-party versions the project's root
  `[workspace.dependencies]` names: a release that moves one of them a
  major version (`egui`, say) leaves the project's pin on the old one,
  and cargo builds both versions — the game's and the engine's types of
  it differ.
- The editor's own hot reload builds into the shared folder without
  `owners.ron`, so its build is foreign even to its own project: the
  next Hub build of that project cleans and recompiles its own crates
  (never the engine's). Right, but slower than it could be.
- A build the Hub does not run can still change a package between the
  Hub's last check and its claim; the check after compiling narrows
  that to the moment between the compile's end and the claim.
- A prebuilt engine or editor download; macOS release archives;
  installing Rust; templates beyond 2D and 3D; deleting projects from
  disk (all out of the stage).
