#!/usr/bin/env python3
"""Comprehensive verification suite & paired positive/negative tests for Dry-Stone Wall (`tools/dry-stone-wall/`).

Gates verified:
  1. Unique-stone test (positive + negative: identical clone & scaled clone MUST fail).
  2. Anti-even-row test (positive + negative: even-row brick wall MUST fail).
  3. High-poly >= 60,000 tris gate (positive + negative: 42k tri count MUST fail).
  4. Non-flat 1024x1024 OpenGL +Y normal map check (positive + negative: flat (128,128,255) & 512x512 MUST fail).
  5. Cooked GLB inspection: LOD budgets (<=6000 / <=1500 / <=300), colliders (<=8, min_y=0),
     watertight closed 2-manifold & outward winding (positive + negative: LOD overflow & punched hole MUST fail).
  6. Cooker + Bevy `cooker-load-check poses` on all 3 cooked sections (BC7 + ASTC).
  7. Byte-exact determinism check (packer + sculptor across 2 independent runs, plus optional full Blender/cooker check).
  8. Committed size budget <= 6,000,000 bytes (6.0 MB) and all 3 proof renders present.

Usage:
  /home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/test_wall.py
  /home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/test_wall.py --full-determinism
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from make_wall import (  # noqa: E402
    DEFAULT_BEVY_CHECK,
    SECTION_ORDER,
    cook_sections,
    resolve_cooker_path,
    run_bevy_pose_checks,
)
from metrics import (  # noqa: E402
    verify_no_even_rows,
    verify_normal_map_image,
    verify_unique_stones,
)
from rock_sculpt import compute_shape_signature  # noqa: E402
from wall_packer import ALL_SECTION_BUILDERS  # noqa: E402

LOD_LIMITS = {0: 6000, 1: 1500, 2: 300}
MIN_HP_TRIS = 60_000
MAX_HULLS = 8
MAX_COMMITTED_BYTES = 6_000_000


# ---------------------------------------------------------------------------
# Pure-Python GLB binary reader & watertight/winding checker
# ---------------------------------------------------------------------------

def parse_glb(path: Path) -> tuple[dict, bytes]:
    data = path.read_bytes()
    if len(data) < 28:
        raise AssertionError(f"{path.name}: truncated GLB ({len(data)} bytes)")
    magic, version, total_len = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67 and version == 2, f"{path.name}: invalid GLB header"
    assert total_len == len(data), f"{path.name}: GLB length mismatch"
    json_len, json_type = struct.unpack_from("<II", data, 12)
    assert json_type == 0x4E4F534A, f"{path.name}: missing JSON chunk"
    j = json.loads(data[20 : 20 + json_len].decode("utf-8"))
    bin_off = 20 + json_len
    bin_len, bin_type = struct.unpack_from("<II", data, bin_off)
    assert bin_type == 0x004E4942, f"{path.name}: missing BIN chunk"
    return j, data[bin_off + 8 : bin_off + 8 + bin_len]


def read_accessor(j: dict, buf: bytes, acc_idx: int) -> np.ndarray:
    acc = j["accessors"][acc_idx]
    bv = j["bufferViews"][acc["bufferView"]]
    dtype_map = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
    ncomp_map = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    dt = dtype_map[acc["componentType"]]
    ncomp = ncomp_map[acc["type"]]
    elem_bytes = np.dtype(dt).itemsize * ncomp
    stride = bv.get("byteStride", elem_bytes)
    base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    count = acc["count"]
    if stride == elem_bytes:
        arr = np.frombuffer(buf, dtype=dt, count=count * ncomp, offset=base)
        return arr.reshape((count, ncomp)) if ncomp > 1 else arr
    out = np.empty((count, ncomp), dtype=dt)
    for i in range(count):
        out[i] = np.frombuffer(buf, dtype=dt, count=ncomp, offset=base + i * stride)
    return out if ncomp > 1 else out[:, 0]


def verify_mesh_watertight(positions: np.ndarray, indices: np.ndarray, label: str) -> dict:
    """Verify welded vertex positions + triangle indices form a closed outward 2-manifold."""
    if not np.all(np.isfinite(positions)):
        raise AssertionError(f"{label}: non-finite vertex positions")
    tris = indices.reshape((-1, 3))
    # Weld vertices across UV seam splits by quantized spatial coordinate (0.1 mm tolerance)
    quant = np.round(positions * 10000.0).astype(np.int64)
    _, inv = np.unique(quant, axis=0, return_inverse=True)
    wt = inv[tris]

    edge_counts: dict[tuple[int, int], int] = defaultdict(int)
    for a, b, c in wt:
        a, b, c = int(a), int(b), int(c)
        if a == b or b == c or c == a:
            continue
        for u, v in ((a, b), (b, c), (c, a)):
            key = (u, v) if u < v else (v, u)
            edge_counts[key] += 1

    boundary = sum(1 for cnt in edge_counts.values() if cnt == 1)
    non_manifold = sum(1 for cnt in edge_counts.values() if cnt > 2)
    if boundary > 0 or non_manifold > 0:
        raise AssertionError(
            f"{label}: non-watertight mesh (boundary_edges={boundary}, non_manifold_edges={non_manifold})"
        )

    # Signed volume: sum(v0 . (v1 x v2)) / 6 > 0 proves outward CCW winding
    v0 = positions[tris[:, 0]].astype(np.float64)
    v1 = positions[tris[:, 1]].astype(np.float64)
    v2 = positions[tris[:, 2]].astype(np.float64)
    vol = float(np.sum(np.einsum("ij,ij->i", v0, np.cross(v1, v2))) / 6.0)
    if vol <= 0.0:
        raise AssertionError(f"{label}: signed volume <= 0 ({vol:.6f}) -> inverted winding")

    return {"tris": len(tris), "volume_m3": round(vol, 5)}


# ---------------------------------------------------------------------------
# Gate helpers (used for both positive checks and explicit damaged negatives)
# ---------------------------------------------------------------------------

def verify_high_poly_gate(hp_tris: int, label: str) -> None:
    if hp_tris < MIN_HP_TRIS:
        raise AssertionError(f"{label}: high-poly tri count {hp_tris} < required {MIN_HP_TRIS}")


def verify_lod_and_collider_budgets(
    lod_tris: dict[int, int],
    hulls: list[dict],
    min_y: float,
    label: str,
) -> None:
    for lvl, lim in LOD_LIMITS.items():
        if lvl not in lod_tris:
            raise AssertionError(f"{label}: missing LOD{lvl}")
        if lod_tris[lvl] <= 0 or lod_tris[lvl] > lim:
            raise AssertionError(f"{label}: LOD{lvl} tris {lod_tris[lvl]} outside (0, {lim}]")
    if not (1 <= len(hulls) <= MAX_HULLS):
        raise AssertionError(f"{label}: collider hull count {len(hulls)} outside [1, {MAX_HULLS}]")
    for hi, h in enumerate(hulls):
        pts = np.asarray(h["hull"], dtype=np.float64)
        if pts.ndim != 2 or pts.shape[1] != 3 or len(pts) < 4:
            raise AssertionError(f"{label}: hull[{hi}] invalid vertex list")
        ext = pts.max(axis=0) - pts.min(axis=0)
        if np.any(ext < 0.004):
            raise AssertionError(f"{label}: hull[{hi}] flat/degenerate extents {ext}")
        if pts[:, 1].min() < -0.005:
            raise AssertionError(f"{label}: hull[{hi}] min_y={pts[:, 1].min():.4f} < 0")
    if abs(min_y) > 0.005:
        raise AssertionError(f"{label}: mesh min_y={min_y:.5f} != 0.0")


def verify_committed_size_budget(total_bytes: int, limit_bytes: int = MAX_COMMITTED_BYTES) -> None:
    if total_bytes > limit_bytes:
        raise AssertionError(f"Committed size {total_bytes:,} bytes exceeds budget {limit_bytes:,} bytes")


def assert_raises(fn, expected_substr: str, test_name: str) -> None:
    try:
        fn()
    except AssertionError as exc:
        msg = str(exc)
        if expected_substr.lower() not in msg.lower():
            raise AssertionError(
                f"Negative test '{test_name}' failed with unexpected message: '{msg}' (expected '{expected_substr}')"
            ) from exc
        print(f"  [NEG PASS] {test_name}: properly rejected -> {msg}")
        return
    raise AssertionError(f"Negative test '{test_name}' FAILED TO REJECT damaged input!")


# ---------------------------------------------------------------------------
# Individual test suites
# ---------------------------------------------------------------------------

def test_unique_stones_positive_and_negative() -> None:
    print("1. Testing unique-stone gate (positive + negative clones)...")
    for name in SECTION_ORDER:
        sec = ALL_SECTION_BUILDERS[name]()
        descs = [
            {"stone_id": s.stone_id, "role": s.role, "hash": s.shape_hash, "desc": s.shape_descriptor}
            for s in sec.stones
        ]
        res = verify_unique_stones(descs)
        print(
            f"  [POS PASS] {name}: {res['stone_count']} stones, all {res['unique_hashes']} unique "
            f"(min L2={res['min_pairwise_shape_l2']:.4f})"
        )

        # Negative 1A: Inject an identical cloned stone -> MUST FAIL
        cloned = list(descs)
        cloned[5] = dict(descs[0], stone_id="CLONED_STONE")
        assert_raises(
            lambda: verify_unique_stones(cloned),
            "duplicate",
            f"{name} exact stone clone",
        )

        # Negative 1B: Inject a 1.45x uniformly scaled copy of stone 0 (different ID, scaled geometry!) -> MUST FAIL
        scaled_verts = sec.stones[0].verts_world * 1.45 + np.array([1.2, -0.4, 0.3])
        s_desc, s_hash = compute_shape_signature(scaled_verts)
        scaled_list = list(descs)
        scaled_list[7] = {"stone_id": "SCALED_CLONE", "role": "body", "hash": s_hash, "desc": s_desc}
        assert_raises(
            lambda: verify_unique_stones(scaled_list),
            "duplicate",
            f"{name} 1.45x scaled stone clone",
        )


def test_anti_even_row_positive_and_negative() -> None:
    print("2. Testing anti-even-row gate (positive + negative toy-brick wall)...")
    for name in SECTION_ORDER:
        sec = ALL_SECTION_BUILDERS[name]()
        res = verify_no_even_rows(sec.face_records)
        print(
            f"  [POS PASS] {name}: hCV={res['height_cv']:.3f}, hRatio={res['height_ratio']:.2f}x, "
            f"rowRes={res['row_residual_ratio']:.3f}, horizAlign={res['horiz_seam_align_frac']:.3f}"
        )

    # Negative 2: Synthetic even-row toy-brick wall (7 courses, uniform height +/- 2% jitter) -> MUST FAIL!
    rng = np.random.default_rng(1234)
    brick_records = []
    row_h = 0.135
    for row in range(7):
        z0 = row * row_h
        s = -1.25 + (0.12 if row % 2 else 0.0)
        idx = 0
        while s < 1.20:
            w = float(rng.uniform(0.22, 0.30))
            h = row_h * float(rng.uniform(0.98, 1.02))
            brick_records.append(
                {
                    "face": "toy_brick:front",
                    "stone_id": f"brick_{row}_{idx}",
                    "role": "brick",
                    "s0": s,
                    "s1": s + w,
                    "s_mid": s + 0.5 * w,
                    "z0": z0,
                    "z1": z0 + h,
                    "z_mid": z0 + 0.5 * h,
                    "width": w,
                    "height": h,
                }
            )
            s += w + 0.008
            idx += 1

    assert_raises(
        lambda: verify_no_even_rows(brick_records),
        "even-row",
        "even-row toy-brick wall",
    )


def test_high_poly_and_normal_maps_positive_and_negative() -> None:
    print("3. Testing high-poly >= 60k gate & 1024x1024 normal map checks (positive + negative)...")
    manifest_path = HERE / "recipes" / "wall_manifest.json"
    assert manifest_path.is_file(), f"Missing {manifest_path}"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    assert len(manifest) == 3, f"Expected 3 sections in manifest, got {len(manifest)}"

    for entry in manifest:
        name = entry["name"]
        verify_high_poly_gate(entry["high_poly_tris"], name)
        norm_path = HERE / "maps" / f"{name}_normal.webp"
        assert norm_path.is_file(), f"Missing baked normal map {norm_path}"
        nres = verify_normal_map_image(norm_path, expected_size=(1024, 1024))
        ao_path = HERE / "maps" / f"{name}_ao.webp"
        assert ao_path.is_file(), f"Missing baked AO map {ao_path}"
        assert Image.open(ao_path).size == (1024, 1024), f"{ao_path.name} must be 1024x1024"
        print(
            f"  [POS PASS] {name}: hp_tris={entry['high_poly_tris']:,}, normal={nres['size']} "
            f"stdRG=({nres['std_r']:.1f},{nres['std_g']:.1f}) meanB={nres['mean_b']:.1f}"
        )

    # Negative 3A: High-poly under 60,000 tris -> MUST FAIL
    assert_raises(
        lambda: verify_high_poly_gate(42_000, "damaged_low_sculpt"),
        "60000",
        "high-poly tri count < 60,000",
    )

    with tempfile.TemporaryDirectory(prefix="wall-neg-norm-") as tmp:
        # Negative 3B: Flat (128, 128, 255) 1024x1024 normal map -> MUST FAIL
        flat_path = Path(tmp) / "flat_normal.png"
        flat_arr = np.zeros((1024, 1024, 3), dtype=np.uint8)
        flat_arr[:, :, 0] = 128
        flat_arr[:, :, 1] = 128
        flat_arr[:, :, 2] = 255
        Image.fromarray(flat_arr, mode="RGB").save(flat_path)
        assert_raises(
            lambda: verify_normal_map_image(flat_path, expected_size=(1024, 1024)),
            "flat",
            "flat (128,128,255) normal map",
        )

        # Negative 3C: Wrong resolution (512x512) normal map -> MUST FAIL
        small_path = Path(tmp) / "small_normal.png"
        Image.open(HERE / "maps" / "dry_stone_wall_straight_normal.webp").resize((512, 512)).save(small_path)
        assert_raises(
            lambda: verify_normal_map_image(small_path, expected_size=(1024, 1024)),
            "size",
            "512x512 under-res normal map",
        )


def test_cooked_glbs_lods_watertight_and_negatives() -> None:
    print("4. Testing cooked GLBs, LOD budgets, colliders, min_y=0, watertightness (positive + negative)...")
    sample_pos_for_hole = None
    sample_idx_for_hole = None

    for name in SECTION_ORDER:
        solids = json.loads((HERE / "recipes" / f"{name}.solids.json").read_text(encoding="utf-8"))
        for ext, fmt in ((".glb", "bc7"), (".astc.glb", "astc")):
            glb_path = HERE / "out" / f"{name}{ext}"
            assert glb_path.is_file(), f"Missing cooked GLB {glb_path}"
            j, buf = parse_glb(glb_path)
            assert j.get("asset", {}).get("generator") == "Game-engine tools/cooker"

            # Verify public flag on all root nodes
            for ridx in j["scenes"][0]["nodes"]:
                assert j["nodes"][ridx].get("extras", {}).get("private") is False

            # Verify linked surface:rock images (zero embedded textures)
            imgs = j.get("images", [])
            assert len(imgs) == 3, f"{glb_path.name}: expected 3 linked surface:rock images, got {len(imgs)}"
            for im in imgs:
                assert "bufferView" not in im
                assert im["uri"].startswith("../surfaces/rock_") and im["uri"].endswith(f".{fmt}.ktx2")

            lod_tris: dict[int, int] = {}
            min_y = 1e9
            for node in j["nodes"]:
                if "mesh" not in node:
                    continue
                nname = node["name"]
                lvl = int(nname.split("_LOD")[-1])
                prim = j["meshes"][node["mesh"]]["primitives"][0]
                attrs = prim["attributes"]
                for req in ("POSITION", "NORMAL", "TEXCOORD_0", "TEXCOORD_1", "TANGENT"):
                    assert req in attrs, f"{glb_path.name}:{nname} missing attribute {req}"
                pos = read_accessor(j, buf, attrs["POSITION"])
                idx = read_accessor(j, buf, prim["indices"])
                wt_info = verify_mesh_watertight(pos, idx, f"{glb_path.name}:{nname}")
                lod_tris[lvl] = wt_info["tris"]
                if lvl == 0:
                    min_y = float(pos[:, 1].min())
                    if sample_pos_for_hole is None:
                        sample_pos_for_hole = pos.copy()
                        sample_idx_for_hole = idx.copy()

            verify_lod_and_collider_budgets(lod_tris, solids, min_y, glb_path.name)

        print(
            f"  [POS PASS] {name}: BC7+ASTC cooked GLBs valid, watertight, min_y={min_y:.4f}, "
            f"LOD={lod_tris[0]}/{lod_tris[1]}/{lod_tris[2]}, hulls={len(solids)}"
        )

    # Negative 4A: LOD0 triangle overflow (> 6000) -> MUST FAIL
    assert_raises(
        lambda: verify_lod_and_collider_budgets({0: 6450, 1: 1200, 2: 260}, [{"hull": [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]]}], 0.0, "overflow_lod0"),
        "LOD0",
        "LOD0 triangle overflow (6450 > 6000)",
    )

    # Negative 4B: LOD2 triangle overflow (> 300) -> MUST FAIL
    assert_raises(
        lambda: verify_lod_and_collider_budgets({0: 5400, 1: 1300, 2: 345}, [{"hull": [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]]}], 0.0, "overflow_lod2"),
        "LOD2",
        "LOD2 triangle overflow (345 > 300)",
    )

    # Negative 4C: Too many collider hulls (> 8) -> MUST FAIL
    box_h = {"hull": [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]]}
    assert_raises(
        lambda: verify_lod_and_collider_budgets({0: 5400, 1: 1300, 2: 260}, [box_h] * 10, 0.0, "too_many_hulls"),
        "collider hull count",
        "collider hull overflow (10 > 8)",
    )

    # Negative 4D: Punch a 1-triangle hole in a real LOD0 mesh -> MUST FAIL watertight check!
    assert sample_pos_for_hole is not None and sample_idx_for_hole is not None
    holed_indices = sample_idx_for_hole[3:]  # delete triangle 0 -> creates 3 boundary edges!
    assert_raises(
        lambda: verify_mesh_watertight(sample_pos_for_hole, holed_indices, "punched_hole_lod0"),
        "non-watertight",
        "non-watertight 1-triangle hole in LOD0",
    )


def test_cooker_and_bevy_load_check() -> None:
    print("5. Testing cooker + Bevy cooker-load-check poses on all 3 sections...")
    cooker = resolve_cooker_path()
    bevy_bin = DEFAULT_BEVY_CHECK
    assert bevy_bin.is_file(), f"Missing Bevy binary at {bevy_bin}"

    with tempfile.TemporaryDirectory(prefix="wall-bevy-test-") as tmp:
        tmp_cook = Path(tmp) / "cooked"
        recipes = [HERE / "recipes" / f"{name}.cook.json" for name in SECTION_ORDER]
        cooked = cook_sections(recipes, tmp_cook, cooker, poses=True)
        run_bevy_pose_checks(SECTION_ORDER, tmp_cook, bevy_bin)

        # Verify byte-exact match against committed tools/dry-stone-wall/out/
        for name in SECTION_ORDER:
            for suffix in (".glb", ".astc.glb", ".model.ron", ".report.json"):
                fname = f"{name}{suffix}"
                committed = HERE / "out" / fname
                assert committed.is_file(), f"Missing committed {committed}"
                fresh = tmp_cook / fname
                assert committed.read_bytes() == fresh.read_bytes(), (
                    f"Committed {fname} differs from fresh cooker output!"
                )
        print("  [POS PASS] All 3 sections match committed cooked outputs byte-for-byte & pass Bevy poses check.")


def test_determinism_fast() -> None:
    print("6. Testing byte-exact determinism of rock sculpting & wall packing across 2 runs...")
    for name in SECTION_ORDER:
        s1 = ALL_SECTION_BUILDERS[name]()
        s2 = ALL_SECTION_BUILDERS[name]()
        assert len(s1.stones) == len(s2.stones)
        for a, b in zip(s1.stones, s2.stones):
            assert a.stone_id == b.stone_id and a.shape_hash == b.shape_hash
            assert np.array_equal(a.verts_world, b.verts_world), f"Vertex drift on {a.stone_id}"
            assert np.array_equal(a.faces, b.faces)
            assert np.array_equal(a.colors_rgba, b.colors_rgba)
        assert np.array_equal(s1.hearting_verts, s2.hearting_verts)
        print(f"  [POS PASS] {name}: 100% bit-exact stone & hearting determinism across 2 runs.")


def test_renders_and_size_budget() -> None:
    print("7. Testing proof renders & committed size <= 6 MB budget...")
    for rname in ("wall_vs_photo.jpg", "wall_bake_proof.jpg", "wall_lineup.jpg"):
        rpath = HERE / "renders" / rname
        assert rpath.is_file() and rpath.stat().st_size > 20_000, f"Missing or tiny render {rpath}"
        im = Image.open(rpath)
        assert im.size[0] >= 1200 and im.size[1] >= 500, f"Render {rname} too small: {im.size}"
        print(f"  [POS PASS] renders/{rname}: {im.size[0]}x{im.size[1]}, {rpath.stat().st_size/1024:.1f} KB")

    total_bytes = 0
    for p in HERE.rglob("*"):
        if p.is_file() and "__pycache__" not in p.parts:
            total_bytes += p.stat().st_size
    verify_committed_size_budget(total_bytes)
    print(f"  [POS PASS] Total committed size under tools/dry-stone-wall/: {total_bytes:,} bytes ({total_bytes/1e6:.2f} MB <= 6.00 MB)")

    # Negative 7: Exceeding 6 MB budget -> MUST FAIL
    assert_raises(
        lambda: verify_committed_size_budget(6_500_000),
        "exceeds budget",
        "committed size > 6 MB",
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--full-determinism", action="store_true", help="Also run full 2-pass Blender+Cycles+Cooker determinism check.")
    args = parser.parse_args()

    test_unique_stones_positive_and_negative()
    test_anti_even_row_positive_and_negative()
    test_high_poly_and_normal_maps_positive_and_negative()
    test_cooked_glbs_lods_watertight_and_negatives()
    test_cooker_and_bevy_load_check()
    test_determinism_fast()
    test_renders_and_size_budget()

    if args.full_determinism:
        print("8. Running full 2-pass end-to-end Blender/Cycles/Cooker byte-exact determinism check...")
        proc = subprocess.run(
            [sys.executable, str(HERE / "make_wall.py"), "--only", "dry_stone_wall_end", "--cook", "--check-determinism"],
            cwd=str(REPO_ROOT),
            check=True,
        )
        assert proc.returncode == 0

    print("\nALL DRY-STONE WALL POSITIVE & NEGATIVE GATES PASSED!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
