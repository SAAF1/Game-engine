#!/usr/bin/env bash
# Prepares a fresh cloud machine. Safe to run twice.
set -euo pipefail

sudo=()
if [ "$(id -u)" -ne 0 ]; then
  command -v sudo >/dev/null || { echo "Need root or sudo to install packages." >&2; exit 1; }
  sudo=(sudo)
fi
apt() { ${sudo[@]+"${sudo[@]}"} env DEBIAN_FRONTEND=noninteractive apt-get "$@"; }

apt update -q
apt install -y -q mesa-vulkan-drivers vulkan-tools libasound2-dev libudev-dev \
  libwayland-dev libxkbcommon-dev pkg-config clang mold ffmpeg python3-venv

command -v rustup >/dev/null || { echo "Install rustup first: https://rustup.rs" >&2; exit 1; }
rustup toolchain install 1.97.1 --profile minimal -c clippy -c rustfmt

# Cooker tools. Kept outside the repo and away from the system Python.
if ! command -v node >/dev/null || ! command -v npm >/dev/null; then apt install -y -q nodejs npm; fi
cooker_env="$HOME/.venvs/game-engine-cooker"
[ -x "$cooker_env/bin/python" ] || python3 -m venv "$cooker_env"
"$cooker_env/bin/python" -m pip install -q --disable-pip-version-check coacd==1.0.14 numpy

echo "--- ready"
vulkaninfo --summary 2>/dev/null | grep deviceName   # expect: llvmpipe
"$cooker_env/bin/python" -c 'import coacd; print("coacd ok")'
echo "node $(node --version), npm $(npm --version)"
node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 15) ? 0 : 1)' ||
  echo "WARNING: the cooker needs Node 22.15 or newer. Install it from https://nodejs.org or with: nvm install 22" >&2
