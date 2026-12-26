#!/usr/bin/env python3
"""Single-command deterministic generator, cooker, and determinism verifier for
Item #8 Gun-Crew Tools (9 props) and Fixed Land Props (6 props).

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_gun_and_land.py --batch all --cook --poses --check-determinism
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_gun_and_land.py --batch gun_crew --cook
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_gun_and_land.py --batch land --cook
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

from gun_crew import GUN_CREW_ORDER, GUN_CREW_PROPS  # noqa: E402
from gun_crew.common import LOD_TRI_LIMITS, MAX_COLLISION_HULLS  # noqa: E402
from land import LAND_ORDER, LAND_PROPS  # noqa: E402

ALL_ORDER = GUN_CREW_ORDER + LAND_ORDER
ALL_PROPS = {**GUN_CREW_PROPS, **LAND_PROPS}

BATCHES = {
    "gun_crew": (GUN_CREW_ORDER, GUN_CREW_PROPS),
    "land": (LAND_ORDER, LAND_PROPS),
    "all": (ALL_ORDER, ALL_PROPS),
}

DEFAULT_COOKER_FALLBACK = Path("/home/antigravity/SAAF1/worktrees/lane5-props/tools/cooker/cook.mjs")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_cooker(explicit: Path | None = None) -> Path:
    if explicit is not None:
        return explicit.resolve()
    local_cooker = REPO_ROOT / "tools" / "cooker" / "cook.mjs"
    if (local_cooker.parent / "node_modules").exists():
        return local_cooker
    if DEFAULT_COOKER_FALLBACK.exists():
        return DEFAULT_COOKER_FALLBACK
    return local_cooker


def build_batch(
    batch: str,
    out_dir: Path,
    only: list[str] | None = None,
    recipes_dir: Path | None = None,
) -> list[dict]:
    order, registry = BATCHES[batch]
    names = [n for n in order if not only or n in only]
    unknown = set(only or []) - set(registry.keys())
    if unknown:
        raise SystemExit(f"Unknown prop(s) in batch '{batch}': {sorted(unknown)}")

    results: list[dict] = []
    for name in names:
        t0 = time.perf_counter()
        info = registry[name](out_dir, recipes_dir=recipes_dir)
        info["seconds"] = round(time.perf_counter() - t0, 3)
        info["sha256"] = sha256_file(Path(info["glb"]))
        results.append(info)
    return results


def cook_batch(
    recipe_paths: list[Path],
    cook_out: Path,
    cooker: Path,
    poses: bool = False,
) -> dict[str, tuple[int, str]]:
    """Run tools/cooker/cook.mjs on generated recipes and return {filename: (bytes, sha256)}."""
    cook_out.mkdir(parents=True, exist_ok=True)
    cmd = ["node", str(cooker), *[str(p) for p in recipe_paths], "--out", str(cook_out)]
    if poses:
        cmd.append("--poses")
    proc = subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, capture_output=True, text=True)
    if proc.stdout.strip():
        print(proc.stdout.rstrip())
    if proc.stderr.strip():
        print(proc.stderr.rstrip(), file=sys.stderr)

    cooked_map: dict[str, tuple[int, str]] = {}
    for p in sorted(cook_out.iterdir()):
        if p.is_file():
            cooked_map[p.name] = (p.stat().st_size, sha256_file(p))
    return cooked_map


def print_table(results: list[dict]) -> None:
    header = (
        f"{'Prop':<14} {'LOD0':>6} {'LOD1':>6} {'LOD2':>5} {'Hulls':>5} "
        f"{'Raw':>8} {'Dims (W x H x D m)':<24} {'minY':>7} {'SHA256[:12]'}"
    )
    print(header)
    print("-" * len(header))
    total_bytes = 0
    for r in results:
        t0, t1, t2 = r["tris"][0], r["tris"][1], r["tris"][2]
        w, h, d = r["dims_m_xyz"]
        min_y = r["y_range_m"][0]
        total_bytes += r["bytes"]
        print(
            f"{r['name']:<14} {t0:>6d} {t1:>6d} {t2:>5d} {r['hulls']:>5d} "
            f"{r['bytes']/1024:>6.1f}KB {w:5.2f} x {h:5.2f} x {d:5.2f} m  {min_y:+6.3f} {r['sha256'][:12]}"
        )
    print("-" * len(header))
    print(
        f"Total: {len(results)} props, {total_bytes/1024:.1f} KB raw GLBs "
        f"(limits: LOD0<={LOD_TRI_LIMITS[0]}, LOD1<={LOD_TRI_LIMITS[1]}, "
        f"LOD2<={LOD_TRI_LIMITS[2]}, hulls<={MAX_COLLISION_HULLS})"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", choices=sorted(BATCHES.keys()), default="all")
    parser.add_argument("--out", type=Path, default=None, help="Output folder for raw GLBs (default: out/props/gun_and_land).")
    parser.add_argument("--recipes-dir", type=Path, default=None, help="Directory for committed .cook.json & .solids.json (default when --cook: tools/props/recipes).")
    parser.add_argument("--cook", action="store_true", help="Cook props with tools/cooker/cook.mjs.")
    parser.add_argument("--cook-out", type=Path, default=None, help="Cooked output folder (default: tools/props/out).")
    parser.add_argument("--cooker", type=Path, default=None, help="Path to tools/cooker/cook.mjs.")
    parser.add_argument("--poses", action="store_true", help="Pass --poses to cook.mjs for Bevy cooker-load-check.")
    parser.add_argument("--only", type=str, default="", help="Comma-separated subset of prop names.")
    parser.add_argument("--json", type=Path, default=None, help="Optional JSON build report output path.")
    parser.add_argument("--check-determinism", action="store_true", help="Run a second fresh build (& cook) and assert 100% byte-identical outputs.")
    args = parser.parse_args()

    out_dir = args.out.resolve() if args.out else (REPO_ROOT / "out" / "props" / "gun_and_land")
    recipes_dir = args.recipes_dir.resolve() if args.recipes_dir else (HERE / "recipes" if args.cook else None)
    cook_out = args.cook_out.resolve() if args.cook_out else (HERE / "out")
    cooker = resolve_cooker(args.cooker)
    only = [s.strip() for s in args.only.split(",") if s.strip()] if args.only else None

    results = build_batch(args.batch, out_dir, only=only, recipes_dir=recipes_dir)
    print_table(results)

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")

    cooked_first: dict[str, tuple[int, str]] | None = None
    if args.cook:
        recipe_src = recipes_dir if recipes_dir is not None else out_dir
        recipe_paths = [recipe_src / f"{r['name']}.cook.json" for r in results]
        cooked_first = cook_batch(recipe_paths, cook_out, cooker=cooker, poses=args.poses)
        # Filter to only files produced for this batch's props
        names_set = {r["name"] for r in results}
        batch_cooked = {k: v for k, v in cooked_first.items() if k.split(".", 1)[0] in names_set}
        total_cooked = sum(sz for sz, _ in batch_cooked.values())
        print(f"Cooked {len(batch_cooked)} files into {cook_out} ({total_cooked/1024:.1f} KB total).")

    if args.check_determinism:
        with tempfile.TemporaryDirectory(prefix="gun-land-det-") as tmp:
            tmp_raw = Path(tmp) / "raw"
            second = build_batch(args.batch, tmp_raw, only=only)
            mismatches = [(a["name"], a["sha256"], b["sha256"]) for a, b in zip(results, second) if a["sha256"] != b["sha256"]]
            if mismatches:
                for name, ha, hb in mismatches:
                    print(f"DETERMINISM FAIL (raw): {name}: {ha} != {hb}", file=sys.stderr)
                return 1
            print(f"DETERMINISM PASS (raw): all {len(results)} GLBs are 100% byte-identical across runs.")

            if args.cook and cooked_first is not None:
                tmp_cooked = Path(tmp) / "cooked"
                recipe_paths_2 = [tmp_raw / f"{r['name']}.cook.json" for r in second]
                cooked_second = cook_batch(recipe_paths_2, tmp_cooked, cooker=cooker, poses=False)
                names_set = {r["name"] for r in results}
                cooked_mismatches = []
                for fname, (_, ha) in cooked_first.items():
                    if fname.endswith(".poses.json"):
                        continue
                    if fname.split(".", 1)[0] not in names_set:
                        continue
                    hb = cooked_second.get(fname, (None, None))[1]
                    if ha != hb:
                        cooked_mismatches.append((fname, ha, hb))
                if cooked_mismatches:
                    for fname, ha, hb in cooked_mismatches:
                        print(f"DETERMINISM FAIL (cooked): {fname}: {ha} != {hb}", file=sys.stderr)
                    return 1
                print(
                    f"DETERMINISM PASS (cooked): all {len(cooked_second)} cooked files (.glb/.astc.glb/.model.ron/.report.json) are 100% byte-identical across runs."
                )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
