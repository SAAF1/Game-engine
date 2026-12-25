#!/usr/bin/env bash
# Workshop tools: Blender as a Python module and friends in .venv, plus the two public data sets. Safe to run twice.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
data="${CHARACTER_CACHE:-$HOME/.cache/game-engine-characters}"
command -v uv >/dev/null || python3 -m pip install -q uv
[ -x "$here/.venv/bin/python" ] || uv venv -q --python 3.13 "$here/.venv"
uv pip install -q --python "$here/.venv/bin/python" -r "$here/requirements.txt"
mkdir -p "$data"
fetch() { # name, url, commit
  if [ ! -d "$data/$1/.git" ]; then
    git init -q "$data/$1" && git -C "$data/$1" remote add origin "$2"
  fi
  git -C "$data/$1" cat-file -e "$3^{commit}" 2>/dev/null || GIT_LFS_SKIP_SMUDGE=1 git -C "$data/$1" fetch -q --depth 1 origin "$3"
  GIT_LFS_SKIP_SMUDGE=1 git -C "$data/$1" checkout -q "$3"
}
fetch ict-facekit https://github.com/USC-ICT/ICT-FaceKit da5f95a607f5e6b37755b38d3385d7f2853732e5
fetch mpfb2 https://github.com/makehumancommunity/mpfb2 30c159e4632ce72a6c0c6ec9650987cf432608cc
echo "--- workshop ready"
