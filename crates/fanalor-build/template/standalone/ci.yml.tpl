# The game's checks, on every push to main and every pull request: formatted, lint-clean,
# its tests passing, its scenes in the engine's current format.
name: CI

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always
  # A debug build of the engine with full debug info, incremental, fills the
  # runner's disk; line numbers are all a failing test's backtrace needs.
  CARGO_PROFILE_DEV_DEBUG: "0"
  CARGO_INCREMENTAL: "0"

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      # The runner's image holds toolchains the game never uses; the engine's
      # build needs their room.
      - name: Free disk space
        run: |
          sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
          df -h /
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy, rustfmt
      - uses: Swatinem/rust-cache@v2
      # The engine's audio links ALSA and its gamepads udev, found through
      # pkg-config at build time.
      - name: ALSA and udev headers
        run: sudo apt-get update && sudo apt-get install -y libasound2-dev libudev-dev pkg-config
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
      - run: cargo xtask migrate --check
