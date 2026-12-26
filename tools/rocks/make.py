#!/usr/bin/env python3
"""Deterministic headless Blender (bpy 5.3.1) generator & baker for 6 northern coastal rocks.

Builds all 6 coastal rock archetypes at >= 60,000 triangles (81,920 tris each), decimates to
LOD0 <= 6,000, LOD1 <= 1,500, LOD2 <= 300, unwraps into 6 clean contiguous UV islands, bakes
1024x1024 OpenGL (+Y) tangent-space normal maps and AO cavity masks in Cycles CPU, builds
<= 8 convex collision hulls per rock, cooks via tools/cooker, and verifies byte-identical
determinism across runs.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/make.py --cook --save-highpoly
    /home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/make.py --cook --check-determinism
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from bake_and_export import (  # noqa: E402
    LOD_TRI_LIMITS,
    MAX_COLLISION_HULLS,
    build_and_bake_rock,
)
from rock_sculpt import MIN_HIGHPOLY_TRIS, ROCK_ORDER, ROCK_SPECS  # noqa: E402

MAX_ROCKS = 6
FALLBACK_NODE_MODULES = Path("/home/antigravity/SAAF1/worktrees/lane5-props/tools/cooker/node_modules")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_cooker_script(explicit: Path | None = None) -> Path:
    """Resolve tools/cooker/cook.mjs (from origin/main with solids & look.untile support).

    If this worktree does not have tools/cooker/node_modules installed, stages a read-only
    copy of tools/cooker in /tmp/rocks-cooker-main with node_modules symlinked from the
    shared worktree cache, touching zero files outside tools/rocks/.
    """
    if explicit is not None:
        return explicit.resolve()
    local_cooker = REPO_ROOT / "tools" / "cooker" / "cook.mjs"
    if (REPO_ROOT / "tools" / "cooker" / "node_modules").exists():
        return local_cooker
    if FALLBACK_NODE_MODULES.exists():
        staged = Path(tempfile.gettempdir()) / "rocks-cooker-main"
        if not (staged / "cook.mjs").exists() or not (staged / "node_modules").exists():
            if staged.exists():
                shutil.rmtree(staged)
            shutil.copytree(REPO_ROOT / "tools" / "cooker", staged)
            os.symlink(FALLBACK_NODE_MODULES, staged / "node_modules")
        return staged / "cook.mjs"
    return local_cooker


def build_all(
    raw_dir: Path,
    maps_dir: Path,
    recipes_dir: Path | None = None,
    only: list[str] | None = None,
    save_highpoly: bool = False,
    cook_mode: str = "surface_rock",
    webp_quality: int = 90,
) -> list[dict]:
    names = [n for n in ROCK_ORDER if not only or n in only]
    unknown = set(only or []) - set(ROCK_SPECS.keys())
    if unknown:
        raise SystemExit(f"Unknown rock(s): {sorted(unknown)}. Valid: {ROCK_ORDER}")
    if len(names) > MAX_ROCKS:
        raise SystemExit(f"Too many rocks ({len(names)} > {MAX_ROCKS})")

    results: list[dict] = []
    for name in names:
        spec = ROCK_SPECS[name]
        info = build_and_bake_rock(
            spec=spec,
            raw_dir=raw_dir,
            maps_dir=maps_dir,
            recipes_dir=recipes_dir,
            save_highpoly_glb=save_highpoly,
            cook_mode=cook_mode,
            webp_quality=webp_quality,
        )
        info["raw_glb_sha256"] = sha256_file(Path(info["glb"]))
        info["normal_sha256"] = sha256_file(Path(info["bake"]["normal_path"]))
        info["ao_sha256"] = sha256_file(Path(info["bake"]["ao_path"]))
        results.append(info)
    return results


def cook_rocks(
    recipe_paths: list[Path],
    cook_out: Path,
    cooker_script: Path,
    poses: bool = False,
) -> dict[str, tuple[int, str]]:
    cook_out.mkdir(parents=True, exist_ok=True)
    cmd = ["node", str(cooker_script), *[str(p) for p in recipe_paths], "--out", str(cook_out)]
    if poses:
        cmd.append("--poses")
    proc = subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, capture_output=True, text=True)
    if proc.stdout.strip():
        print(proc.stdout.rstrip())
    if proc.stderr.strip():
        print(proc.stderr.rstrip(), file=sys.stderr)
    cooked: dict[str, tuple[int, str]] = {}
    for p in sorted(cook_out.iterdir()):
        if p.is_file():
            cooked[p.name] = (p.stat().st_size, sha256_file(p))
    return cooked


def print_summary(results: list[dict]) -> None:
    header = (
        f"{'Rock':<22} {'HP Tris':>8} {'LOD0':>6} {'LOD1':>6} {'LOD2':>5} "
        f"{'Hulls':>5} {'UVs':>3} {'NorKB':>6} {'StdRG':>11} {'Dims (W x H x D m)':<22} {'Time':>5}"
    )
    print(header)
    print("-" * len(header))
    for r in results:
        b = r["bake"]
        w, h, d = r["dims_m_xyz"]
        std_rg = f"{b['std_rgb'][0]:4.1f}/{b['std_rgb'][1]:4.1f}"
        print(
            f"{r['name']:<22} {r['highpoly_tris']:>8d} {r['tris'][0]:>6d} {r['tris'][1]:>6d} "
            f"{r['tris'][2]:>5d} {r['hulls']:>5d} {r['uv_islands']:>3d} "
            f"{b['normal_bytes']/1024:>6.1f} {std_rg:>11} "
            f"{w:5.2f} x {h:5.2f} x {d:5.2f} m  {r['seconds']:4.1f}s"
        )
    print("-" * len(header))
    print(
        f"Total: {len(results)} rocks (limits: HP>={MIN_HIGHPOLY_TRIS}, "
        f"LOD0<={LOD_TRI_LIMITS[0]}, LOD1<={LOD_TRI_LIMITS[1]}, LOD2<={LOD_TRI_LIMITS[2]}, "
        f"hulls<={MAX_COLLISION_HULLS}, rocks<={MAX_ROCKS})"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--raw-dir",
        type=Path,
        default=None,
        help="Scratch output dir for raw & high-poly GLBs (default: /tmp/q3-rocks-raw).",
    )
    parser.add_argument(
        "--maps-dir",
        type=Path,
        default=None,
        help="Output dir for 1024x1024 baked normal & AO WebP maps (default: tools/rocks/maps).",
    )
    parser.add_argument(
        "--recipes-dir",
        type=Path,
        default=None,
        help="Output dir for .cook.json & .solids.json recipes (default: tools/rocks/recipes).",
    )
    parser.add_argument(
        "--cook",
        action="store_true",
        help="Cook generated rocks with tools/cooker into --cook-out (default: tools/rocks/out).",
    )
    parser.add_argument(
        "--cook-out",
        type=Path,
        default=None,
        help="Output dir for cooked .glb/.astc.glb/.model.ron/.report.json (default: tools/rocks/out).",
    )
    parser.add_argument(
        "--cooker",
        type=Path,
        default=None,
        help="Optional explicit path to tools/cooker/cook.mjs.",
    )
    parser.add_argument("--poses", action="store_true", help="Pass --poses to tools/cooker/cook.mjs.")
    parser.add_argument("--save-highpoly", action="store_true", help="Also export >=65k high-poly GLBs to --raw-dir for bake comparison renders.")
    parser.add_argument("--only", type=str, default="", help="Comma-separated subset of rock names.")
    parser.add_argument("--webp-quality", type=int, default=90, help="WebP quality for 1024x1024 normal maps (default: 90).")
    parser.add_argument(
        "--cook-mode",
        choices=["surface_rock", "baked_normal"],
        default="surface_rock",
        help="Cook mode: surface_rock (lean shared-surface GLBs + external normal maps) or baked_normal (embeds 1024 KTX2 normals).",
    )
    parser.add_argument(
        "--manifest",
        type=Path,
        default=None,
        help="Write JSON build manifest (default: tools/rocks/manifest.json when building all rocks).",
    )
    parser.add_argument(
        "--check-determinism",
        action="store_true",
        help="Run a second fresh build (and cook when --cook) into a temp dir and assert 100%% byte-identical outputs.",
    )
    args = parser.parse_args()

    raw_dir = args.raw_dir.resolve() if args.raw_dir else (Path(tempfile.gettempdir()) / "q3-rocks-raw")
    maps_dir = args.maps_dir.resolve() if args.maps_dir else (HERE / "maps")
    recipes_dir = args.recipes_dir.resolve() if args.recipes_dir else (HERE / "recipes")
    cook_out = args.cook_out.resolve() if args.cook_out else (HERE / "out")
    only = [s.strip() for s in args.only.split(",") if s.strip()] if args.only else None

    results = build_all(
        raw_dir=raw_dir,
        maps_dir=maps_dir,
        recipes_dir=recipes_dir,
        only=only,
        save_highpoly=args.save_highpoly,
        cook_mode=args.cook_mode,
        webp_quality=args.webp_quality,
    )
    print_summary(results)

    cooker_script = resolve_cooker_script(args.cooker)
    cooked_first: dict[str, tuple[int, str]] | None = None
    if args.cook:
        recipe_paths = [recipes_dir / f"{r['name']}.cook.json" for r in results]
        cooked_first = cook_rocks(recipe_paths, cook_out, cooker_script=cooker_script, poses=args.poses)
        total_cooked = sum(sz for sz, _ in cooked_first.values())
        print(f"Cooked {len(cooked_first)} files into {cook_out} ({total_cooked/1024:.1f} KB total).")

    # Save portable build manifest (repo-relative paths, no machine-specific temp paths)
    manifest_path = args.manifest.resolve() if args.manifest else (HERE / "manifest.json" if not only else None)
    if manifest_path is not None:
        portable = []
        for r in results:
            entry = {
                "name": r["name"],
                "description": r["description"],
                "seed": r["seed"],
                "highpoly_tris": r["highpoly_tris"],
                "highpoly_verts": r["highpoly_verts"],
                "uv_islands": r["uv_islands"],
                "tris": {str(k): v for k, v in r["tris"].items()},
                "verts": {str(k): v for k, v in r["verts"].items()},
                "min_y_gltf": {str(k): v for k, v in r["min_y_gltf"].items()},
                "dims_m_xyz": r["dims_m_xyz"],
                "hulls": r["hulls"],
                "material": r["material"],
                "cook_mode": r["cook_mode"],
                "scales_m": r["scales_m"],
                "raw_glb_sha256": r["raw_glb_sha256"],
                "normal_map": f"maps/{r['name']}_normal.webp",
                "normal_sha256": r["normal_sha256"],
                "normal_bytes": r["bake"]["normal_bytes"],
                "normal_res": r["bake"]["res"],
                "normal_mean_rgb": r["bake"]["mean_rgb"],
                "normal_std_rgb": r["bake"]["std_rgb"],
                "normal_min_b": r["bake"]["min_b"],
                "normal_webp_rmse_deg": r["bake"]["webp_rmse_deg"],
                "normal_repaired_gutter_texels": r["bake"]["repaired_gutter_texels"],
                "ao_map": f"maps/{r['name']}_ao.webp",
                "ao_sha256": r["ao_sha256"],
                "ao_bytes": r["bake"]["ao_bytes"],
                "ao_mean": r["bake"]["ao_mean"],
                "ao_std": r["bake"]["ao_std"],
            }
            portable.append(entry)
        manifest_path.parent.mkdir(parents=True, exist_ok=True)
        manifest_path.write_text(json.dumps({"rocks": portable}, indent=2) + "\n", encoding="utf-8")

    if args.check_determinism:
        with tempfile.TemporaryDirectory(prefix="rocks-det-") as tmp:
            t = Path(tmp)
            second = build_all(
                raw_dir=t / "raw",
                maps_dir=t / "maps",
                recipes_dir=t / "recipes",
                only=only,
                save_highpoly=False,
                cook_mode=args.cook_mode,
                webp_quality=args.webp_quality,
            )
            mismatches = []
            for a, b in zip(results, second):
                for key in ("raw_glb_sha256", "normal_sha256", "ao_sha256"):
                    if a[key] != b[key]:
                        mismatches.append((a["name"], key, a[key], b[key]))
            if mismatches:
                for name, key, ha, hb in mismatches:
                    print(f"DETERMINISM FAIL ({key}): {name}: {ha} != {hb}", file=sys.stderr)
                return 1
            print(
                f"DETERMINISM PASS (raw + baked maps): all {len(results)} rocks "
                f"(GLBs, 1024x1024 normal maps, AO masks) are 100% byte-identical across runs."
            )

            if args.cook and cooked_first is not None:
                recipe_paths_2 = [t / "recipes" / f"{r['name']}.cook.json" for r in second]
                cooked_second = cook_rocks(
                    recipe_paths_2,
                    t / "cooked",
                    cooker_script=cooker_script,
                    poses=args.poses,
                )
                cmis = []
                for fname, (_, ha) in cooked_first.items():
                    hb = cooked_second.get(fname, (None, None))[1]
                    if ha != hb:
                        cmis.append((fname, ha, hb))
                if cmis:
                    for fname, ha, hb in cmis:
                        print(f"DETERMINISM FAIL (cooked): {fname}: {ha} != {hb}", file=sys.stderr)
                    return 1
                print(
                    f"DETERMINISM PASS (cooked): all {len(cooked_first)} cooked files "
                    f"are 100% byte-identical across runs."
                )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
