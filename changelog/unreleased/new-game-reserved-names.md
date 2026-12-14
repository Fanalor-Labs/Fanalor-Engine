### Fixed
- **`cargo xtask new-game` refuses a name Rust's own code takes**
  (decision 169): a keyword — the Reference's 37 strict and 14 reserved
  keywords of every edition up to 2024, `fn`, `self`, `try` and `gen`
  among them — and a crate of the built-in library a program names
  without a dependency (`std`, `core`, `alloc`, `proc-macro`, `test`).
  Until now the game was written, the workspace still loaded, and only
  that game failed to build: its binary and tests name its library by
  its crate (`use fn::…`), and a library called `std` or `core` stands
  for the built-in one there. The error names the keyword or crate and
  why, before anything is written, in 2D and 3D; a name that only
  contains one (`fn2`, `my-std`, `test-game`) and the weak keywords
  (`union`, `raw`, `safe`) are still made.
