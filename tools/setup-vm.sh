#!/usr/bin/env bash
# Prepares a fresh cloud machine. Safe to run twice.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -y -q mesa-vulkan-drivers vulkan-tools libasound2-dev libudev-dev \
  libwayland-dev libxkbcommon-dev pkg-config clang mold ffmpeg
rustup toolchain install 1.97.1 --profile minimal -c clippy -c rustfmt
vulkaninfo --summary | grep deviceName   # expect: llvmpipe
