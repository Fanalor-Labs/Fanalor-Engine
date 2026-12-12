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

# The step's other packages come from the archive, before the PPA is in
# the picture: pinned to the PPA, one transaction with them could not be
# solved (run 48978915730: libasound2-dev against libdisplay-info3).
sudo apt-get update
if [ $# -gt 0 ]; then
  sudo apt-get install -y "$@"
fi

sudo add-apt-repository -y ppa:kisak/kisak-mesa
# The runner's apt reads `amd64v3` indexes (`APT::Architecture-Variants
# "amd64v3"`), and a PPA publishes an `amd64v3` index holding only its
# `all` packages, so the PPA's Mesa was never a candidate (runs
# 48979176935, 48979266250). The PPA's source reads its `amd64` index
# instead; the archive stays on its v3 builds.
sudo sed -i '/^Components:/a Architectures: amd64' /etc/apt/sources.list.d/kisak-ubuntu-kisak-mesa-*.sources
# The PPA's packages are pinned above the archive's, so its Mesa wins.
printf 'Package: *\nPin: release o=LP-PPA-kisak-kisak-mesa\nPin-Priority: 1001\n' |
  sudo tee /etc/apt/preferences.d/kisak-mesa >/dev/null
sudo apt-get update
apt-cache policy mesa-vulkan-drivers
if ! sudo apt-get install -y libvulkan1 mesa-vulkan-drivers; then
  apt-cache policy mesa-vulkan-drivers mesa-libgallium libdisplay-info3 libdrm2 libllvm21 || true
  apt-config dump | grep -iE 'arch|variant' || true
  dpkg --print-architecture; dpkg --print-foreign-architectures || true
  grep -rH . /etc/apt/sources.list.d/ 2>/dev/null | grep -i kisak || true
  ls /var/lib/apt/lists/ | grep -i kisak || true
  echo "::error::Mesa from the kisak-mesa PPA did not install"
  exit 1
fi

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
