#!/usr/bin/env python3
"""Unified deterministic headless Blender (bpy 5.3.1) generator for all maritime & harbor props.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch all --cook
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch deck --cook --check-determinism
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch harbor --only lobster_creel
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

from common import LOD_TRI_LIMITS, MAX_COLLISION_HULLS  # noqa: E402
from registry import discover_batches  # noqa: E402


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def build_batches(
    batches_to_run: list[str],
    registry: dict[str, tuple[list[str], dict]],
    out_root: Path,
    only: list[str] | None = None,
    recipes_dir: Path | None = None,
    flat_out: bool = False,
) -> list[dict]:
    available: set[str] = set()
    for b in batches_to_run:
        available.update(registry[b][1].keys())
    unknown = set(only or []) - available
    if unknown:
        raise SystemExit(f"Unknown prop(s) in selected batch(es) {batches_to_run}: {sorted(unknown)}")

    results: list[dict] = []
    for batch in batches_to_run:
        order, builders = registry[batch]
        names = [n for n in order if not only or n in only]
        batch_out = out_root if flat_out else (out_root / batch)
        for name in names:
            t0 = time.perf_counter()
            info = builders[name](batch_out, recipes_dir=recipes_dir)
            info["batch"] = batch
            info["seconds"] = round(time.perf_counter() - t0, 3)
            info["sha256"] = sha256_file(Path(info["glb"]))
            results.append(info)
    return results


def cook_recipes(
    recipe_paths: list[Path],
    cook_out: Path,
    poses: bool = False,
    cooker_script: Path | None = None,
) -> dict[str, tuple[int, str]]:
    """Run tools/cooker/cook.mjs on generated recipes and return {filename: (bytes, sha256)}."""
    cook_out.mkdir(parents=True, exist_ok=True)
    cooker = cooker_script if cooker_script is not None else (REPO_ROOT / "tools" / "cooker" / "cook.mjs")
    cmd = ["node", str(cooker), *[str(p) for p in recipe_paths], "--out", str(cook_out)]
    if poses:
        cmd.append("--poses")
    proc = subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, capture_output=True, text=True)
    if proc.stdout.strip():
        print(proc.stdout.rstrip())
    if proc.stderr.strip():
        print(proc.stderr.rstrip(), file=sys.stderr)

    cooked_map: dict[str, tuple[int, str]] = {}
    for rp in recipe_paths:
        stem = rp.name.replace(".cook.json", "")
        for suffix in (".glb", ".astc.glb", ".model.ron", ".report.json", ".poses.json"):
            p = cook_out / f"{stem}{suffix}"
            if p.is_file():
                cooked_map[p.name] = (p.stat().st_size, sha256_file(p))
    return cooked_map


def print_table(results: list[dict]) -> None:
    header = (
        f"{'Batch':<9} {'Prop':<18} {'LOD0':>5} {'LOD1':>5} {'LOD2':>4} {'Hulls':>5} "
        f"{'RawGLB':>8} {'Dims (W x H x D m)':<23} {'SHA256[:12]'}"
    )
    print(header)
    print("-" * len(header))
    total_bytes = 0
    for r in results:
        t0, t1, t2 = r["tris"][0], r["tris"][1], r["tris"][2]
        w, h, d = r["dims_m_xyz"]
        total_bytes += r["bytes"]
        print(
            f"{r['batch']:<9} {r['name']:<18} {t0:>5d} {t1:>5d} {t2:>4d} {r['hulls']:>5d} "
            f"{r['bytes']/1024:>6.1f}KB {w:5.2f} x {h:5.2f} x {d:5.2f} m  {r['sha256'][:12]}"
        )
    print("-" * len(header))
    print(
        f"Total: {len(results)} props, {total_bytes/1024:.1f} KB raw GLBs "
        f"(limits: LOD0<={LOD_TRI_LIMITS[0]}, LOD1<={LOD_TRI_LIMITS[1]}, "
        f"LOD2<={LOD_TRI_LIMITS[2]}, hulls<={MAX_COLLISION_HULLS})"
    )


def main() -> int:
    registry = discover_batches()
    batch_choices = [*registry.keys(), "all"]

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--batch",
        choices=batch_choices,
        default="all",
        help="Prop batch to generate (or 'all' for every installed batch).",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=None,
        help="Root output folder for raw GLBs/recipes (default: out/props/<batch>).",
    )
    parser.add_argument(
        "--recipes-dir",
        type=Path,
        default=None,
        help="Directory to emit committed .cook.json & .solids.json recipes (default when --cook: tools/props/recipes).",
    )
    parser.add_argument(
        "--cook",
        action="store_true",
        help="Cook generated props with tools/cooker/cook.mjs into --cook-out (default: tools/props/out).",
    )
    parser.add_argument(
        "--cook-out",
        type=Path,
        default=None,
        help="Output folder for cooked .glb/.astc.glb/.model.ron/.report.json (default: tools/props/out).",
    )
    parser.add_argument(
        "--cooker",
        type=Path,
        default=None,
        help="Optional override path to cook.mjs (default: tools/cooker/cook.mjs).",
    )
    parser.add_argument("--poses", action="store_true", help="Pass --poses to tools/cooker/cook.mjs.")
    parser.add_argument("--only", type=str, default="", help="Comma-separated subset of prop names.")
    parser.add_argument("--json", type=Path, default=None, help="Optional path to write JSON build report.")
    parser.add_argument(
        "--check-determinism",
        action="store_true",
        help="Run a second fresh build (and cook when --cook) into a temp directory and assert 100% byte-identical outputs.",
    )
    args = parser.parse_args()

    batches_to_run = list(registry.keys()) if args.batch == "all" else [args.batch]
    flat_out = args.out is not None and args.batch != "all"
    out_root = args.out.resolve() if args.out else (REPO_ROOT / "out" / "props")
    recipes_dir = args.recipes_dir.resolve() if args.recipes_dir else (HERE / "recipes" if args.cook else None)
    cook_out = args.cook_out.resolve() if args.cook_out else (HERE / "out")
    only = [s.strip() for s in args.only.split(",") if s.strip()] if args.only else None

    results = build_batches(
        batches_to_run,
        registry,
        out_root,
        only=only,
        recipes_dir=recipes_dir,
        flat_out=flat_out,
    )
    print_table(results)

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")

    cooked_first: dict[str, tuple[int, str]] | None = None
    if args.cook:
        if recipes_dir is not None:
            recipe_paths = [recipes_dir / f"{r['name']}.cook.json" for r in results]
        else:
            recipe_paths = [Path(r["glb"]).with_suffix(".cook.json") for r in results]
        cooked_first = cook_recipes(recipe_paths, cook_out, poses=args.poses, cooker_script=args.cooker)
        total_cooked = sum(sz for sz, _ in cooked_first.values())
        print(f"Cooked {len(cooked_first)} files into {cook_out} ({total_cooked/1024:.1f} KB total).")

    if args.check_determinism:
        with tempfile.TemporaryDirectory(prefix="props-det-") as tmp:
            tmp_raw = Path(tmp) / "raw"
            second = build_batches(batches_to_run, registry, tmp_raw, only=only, flat_out=flat_out)
            mismatches = [
                (a["name"], a["sha256"], b["sha256"])
                for a, b in zip(results, second)
                if a["sha256"] != b["sha256"]
            ]
            if mismatches:
                for name, ha, hb in mismatches:
                    print(f"DETERMINISM FAIL (raw): {name}: {ha} != {hb}", file=sys.stderr)
                return 1
            print(f"DETERMINISM PASS (raw): all {len(results)} GLBs are 100% byte-identical across runs.")

            if args.cook and cooked_first is not None:
                tmp_cooked = Path(tmp) / "cooked"
                recipe_paths_2 = [Path(r["glb"]).with_suffix(".cook.json") for r in second]
                cooked_second = cook_recipes(recipe_paths_2, tmp_cooked, poses=args.poses, cooker_script=args.cooker)
                cooked_mismatches = []
                for fname, (_, ha) in cooked_first.items():
                    hb = cooked_second.get(fname, (None, None))[1]
                    if ha != hb:
                        cooked_mismatches.append((fname, ha, hb))
                if cooked_mismatches:
                    for fname, ha, hb in cooked_mismatches:
                        print(f"DETERMINISM FAIL (cooked): {fname}: {ha} != {hb}", file=sys.stderr)
                    return 1
                print(
                    f"DETERMINISM PASS (cooked): all {len(cooked_first)} cooked files are 100% byte-identical across runs."
                )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
