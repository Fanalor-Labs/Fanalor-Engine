### Fixed
- **A new game's CI no longer runs out of disk.** The workflow `cargo xtask
  new-game --standalone` writes built the engine in debug with full debug
  info and incremental files, and filled the GitHub runner's disk before its
  tests ran. It now builds without debug info or incremental files and frees
  the toolchains the runner's image holds that a game never uses. A game
  made before this edits its `.github/workflows/ci.yml` the same way.
