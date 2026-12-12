#!/usr/bin/env bash
# Every thread's stack in each core dump under DIR, with lavapipe's frames
# named (stage 164, docs/decisions/164-ci-s-software-gpu-trusted-a-readback-fails.md).
#
#   .github/scripts/backtraces.sh DIR
#
# A core is DIR/core.<executable>.<pid>, the executable's path with its
# slashes as `!` — `kernel.core_pattern=DIR/core.%E.%p`, as the bench and
# soak jobs set it. A run that failed without crashing left none, and this
# says so. It never fails the step itself: the job has failed already, and
# this only says where.
#
# Mesa's symbols: Ubuntu's debuginfod had none for libvulkan_lvp.so (run
# 48335655584), and ddebs.ubuntu.com's index lags the archive (on
# 2026-12-09 it had no build of the runner's 26.2.4-1ubuntu1~26.04.1), so
# the dbgsym package of exactly the installed version is fetched from
# Launchpad, which keeps every build's. The runner installs amd64v3 builds
# where the archive has them; the package whose symbols carry the
# installed driver's build ID is the one used; a driver from the
# kisak-mesa PPA (`mesa.sh`) has its symbols in the PPA. Other libraries' frames
# are named through debuginfod. Where no package matches (or Launchpad is
# down), `info sharedlibrary` prints each library's load address, so an
# unnamed frame's offset into libvulkan_lvp.so can be named later, offline.

set -uo pipefail
dir=${1:?usage: backtraces.sh DIR}

shopt -s nullglob
cores=("$dir"/core.*)
if [ ${#cores[@]} -eq 0 ]; then
  echo "no core dump in $dir: the run failed without crashing"
  exit 0
fi

sudo apt-get install -y gdb >/dev/null

lvp=/usr/lib/x86_64-linux-gnu/libvulkan_lvp.so
symbols="${RUNNER_TEMP:-/tmp}/mesa-dbgsym"
debug_dirs=/usr/lib/debug
version=$(dpkg-query -W -f='${Version}' mesa-vulkan-drivers 2>/dev/null)
version=${version#*:}
id=$(readelf -n "$lvp" 2>/dev/null | sed -n 's/.*Build ID: \([0-9a-f]*\).*/\1/p')
if [ -z "$version" ] || [ -z "$id" ]; then
  echo "::warning::no lavapipe to find symbols for ($lvp, mesa-vulkan-drivers)"
else
  found=no
  # Ubuntu's archive, or the kisak-mesa PPA `mesa.sh` installs from.
  for url in \
    "https://launchpad.net/ubuntu/+archive/primary/+files/mesa-vulkan-drivers-dbgsym_${version}_amd64v3.ddeb" \
    "https://launchpad.net/ubuntu/+archive/primary/+files/mesa-vulkan-drivers-dbgsym_${version}_amd64.ddeb" \
    "https://launchpad.net/~kisak/+archive/ubuntu/kisak-mesa/+files/mesa-vulkan-drivers-dbgsym_${version}_amd64.ddeb"; do
    ddeb="${RUNNER_TEMP:-/tmp}/mesa-vulkan-drivers-dbgsym.ddeb"
    curl -fsSL --retry 3 --connect-timeout 20 --max-time 600 -o "$ddeb" "$url" || continue
    rm -rf "$symbols"
    dpkg-deb -x "$ddeb" "$symbols" || continue
    if [ -f "$symbols/usr/lib/debug/.build-id/${id:0:2}/${id:2}.debug" ]; then
      echo "lavapipe's symbols (build ID $id): $url"
      debug_dirs="$symbols/usr/lib/debug:$debug_dirs"
      found=yes
      break
    fi
    echo "$url holds no symbols for lavapipe's build ID $id"
  done
  if [ "$found" = no ]; then
    echo "::warning::no Mesa debug symbols for lavapipe $version (build ID $id): its frames stay unnamed"
  fi
fi

export DEBUGINFOD_URLS=${DEBUGINFOD_URLS:-https://debuginfod.ubuntu.com}
for core in "${cores[@]}"; do
  name=${core##*/core.}
  exe=$(echo "${name%.*}" | tr '!' '/')
  echo "::group::$exe, core $core"
  # Nothing a downloaded package holds may run (`auto-load off`: no
  # Python or gdb scripts beside the symbols); a stuck download of
  # symbols through debuginfod ends with the step instead of the job.
  timeout 1200 gdb -batch -iex "set auto-load off" -iex "set debuginfod enabled on" \
    -iex "set debug-file-directory $debug_dirs" \
    -ex "info threads" -ex "thread apply all bt" -ex "info sharedlibrary" "$exe" "$core" \
    || echo "::warning::gdb on $core stopped: exit $?"
  echo "::endgroup::"
done
exit 0
