### Changed

- **`cargo xtask bench` aligns every function to 64 bytes**
  (`crates/fanalor-bench/rustflags.txt`, added to `RUSTFLAGS`), and CI's
  bench job builds both sides with the same flags: a benchmark whose code
  did not change no longer reads 16–24 % slower because a change elsewhere
  moved its loop within its cache line (`interest/per-pair`,
  `replication3d/encode-diff`). A run saved before this compares the
  flags as well as the code.
