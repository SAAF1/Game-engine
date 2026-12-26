#!/usr/bin/env python3
"""Deterministic headless Blender (bpy 5.3.1) generator for Ship Rigging, Spars & Deck Seamanship Props.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-rigging/make.py --cook --check-determinism
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props-rigging/make.py --only deadeye_lanyard,double_block
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import bpy  # noqa: E402,F401 — initializes Blender Python runtime before bmesh/mathutils imports
from rigging import RIGGING_ORDER, RIGGING_PROPS  # noqa: E402
from rigging.common import LOD_TRI_LIMITS, MAX_COLLISION_HULLS  # noqa: E402

FALLBACK_COOKER = Path("/home/antigravity/SAAF1/worktrees/lane5-props/tools/cooker/cook.mjs")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_cooker(explicit: Path | None) -> Path:
    if explicit is not None:
        return explicit.resolve()
    local = REPO_ROOT / "tools" / "cooker" / "cook.mjs"
    if (local.parent / "node_modules").exists():
        return local
    if (FALLBACK_COOKER.parent / "node_modules").exists():
        return FALLBACK_COOKER
    return local


def build_rigging(out_dir: Path, only: list[str] | None = None, recipes_dir: Path | None = None) -> list[dict]:
    names = [n for n in RIGGING_ORDER if not only or n in only]
    unknown = set(only or []) - set(RIGGING_PROPS.keys())
    if unknown:
        raise SystemExit(f"Unknown rigging prop(s): {sorted(unknown)}")

    results: list[dict] = []
    for name in names:
        t0 = time.perf_counter()
        info = RIGGING_PROPS[name](out_dir, recipes_dir=recipes_dir)
        info["seconds"] = round(time.perf_counter() - t0, 3)
        info["sha256"] = sha256_file(Path(info["glb"]))
        results.append(info)
    return results


def cook_rigging(recipe_paths: list[Path], cook_out: Path, cooker: Path) -> dict[str, tuple[int, str]]:
    cook_out.mkdir(parents=True, exist_ok=True)
    cmd = ["node", str(cooker), *[str(p) for p in recipe_paths], "--out", str(cook_out)]
    proc = subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, capture_output=True, text=True)
    if proc.stdout.strip():
        print(proc.stdout.rstrip())
    if proc.stderr.strip():
        print(proc.stderr.rstrip(), file=sys.stderr)

    stems = {p.name.removesuffix(".cook.json") for p in recipe_paths}
    cooked_map: dict[str, tuple[int, str]] = {}
    for p in sorted(cook_out.iterdir()):
        if not p.is_file():
            continue
        if any(p.name.startswith(f"{stem}.") for stem in stems):
            cooked_map[p.name] = (p.stat().st_size, sha256_file(p))
    return cooked_map


def print_table(results: list[dict]) -> None:
    header = (
        f"{'Prop':<20} {'LOD0':>6} {'LOD1':>6} {'LOD2':>5} {'Hulls':>5} "
        f"{'Size':>8} {'Dims (W x H x D m)':<24} {'SHA256[:12]'}"
    )
    print(header)
    print("-" * len(header))
    total_bytes = 0
    for r in results:
        t0, t1, t2 = r["tris"][0], r["tris"][1], r["tris"][2]
        w, h, d = r["dims_m_xyz"]
        total_bytes += r["bytes"]
        print(
            f"{r['name']:<20} {t0:>6d} {t1:>6d} {t2:>5d} {r['hulls']:>5d} "
            f"{r['bytes']/1024:>6.1f}KB {w:5.2f} x {h:5.2f} x {d:5.2f} m   {r['sha256'][:12]}"
        )
    print("-" * len(header))
    print(
        f"Total: {len(results)} props, {total_bytes/1024:.1f} KB raw GLBs "
        f"(limits: LOD0<={LOD_TRI_LIMITS[0]}, LOD1<={LOD_TRI_LIMITS[1]}, "
        f"LOD2<={LOD_TRI_LIMITS[2]}, hulls<={MAX_COLLISION_HULLS})"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=None, help="Output folder for raw GLBs (default: /tmp/props-rigging-raw).")
    parser.add_argument("--recipes-dir", type=Path, default=None, help="Committed recipe dir (default when --cook: tools/props-rigging/recipes).")
    parser.add_argument("--cook", action="store_true", help="Cook generated props with tools/cooker/cook.mjs.")
    parser.add_argument("--cook-out", type=Path, default=None, help="Output folder for cooked files (default: tools/props-rigging/out).")
    parser.add_argument("--cooker", type=Path, default=None, help="Path to tools/cooker/cook.mjs.")
    parser.add_argument("--only", type=str, default="", help="Comma-separated subset of prop names.")
    parser.add_argument("--json", type=Path, default=None, help="Optional JSON summary output path.")
    parser.add_argument("--check-determinism", action="store_true", help="Build (and cook) twice and assert byte-identical outputs.")
    args = parser.parse_args()

    out_dir = args.out.resolve() if args.out else Path("/tmp/props-rigging-raw")
    recipes_dir = args.recipes_dir.resolve() if args.recipes_dir else (HERE / "recipes" if args.cook else None)
    cook_out = args.cook_out.resolve() if args.cook_out else (HERE / "out")
    cooker = resolve_cooker(args.cooker)
    only = [s.strip() for s in args.only.split(",") if s.strip()] if args.only else None

    results = build_rigging(out_dir, only=only, recipes_dir=recipes_dir)
    print_table(results)

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")

    cooked_first: dict[str, tuple[int, str]] | None = None
    if args.cook:
        recipe_source_dir = recipes_dir if recipes_dir is not None else out_dir
        recipe_paths = [recipe_source_dir / f"{r['name']}.cook.json" for r in results]
        cooked_first = cook_rigging(recipe_paths, cook_out, cooker)
        total_cooked = sum(sz for sz, _ in cooked_first.values())
        print(f"Cooked {len(cooked_first)} files via {cooker} into {cook_out} ({total_cooked/1024:.1f} KB total).")

    if args.check_determinism:
        with tempfile.TemporaryDirectory(prefix="rigging-props-det-") as tmp:
            tmp_raw = Path(tmp) / "raw"
            second = build_rigging(tmp_raw, only=only)
            mismatches = [(a["name"], a["sha256"], b["sha256"]) for a, b in zip(results, second) if a["sha256"] != b["sha256"]]
            if mismatches:
                for name, ha, hb in mismatches:
                    print(f"DETERMINISM FAIL (raw): {name}: {ha} != {hb}", file=sys.stderr)
                return 1
            print(f"DETERMINISM PASS (raw): all {len(results)} GLBs are 100% byte-identical across runs.")

            if args.cook and cooked_first is not None:
                tmp_cooked = Path(tmp) / "cooked"
                recipe_paths_2 = [tmp_raw / f"{r['name']}.cook.json" for r in second]
                cooked_second = cook_rigging(recipe_paths_2, tmp_cooked, cooker)
                cooked_mismatches = [
                    (fname, ha, cooked_second.get(fname, (None, None))[1])
                    for fname, (_, ha) in cooked_first.items()
                    if ha != cooked_second.get(fname, (None, None))[1]
                ]
                if cooked_mismatches:
                    for fname, ha, hb in cooked_mismatches:
                        print(f"DETERMINISM FAIL (cooked): {fname}: {ha} != {hb}", file=sys.stderr)
                    return 1
                print(f"DETERMINISM PASS (cooked): all {len(cooked_first)} cooked files are 100% byte-identical across runs.")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
