#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PY="${BPY_PYTHON:-/home/antigravity/.cache/bpy531-venv/bin/python}"

echo "=== [1/4] Building 2048x2048 G18 foliage atlas + Scots pine bark ==="
"$PY" "$DIR/build_atlas.py"

echo "=== [2/4] Building 8 bent-card botanical 3D assets (3 LODs each) ==="
"$PY" "$DIR/build_plants.py"

echo "=== [3/4] Rendering Cycles lookdev & eye-height slope proof sheets ==="
"$PY" "$DIR/render_sheets.py" --only atlas
"$PY" "$DIR/render_sheets.py" --only lineup --samples 12
"$PY" "$DIR/render_sheets.py" --only slope_sun --samples 12
"$PY" "$DIR/render_sheets.py" --only slope_grey --samples 12
"$PY" "$DIR/render_sheets.py" --only coast_vs_photo --samples 12

echo "=== [4/4] Running verification gates, negative tests, and determinism check ==="
"$PY" "$DIR/test_foliage.py"
