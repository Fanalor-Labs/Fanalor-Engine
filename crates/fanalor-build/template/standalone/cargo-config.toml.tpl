# `cargo xtask <task>`: the engine's game tasks — dist, dist --web, pack,
# pack-atlas, migrate — on this workspace (xtask/).
[alias]
xtask = "run --quiet --package {{package}}-xtask --"

# The engine is a git dependency: fetched with this machine's git, so its
# credentials reach the engine's repository whether it is public or not.
[net]
git-fetch-with-cli = true
