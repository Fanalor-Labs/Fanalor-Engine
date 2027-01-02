# CI builds with a Rust moved on purpose, not with the newest

CI took whatever `stable` was that day. 1.101 came out in the middle of
0.6.3, its clippy had a new lint, and `main` went red with no change of ours
(#273). It also makes a smaller wasm of the same code, so the sizes in
`docs/WEB.md` stopped comparing. The user decided on 2027-01-01 to pin it.

- **One number a workflow**: `CI_RUST` in the `env` of `ci.yml`,
  `pages.yml`, `gpu-soak.yml` and `hub-release.yml`, which every job's
  toolchain step reads. The same in the four. The `semver` job keeps a pin of
  its own, with the tool whose format it must match (decision 173b).
- **Moved in a pull request of its own**, when a minor starts or when
  something needs a newer one: the four lines, what the new clippy asks for,
  and the sandbox's wasm measured again.
- **No `rust-toolchain.toml`.** It would hold whoever clones the engine to
  that version too, a download and a full rebuild each time it moves, and it
  overrides the `semver` job's own. Someone building with an older or a newer
  stable is fine; CI is what judges.
- **A standalone game's CI** (`template/standalone/ci.yml.tpl`) stays on
  `stable`: it is the game's to pin.

**Not yet**: nothing says that a newer Rust is out, or tries one before it is
moved to.
