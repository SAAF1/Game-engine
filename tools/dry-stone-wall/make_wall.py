#!/usr/bin/env python3
"""Deterministic headless Blender (bpy 5.3.1) generator & Cycles baker for coastal dry-stone walls.

Builds three modular northern coastal dry-stone wall sections:
  1. dry_stone_wall_straight  (~2.50 m battered straight run)
  2. dry_stone_wall_corner    (~1.60 x 1.60 m 90-degree L-corner with interlocking quoins)
  3. dry_stone_wall_end       (~1.60 m weathered cheek-end / gateway pillar & tumbled end)

Usage:
  /home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/make_wall.py --cook --bevy-check
  /home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/make_wall.py --cook --check-determinism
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

from bake_and_export import build_and_export_section, resolve_photo_paths  # noqa: E402
from metrics import verify_no_even_rows, verify_normal_map_image, verify_unique_stones  # noqa: E402
from wall_packer import ALL_SECTION_BUILDERS  # noqa: E402

SECTION_ORDER = [
    "dry_stone_wall_straight",
    "dry_stone_wall_corner",
    "dry_stone_wall_end",
]

SHARED_COOKER_NODE_MODULES = Path("/home/antigravity/SAAF1/worktrees/lane5-props/tools/cooker/node_modules")
DEFAULT_BEVY_CHECK = Path("/tmp/cargo-target-lane5-props/debug/cooker-load-check")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_cooker_path(explicit: Path | None = None) -> Path:
    if explicit is not None:
        return explicit.resolve()
    local = REPO_ROOT / "tools" / "cooker" / "cook.mjs"
    if local.is_file() and (local.parent / "node_modules").is_dir():
        return local
    # Stage current worktree's exact tools/cooker with shared node_modules in /tmp (zero repo edits!)
    if local.is_file() and SHARED_COOKER_NODE_MODULES.is_dir():
        import shutil

        stage = Path(tempfile.gettempdir()) / "dry-stone-wall-cooker-rt"
        if stage.exists():
            # Clean old symlinks if present
            for item in ("cook.mjs", "package.json", "src"):
                p = stage / item
                if p.is_symlink():
                    p.unlink()
        stage.mkdir(parents=True, exist_ok=True)
        shutil.copy2(local.parent / "cook.mjs", stage / "cook.mjs")
        shutil.copy2(local.parent / "package.json", stage / "package.json")
        shutil.copytree(local.parent / "src", stage / "src", dirs_exist_ok=True)
        nm_dst = stage / "node_modules"
        if not (nm_dst.is_symlink() and nm_dst.resolve() == SHARED_COOKER_NODE_MODULES.resolve()):
            if nm_dst.is_symlink() or nm_dst.is_file():
                nm_dst.unlink()
            nm_dst.symlink_to(SHARED_COOKER_NODE_MODULES)
        return stage / "cook.mjs"
    return local


def build_sections(
    raw_out: Path,
    recipes_dir: Path | None,
    maps_dir: Path | None,
    photos: dict[str, Path],
    only: list[str] | None = None,
    normal_size: int = 1024,
    color_size: int = 1024,
    orm_size: int = 512,
    export_hp_glb: bool = False,
) -> list[dict]:
    names = [n for n in SECTION_ORDER if not only or n in only]
    unknown = set(only or []) - set(ALL_SECTION_BUILDERS.keys())
    if unknown:
        raise SystemExit(f"Unknown wall section(s): {sorted(unknown)}")

    results: list[dict] = []
    for name in names:
        t0 = time.perf_counter()
        sec = ALL_SECTION_BUILDERS[name]()
        info = build_and_export_section(
            section=sec,
            photos=photos,
            raw_out_dir=raw_out,
            recipes_dir=recipes_dir,
            maps_dir=maps_dir,
            surfaces_dir=REPO_ROOT / "assets" / "surfaces",
            normal_size=normal_size,
            color_size=color_size,
            orm_size=orm_size,
            export_hp_glb=export_hp_glb,
        )
        # Immediate mathematical verification of every gate
        uniq = verify_unique_stones(info["stone_descriptors"])
        irreg = verify_no_even_rows(info["face_records"])
        norm_check = verify_normal_map_image(
            Path(info["bake"]["normal_path"]), expected_size=(normal_size, normal_size)
        )
        if maps_dir is not None and "normal_webp" in info["bake"]:
            verify_normal_map_image(
                Path(info["bake"]["normal_webp"]), expected_size=(normal_size, normal_size)
            )
        info["unique_check"] = uniq
        info["irregularity"] = irreg
        info["normal_check"] = norm_check
        info["raw_sha256"] = sha256_file(Path(info["raw_glb"]))
        info["normal_sha256"] = sha256_file(Path(info["bake"]["normal_path"]))
        info["color_sha256"] = sha256_file(Path(info["bake"]["color_path"]))
        info["orm_sha256"] = sha256_file(Path(info["bake"]["orm_path"]))
        if maps_dir is not None and "normal_webp" in info["bake"]:
            info["normal_webp_sha256"] = sha256_file(Path(info["bake"]["normal_webp"]))
            info["ao_webp_sha256"] = sha256_file(Path(info["bake"]["ao_webp"]))
            info["color_webp_sha256"] = sha256_file(Path(info["bake"]["color_webp"]))
            info["orm_webp_sha256"] = sha256_file(Path(info["bake"]["orm_webp"]))
        info["seconds"] = round(time.perf_counter() - t0, 2)
        results.append(info)
        print(
            f"[OK] {name:<24} stones={info['stone_count']:>3d} hp={info['high_poly_tris']:>7d} "
            f"LOD={info['tris'][0]}/{info['tris'][1]}/{info['tris'][2]} "
            f"hCV={irreg['height_cv']:.3f} rowRes={irreg['row_residual_ratio']:.3f} "
            f"align={irreg['horiz_seam_align_frac']:.3f} ({info['seconds']:.1f}s)"
        )
    return results


def cook_sections(
    recipe_paths: list[Path],
    cook_out: Path,
    cooker_path: Path,
    poses: bool = True,
) -> dict[str, tuple[int, str]]:
    cook_out.mkdir(parents=True, exist_ok=True)
    cmd = ["node", str(cooker_path), *[str(p) for p in recipe_paths], "--out", str(cook_out)]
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


def run_bevy_pose_checks(
    names: list[str],
    cook_out: Path,
    bevy_bin: Path,
) -> None:
    if not bevy_bin.is_file():
        raise FileNotFoundError(f"Bevy cooker-load-check binary not found at {bevy_bin}")
    for name in names:
        ron = cook_out / f"{name}.model.ron"
        poses = cook_out / f"{name}.poses.json"
        if not ron.is_file() or not poses.is_file():
            raise FileNotFoundError(f"Missing cooked manifest/poses for {name}: {ron}, {poses}")
        proc = subprocess.run(
            [str(bevy_bin), "poses", str(ron), str(poses)],
            cwd=str(REPO_ROOT),
            check=True,
            capture_output=True,
            text=True,
        )
        print(f"[BEVY OK] {name}: {proc.stdout.strip()}")


def write_summary_manifest(results: list[dict], out_path: Path) -> None:
    """Write compact build summary (metrics + hashes, no huge raw paths)."""
    compact = []
    for r in results:
        compact.append(
            {
                "name": r["name"],
                "stone_count": r["stone_count"],
                "unique_stone_hashes": r["unique_stone_hashes"],
                "high_poly_tris": r["high_poly_tris"],
                "tris": r["tris"],
                "hulls": r["hulls"],
                "dims_m_xyz": r["dims_m_xyz"],
                "y_range_m": r["y_range_m"],
                "unique_check": r["unique_check"],
                "irregularity": r["irregularity"],
                "normal_check": r["normal_check"],
                "ao_stats": r["bake"]["ao_stats"],
                "raw_sha256": r["raw_sha256"],
                "normal_sha256": r["normal_sha256"],
                "color_sha256": r["color_sha256"],
                "orm_sha256": r["orm_sha256"],
                "normal_webp_sha256": r.get("normal_webp_sha256"),
                "ao_webp_sha256": r.get("ao_webp_sha256"),
                "color_webp_sha256": r.get("color_webp_sha256"),
                "orm_webp_sha256": r.get("orm_webp_sha256"),
            }
        )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(compact, indent=2) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-out", type=Path, default=REPO_ROOT / "out" / "dry-stone-wall")
    parser.add_argument("--recipes-dir", type=Path, default=HERE / "recipes")
    parser.add_argument("--maps-dir", type=Path, default=HERE / "maps")
    parser.add_argument("--cook-out", type=Path, default=HERE / "out")
    parser.add_argument("--photos-root", type=Path, default=None)
    parser.add_argument("--cooker", type=Path, default=None)
    parser.add_argument("--bevy-bin", type=Path, default=DEFAULT_BEVY_CHECK)
    parser.add_argument("--only", type=str, default="")
    parser.add_argument("--normal-size", type=int, default=1024)
    parser.add_argument("--color-size", type=int, default=1024)
    parser.add_argument("--orm-size", type=int, default=512)
    parser.add_argument("--export-hp", action="store_true", help="Also export high-poly GLBs to raw-out.")
    parser.add_argument("--cook", action="store_true", help="Cook GLBs with tools/cooker/cook.mjs.")
    parser.add_argument("--poses", action="store_true", help="Write .poses.json during cooking.")
    parser.add_argument("--bevy-check", action="store_true", help="Run Bevy cooker-load-check poses.")
    parser.add_argument("--check-determinism", action="store_true", help="Verify 2-run byte-exact determinism.")
    parser.add_argument("--keep-poses", action="store_true", help="Keep .poses.json in cook-out after Bevy check.")
    args = parser.parse_args()

    photos = resolve_photo_paths(args.photos_root)
    only = [s.strip() for s in args.only.split(",") if s.strip()] if args.only else None

    results = build_sections(
        raw_out=args.raw_out.resolve(),
        recipes_dir=args.recipes_dir.resolve(),
        maps_dir=args.maps_dir.resolve(),
        photos=photos,
        only=only,
        normal_size=args.normal_size,
        color_size=args.color_size,
        orm_size=args.orm_size,
        export_hp_glb=args.export_hp,
    )
    write_summary_manifest(results, args.recipes_dir.resolve() / "wall_manifest.json")

    cooked_first = None
    cooker_path = resolve_cooker_path(args.cooker)
    if args.cook or args.bevy_check:
        need_poses = args.poses or args.bevy_check
        recipe_paths = [args.recipes_dir.resolve() / f"{r['name']}.cook.json" for r in results]
        cooked_first = cook_sections(recipe_paths, args.cook_out.resolve(), cooker_path, poses=need_poses)
        total_cooked = sum(sz for fn, (sz, _) in cooked_first.items() if not fn.endswith(".poses.json"))
        print(f"Cooked {len(cooked_first)} files into {args.cook_out} ({total_cooked/1e6:.2f} MB excluding poses).")

        if args.bevy_check:
            run_bevy_pose_checks([r["name"] for r in results], args.cook_out.resolve(), args.bevy_bin)
            if not args.keep_poses:
                for r in results:
                    pf = args.cook_out.resolve() / f"{r['name']}.poses.json"
                    if pf.is_file():
                        pf.unlink()

    if args.check_determinism:
        with tempfile.TemporaryDirectory(prefix="wall-det-") as tmp:
            tmp_raw = Path(tmp) / "raw"
            tmp_rec = Path(tmp) / "recipes"
            tmp_maps = Path(tmp) / "maps"
            second = build_sections(
                raw_out=tmp_raw,
                recipes_dir=tmp_rec,
                maps_dir=tmp_maps,
                photos=photos,
                only=only,
                normal_size=args.normal_size,
                color_size=args.color_size,
                orm_size=args.orm_size,
                export_hp_glb=False,
            )
            for a, b in zip(results, second):
                for key in (
                    "raw_sha256",
                    "normal_sha256",
                    "color_sha256",
                    "orm_sha256",
                    "normal_webp_sha256",
                    "ao_webp_sha256",
                    "color_webp_sha256",
                    "orm_webp_sha256",
                ):
                    if a[key] != b[key]:
                        print(f"DETERMINISM FAIL ({key}) on {a['name']}: {a[key]} != {b[key]}", file=sys.stderr)
                        return 1
            print(f"DETERMINISM PASS (raw + baked maps): all {len(results)} sections 100% byte-identical.")

            if cooked_first is not None:
                tmp_cook = Path(tmp) / "cooked"
                rec_2 = [tmp_rec / f"{r['name']}.cook.json" for r in second]
                cooked_second = cook_sections(rec_2, tmp_cook, cooker_path, poses=False)
                for fn, (_, ha) in cooked_first.items():
                    if fn.endswith(".poses.json"):
                        continue
                    hb = cooked_second.get(fn, (None, None))[1]
                    if ha != hb:
                        print(f"DETERMINISM FAIL (cooked) on {fn}: {ha} != {hb}", file=sys.stderr)
                        return 1
                print("DETERMINISM PASS (cooked GLBs/manifests/reports): 100% byte-identical.")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
