#!/usr/bin/env bash
# The API a 0.6.x patch keeps, checked by cargo-semver-checks (stage 173b,
# docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md).
#
#   .github/scripts/semver.sh BASE_SHA HEAD_REF
#
# Nothing before 0.6: the workspace's version (the one release PRs bump)
# below 0.6.0 means the 0.6 work is still a minor, free to break.
#
# 1. Every pull request: its own change, HEAD against BASE_SHA (the
#    pull request's base), judged as a patch. A break that lands on main on
#    purpose (a minor's) is red on its own pull request only; the next
#    pull request compares with a base that already has it.
# 2. When the pull request is a patch release: HEAD against
#    the newest `vX.Y.*` tag of the workspace's own X.Y in HEAD's history
#    (pre-release tags, with a `-`, left out), judged as a patch too, so
#    everything merged since that release is checked at once. A patch
#    release is a `release/*` branch, or a workspace version other than the
#    tag's. A minor's release branch has no tag of its X.Y yet, and skips
#    this half, saying so. A tag outside HEAD's history is not its past:
#    v0.6.7, tagged on support/0.6, says nothing about main until that
#    branch is merged there, and main, its version still 0.6.6 and the next
#    minor's breaks in it, is no patch of it (stage 187).
#
# Packages left out of both, each named: the sample games (a manifest
# under games/, not API) and any package the baseline does not have —
# cargo-semver-checks stops with "package `X` not found" on one (0.52.0,
# src/rustdoc_gen.rs). A new crate has no API to keep yet. `publish =
# false` packages are skipped by the tool itself.
#
# DRY_RUN=1 prints the cargo-semver-checks commands instead of running
# them.
set -euo pipefail

base=${1:?BASE_SHA}
head_ref=${2:-}
root=$(git rev-parse --show-toplevel)
scratch=$(mktemp -d)
trap 'git -C "$root" worktree remove --force "$scratch/baseline" 2>/dev/null || true; rm -rf "$scratch"' EXIT

# name<TAB>manifest path<TAB>publishable, for every package of the
# workspace in DIR (`publish = false` is an empty list in cargo's metadata).
packages() {
    cargo metadata --no-deps --format-version 1 --manifest-path "$1/Cargo.toml" |
        jq -r '.packages[] | [.name, .manifest_path, (.publish != [])] | @tsv'
}

# HEAD against REV, the packages REV lacks and the games left out.
check() {
    local rev=$1 what=$2
    git -C "$root" worktree add --detach --quiet "$scratch/baseline" "$rev"
    packages "$scratch/baseline" | cut -f1 | sort -u >"$scratch/then"
    git -C "$root" worktree remove --force "$scratch/baseline"
    local args=() kept=0 name manifest publishable
    while IFS=$'\t' read -r name manifest publishable; do
        case $manifest in
        "$root"/games/*)
            args+=(--exclude "$name")
            ;;
        *)
            if grep -qxF "$name" "$scratch/then"; then
                [ "$publishable" = true ] && kept=$((kept + 1))
            else
                echo "::notice::$name is not in $what ($rev): a new package, nothing to keep yet"
                args+=(--exclude "$name")
            fi
            ;;
        esac
    done < <(packages "$root")
    if [ "$kept" = 0 ]; then
        echo "::notice::no published package of HEAD is in $what ($rev): nothing to compare"
        return 0
    fi
    echo "HEAD against $what ($rev), as a patch"
    local command=(cargo semver-checks --workspace "${args[@]}" --release-type patch --baseline-rev "$rev")
    if [ "${DRY_RUN:-}" = 1 ]; then
        echo "${command[*]}"
    else
        "${command[@]}"
    fi
}

version=$(cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" |
    jq -r '[.packages[] | select(.manifest_path | contains("/crates/")) | .version] | first')
minor=$(echo "$version" | cut -d. -f1-2)
if [ "$(printf '%s\n' 0.6 "$minor" | sort -V | head -n 1)" != 0.6 ]; then
    echo "::notice::version $version: the API is kept from 0.6.0 on, nothing is compared"
    exit 0
fi

status=0
check "$base" "the pull request's base" || status=1

tags=$(git -C "$root" tag --merged HEAD --list "v$minor.*")
tag=$(echo "$tags" | grep -v -- - | sort -V | tail -n 1 || true)
if [ -z "$tag" ]; then
    echo "::notice::no v$minor.* tag in HEAD's history yet: only the pull request's own change is checked"
elif [[ $head_ref == release/* ]] || [ "v$version" != "$tag" ]; then
    check "$tag" "the newest $minor release" || status=1
else
    echo "version $version is the $tag release's: not a patch release, the tag is not compared"
fi
exit $status
