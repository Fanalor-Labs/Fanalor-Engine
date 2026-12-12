#!/usr/bin/env bash
# CI's software Vulkan driver: lavapipe from Mesa 26.3 or later, plus any
# other packages named as arguments.
#
#   .github/scripts/mesa.sh [PACKAGE...]
#
# Ubuntu 26.04 ships Mesa 26.2.4, whose llvmpipe grows a texture's
# sample-function array in place while its queue thread writes through
# the old one (lp_texture_handle.c: llvmpipe_register_sampler's realloc
# against llvmpipe_clear_sample_functions_cache, which takes no lock). The
# use-after-free crashed CI's courtyard tests and benches inside
# lavapipe, and probably drew their corrupted frames. Mesa 26.3.0 fixed it
# (merge request 42839), so CI takes Mesa from the kisak-mesa PPA, which
# packages Mesa's stable releases for Ubuntu, until Ubuntu's own is 26.3
# (docs/decisions/164-ci-s-software-gpu-trusted-a-readback-fails.md).

set -euo pipefail

sudo add-apt-repository -y ppa:kisak/kisak-mesa
sudo apt-get update
sudo apt-get install -y libvulkan1 mesa-vulkan-drivers "$@"

version=$(dpkg-query -W -f='${Version}' mesa-vulkan-drivers)
version=${version#*:}
major=${version%%.*}
rest=${version#*.}
minor=${rest%%.*}
if [ "$major" -lt 26 ] || { [ "$major" -eq 26 ] && [ "$minor" -lt 3 ]; }; then
  echo "::error::lavapipe is Mesa $version, older than 26.3: it has the use-after-free decision 164 names"
  exit 1
fi
echo "lavapipe: Mesa $version"
