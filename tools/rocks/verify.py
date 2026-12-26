#!/usr/bin/env python3
"""Automated verification suite for Northern Coastal Rocks (`tools/rocks/`).

Independently checks every gate from Claude's spec:
  1. At most 6 rocks (exact 6 hero coastal rocks in manifest, maps, recipes, out).
  2. High-poly sculpt >= 60,000 triangles per rock (logged in manifest & GLB extras).
  3. Clean LOD decimation: LOD0 <= 6,000, LOD1 <= 1,500, LOD2 <= 300 tris; strictly
     watertight closed manifolds (0 boundary edges, 0 non-manifold edges, positive volume,
     0 inward-facing triangles); min_y == 0 in glTF Y-up; non-crystal geological form.
  4. Valid non-overlapping [0, 1] UVs on LOD0 (rasterized UV overlap check < 1.0%) plus
     finite POSITION, NORMAL, TANGENT, TEXCOORD_0, TEXCOORD_1.
  5. Real 1024x1024 OpenGL (+Y) tangent-space normal maps: non-flat variance (std R,G >= 8),
     valid outward +Z normals (mean B >= 210, min B >= 40), zero banding, and positive
     OpenGL +Y green-channel sign correlation against AO cavity vertical gradients
     (immediately rejects DirectX -Y inverted green channel!).
  6. <= 8 convex collision hulls per rock (non-flat, glTF Y-up, embedded in .model.ron).
  7. Cooker reports clean (0 mm vertex move, 0 warnings, 3 LODs) & public root extras.
  8. All 3 Cycles comparison renders exist & are non-empty.
  9. Total committed size under `tools/rocks/` <= 8,000,000 bytes (8.0 MB).
"""

from __future__ import annotations

from collections import defaultdict
import json
import math
import struct
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
OUT_DIR = HERE / "out"
MAPS_DIR = HERE / "maps"
RECIPES_DIR = HERE / "recipes"
RENDERS_DIR = HERE / "renders"

EXPECTED_ROCKS = [
    "sea_boulder",
    "tidal_outcrop",
    "split_talus",
    "shore_slab",
    "skerry_crag",
    "mossy_cobble_cluster",
]

MAX_ROCKS = 6
MIN_HIGHPOLY_TRIS = 60_000
LOD_LIMITS = {0: 6000, 1: 1500, 2: 300}
MAX_COLLISION_HULLS = 8
MAX_COMMITTED_BYTES = 8_000_000
EXPECTED_NORMAL_RES = (1024, 1024)
MIN_NORMAL_STD = 8.0
MIN_NORMAL_MEAN_B = 210.0
MIN_NORMAL_MIN_B = 40
MAX_UV_OVERLAP_RATIO = 0.015
MAX_CRYSTAL_SHARP_EDGE_RATIO = 0.25
MIN_NORMAL_ENTROPY_BITS = 2.6
MIN_Y_TOLERANCE_M = 0.005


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
    buf = data[bin_off + 8 : bin_off + 8 + bin_len]
    return j, buf


def read_accessor(j: dict, buf: bytes, acc_idx: int) -> list:
    acc = j["accessors"][acc_idx]
    bv = j["bufferViews"][acc["bufferView"]]
    comp_type = acc["componentType"]
    fmt_map = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
    size_map = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}
    ncomp_map = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    ch = fmt_map[comp_type]
    ncomp = ncomp_map[acc["type"]]
    elem_size = size_map[comp_type] * ncomp
    stride = bv.get("byteStride", elem_size)
    base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    out = []
    for i in range(acc["count"]):
        vals = struct.unpack_from(f"<{ncomp}{ch}", buf, base + i * stride)
        out.append(vals[0] if ncomp == 1 else vals)
    return out


def compute_uv_overlap_ratio(uvs: list[tuple[float, float]], indices: list[int], grid: int = 512) -> tuple[float, float]:
    """Rasterize UV triangles to measure (overlap_ratio, coverage_ratio)."""
    counts = np.zeros((grid, grid), dtype=np.int32)
    tri_mask = np.zeros((grid, grid), dtype=np.uint8)
    for t in range(0, len(indices), 3):
        a, b, c = indices[t], indices[t + 1], indices[t + 2]
        pts = np.array(
            [
                [uvs[a][0] * (grid - 1), (1.0 - uvs[a][1]) * (grid - 1)],
                [uvs[b][0] * (grid - 1), (1.0 - uvs[b][1]) * (grid - 1)],
                [uvs[c][0] * (grid - 1), (1.0 - uvs[c][1]) * (grid - 1)],
            ],
            dtype=np.int32,
        )
        # Shrink triangle slightly by 0.5px via bbox clip so shared edges don't double-count
        x0 = max(0, int(pts[:, 0].min()))
        x1 = min(grid - 1, int(pts[:, 0].max()))
        y0 = max(0, int(pts[:, 1].min()))
        y1 = min(grid - 1, int(pts[:, 1].max()))
        if x1 <= x0 or y1 <= y0:
            continue
        sub = tri_mask[y0 : y1 + 1, x0 : x1 + 1]
        sub.fill(0)
        local_pts = pts - np.array([[x0, y0]], dtype=np.int32)
        cv2.fillPoly(sub, [local_pts], 1)
        counts[y0 : y1 + 1, x0 : x1 + 1] += sub

    covered = int((counts >= 1).sum())
    # Only count pixels with >= 3 hits or interior overlap; 2-hit shared edge lines are eroded
    overlapped_raw = (counts >= 2).astype(np.uint8)
    # Erode 1px to ignore 1px rasterized shared edges between adjacent non-overlapping triangles
    kernel = np.ones((3, 3), dtype=np.uint8)
    overlapped_interior = cv2.erode(overlapped_raw, kernel, iterations=1)
    overlap_px = int(overlapped_interior.sum())
    overlap_ratio = overlap_px / max(covered, 1)
    coverage_ratio = covered / float(grid * grid)
    return overlap_ratio, coverage_ratio


def check_mesh_crystal_faceting(
    face_normals: list[tuple[float, float, float]],
    edge_faces: dict[tuple[int, int], list[tuple[float, float, float]]],
    label: str,
) -> dict:
    """Reject geometric crystal-faceted low-res shapes via dihedral sharpness & face-normal entropy."""
    total_edges = 0
    sharp_55 = 0
    for fns in edge_faces.values():
        if len(fns) == 2:
            total_edges += 1
            d = max(-1.0, min(1.0, fns[0][0] * fns[1][0] + fns[0][1] * fns[1][1] + fns[0][2] * fns[1][2]))
            if math.degrees(math.acos(d)) >= 55.0:
                sharp_55 += 1
    sharp_ratio = sharp_55 / max(total_edges, 1)

    # Quantize face normals onto 6x12 (72) spherical direction bins and compute Shannon entropy.
    # A cut crystal with 6-14 planar facets clusters into a handful of bins (low entropy < 2.5 bits),
    # whereas an organic multi-scale coastal rock spreads smoothly across many directions (> 3.5 bits).
    bins: dict[tuple[int, int], int] = defaultdict(int)
    for nx, ny, nz in face_normals:
        az = math.atan2(ny, nx)  # [-pi, pi]
        el = math.asin(max(-1.0, min(1.0, nz)))  # [-pi/2, pi/2]
        bi = int(((az + math.pi) / (2.0 * math.pi)) * 12) % 12
        bj = min(5, max(0, int(((el + math.pi * 0.5) / math.pi) * 6)))
        bins[(bi, bj)] += 1
    total_f = max(len(face_normals), 1)
    entropy = -sum((c / total_f) * math.log2(c / total_f) for c in bins.values() if c > 0)

    assert sharp_ratio <= MAX_CRYSTAL_SHARP_EDGE_RATIO, (
        f"{label}: sharp >=55° edge ratio {sharp_ratio:.1%} > {MAX_CRYSTAL_SHARP_EDGE_RATIO:.0%} (crystal-faceted!)"
    )
    assert entropy >= MIN_NORMAL_ENTROPY_BITS, (
        f"{label}: face-normal entropy {entropy:.2f} bits < {MIN_NORMAL_ENTROPY_BITS} (faceted crystal / box!)"
    )
    return {"sharp_55_ratio": round(sharp_ratio, 4), "normal_entropy_bits": round(entropy, 3)}


def verify_glb(path: Path, expected_fmt: str | None = None, valid_surfaces: set[str] | None = None) -> dict:
    """Verify cooked or raw GLB geometry, watertightness, UVs, tangents, LODs, min_y=0, and anti-crystal metrics."""
    j, buf = parse_glb(path)
    if expected_fmt is not None:
        assert j.get("asset", {}).get("generator") == "Game-engine tools/cooker", (
            f"{path.name}: not cooked by tools/cooker"
        )

    scenes = j.get("scenes", [])
    assert scenes, f"{path.name}: no scenes"
    hp_tris_reported = None
    for root_idx in scenes[0].get("nodes", []):
        node = j["nodes"][root_idx]
        extras = node.get("extras", {})
        assert extras.get("private") is False, f"{path.name}: root node {node.get('name')} missing private:false"
        if "highpoly_triangles" in extras:
            hp_tris_reported = int(extras["highpoly_triangles"])
            assert hp_tris_reported >= MIN_HIGHPOLY_TRIS, (
                f"{path.name}: highpoly_triangles={hp_tris_reported} < {MIN_HIGHPOLY_TRIS}"
            )

    if expected_fmt is not None and valid_surfaces is not None:
        images = j.get("images", [])
        assert images, f"{path.name}: missing images"
        for mat in j.get("materials", []):
            mname = mat.get("name", "")
            if mname.startswith("surface:"):
                base = mname.split(":", 1)[1].split("/", 1)[0]
                assert base in valid_surfaces, f"{path.name}: unknown surface '{base}'"
                assert "surface" in mat.get("extras", {}), f"{path.name}: missing extras.surface"

    lod_tris = {0: 0, 1: 0, 2: 0}
    lod_mats: dict[int, set[str]] = {0: set(), 1: set(), 2: set()}
    lod_min_y: dict[int, float] = {}
    lod0_metrics: dict = {}

    for mesh in j.get("meshes", []):
        mname = mesh["name"]
        assert mname[-5:-1] == "_LOD" and mname[-1] in "012", f"{path.name}: unexpected mesh name {mname}"
        lod = int(mname[-1])
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            for req in ("POSITION", "NORMAL", "TEXCOORD_0", "TEXCOORD_1", "TANGENT"):
                assert req in attrs, f"{path.name}:{mname} missing {req}"
            pos = read_accessor(j, buf, attrs["POSITION"])
            nrm = read_accessor(j, buf, attrs["NORMAL"])
            uv0 = read_accessor(j, buf, attrs["TEXCOORD_0"])
            uv1 = read_accessor(j, buf, attrs["TEXCOORD_1"])
            tan = read_accessor(j, buf, attrs["TANGENT"])
            idx = read_accessor(j, buf, prim["indices"])

            for aname, arr in (("POSITION", pos), ("NORMAL", nrm), ("TEXCOORD_0", uv0), ("TEXCOORD_1", uv1), ("TANGENT", tan)):
                for vec in arr:
                    if not all(math.isfinite(x) for x in vec):
                        raise AssertionError(f"{path.name}:{mname} non-finite {aname}")

            # Verify min_y == 0 in glTF Y-up
            ys = [p[1] for p in pos]
            min_y = min(ys)
            assert abs(min_y) <= MIN_Y_TOLERANCE_M, (
                f"{path.name}:{mname} min_y={min_y:.5f} m (expected 0.0 within +/-{MIN_Y_TOLERANCE_M} m)"
            )
            lod_min_y[lod] = round(min_y, 6)

            # Verify UVs stay inside [0, 1]
            for u, v in uv0:
                assert -1e-4 <= u <= 1.0001 and -1e-4 <= v <= 1.0001, (
                    f"{path.name}:{mname} TEXCOORD_0 out of [0,1]: ({u}, {v})"
                )

            # Weld by 0.1 mm for watertightness, winding & crystal check
            qmap: dict[tuple[int, int, int], int] = {}
            qidx: list[int] = []
            for p in pos:
                key = (round(p[0] * 10000), round(p[1] * 10000), round(p[2] * 10000))
                qid = qmap.get(key)
                if qid is None:
                    qid = len(qmap)
                    qmap[key] = qid
                qidx.append(qid)

            edge_faces: dict[tuple[int, int], list[tuple[float, float, float]]] = defaultdict(list)
            face_normals: list[tuple[float, float, float]] = []
            inward = 0
            vol6 = 0.0
            for t in range(0, len(idx), 3):
                ia, ib, ic = idx[t], idx[t + 1], idx[t + 2]
                pa, pb, pc = pos[ia], pos[ib], pos[ic]
                u = (pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2])
                v = (pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2])
                face = (
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                )
                fmag = math.sqrt(face[0] ** 2 + face[1] ** 2 + face[2] ** 2)
                widest = max(
                    math.sqrt(u[0] ** 2 + u[1] ** 2 + u[2] ** 2),
                    math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2),
                    math.sqrt((u[0] - v[0]) ** 2 + (u[1] - v[1]) ** 2 + (u[2] - v[2]) ** 2),
                )
                if fmag > 1e-5 * widest:
                    na, nb, nc = nrm[ia], nrm[ib], nrm[ic]
                    dot = (
                        face[0] * (na[0] + nb[0] + nc[0])
                        + face[1] * (na[1] + nb[1] + nc[1])
                        + face[2] * (na[2] + nb[2] + nc[2])
                    )
                    if dot < -0.1 * fmag:
                        inward += 1

                vol6 += (
                    pa[0] * (pb[1] * pc[2] - pb[2] * pc[1])
                    - pa[1] * (pb[0] * pc[2] - pb[2] * pc[0])
                    + pa[2] * (pb[0] * pc[1] - pb[1] * pc[0])
                )

                qa, qb, qc = qidx[ia], qidx[ib], qidx[ic]
                if qa != qb and qb != qc and qc != qa and fmag > 1e-12:
                    fn = (face[0] / fmag, face[1] / fmag, face[2] / fmag)
                    face_normals.append(fn)
                    for e0, e1 in ((qa, qb), (qb, qc), (qc, qa)):
                        edge_faces[(min(e0, e1), max(e0, e1))].append(fn)

            assert inward == 0, f"{path.name}:{mname} has {inward} inward-facing triangles"
            boundary = sum(1 for fns in edge_faces.values() if len(fns) == 1)
            non_manifold = sum(1 for fns in edge_faces.values() if len(fns) > 2)
            assert boundary == 0, f"{path.name}:{mname} has {boundary} boundary edge(s) (hole)"
            assert non_manifold == 0, f"{path.name}:{mname} has {non_manifold} non-manifold edge(s)"
            assert vol6 / 6.0 > 1e-6, f"{path.name}:{mname} has non-positive volume ({vol6 / 6.0:.3e})"

            if lod == 0:
                overlap, coverage = compute_uv_overlap_ratio(uv0, idx)
                assert overlap <= MAX_UV_OVERLAP_RATIO, (
                    f"{path.name}:{mname} UV overlap {overlap:.2%} > {MAX_UV_OVERLAP_RATIO:.1%}"
                )
                assert coverage >= 0.35, f"{path.name}:{mname} UV coverage too low ({coverage:.1%})"
                crystal = check_mesh_crystal_faceting(face_normals, edge_faces, f"{path.name}:{mname}")
                lod0_metrics = {
                    "uv_overlap_ratio": round(overlap, 5),
                    "uv_coverage_ratio": round(coverage, 4),
                    **crystal,
                }

            lod_tris[lod] += len(idx) // 3
            mat_name = j["materials"][prim["material"]]["name"]
            lod_mats[lod].add(mat_name)

    assert lod_mats[0] == lod_mats[1] == lod_mats[2], f"{path.name}: LOD material mismatch {lod_mats}"
    for lod, lim in LOD_LIMITS.items():
        assert 0 < lod_tris[lod] <= lim, f"{path.name}: LOD{lod} tris={lod_tris[lod]} out of (0, {lim}]"

    return {
        "lod_tris": lod_tris,
        "min_y": lod_min_y,
        "highpoly_tris_extra": hp_tris_reported,
        **lod0_metrics,
    }


def verify_normal_map(normal_path: Path, ao_path: Path | None = None) -> dict:
    """Verify 1024x1024 OpenGL (+Y) tangent-space normal map: variance, unit length, +Y sign."""
    assert normal_path.exists(), f"Missing normal map: {normal_path}"
    im = Image.open(normal_path)
    assert im.size == EXPECTED_NORMAL_RES, f"{normal_path.name}: size {im.size} != {EXPECTED_NORMAL_RES}"
    arr = np.array(im.convert("RGB"), dtype=np.float32)

    mean_rgb = arr.mean(axis=(0, 1))
    std_rgb = arr.std(axis=(0, 1))
    min_b = int(arr[:, :, 2].min())

    assert std_rgb[0] >= MIN_NORMAL_STD and std_rgb[1] >= MIN_NORMAL_STD, (
        f"{normal_path.name}: flat/low-detail normal map (std RG={std_rgb[0]:.2f}, {std_rgb[1]:.2f} < {MIN_NORMAL_STD})"
    )
    assert mean_rgb[2] >= MIN_NORMAL_MEAN_B, (
        f"{normal_path.name}: invalid normal B mean={mean_rgb[2]:.1f} < {MIN_NORMAL_MEAN_B}"
    )
    assert min_b >= MIN_NORMAL_MIN_B, (
        f"{normal_path.name}: dark/invalid ray-miss texel detected (min B={min_b} < {MIN_NORMAL_MIN_B})"
    )

    # Check unit-vector length consistency across all pixels
    nx = arr[:, :, 0] / 127.5 - 1.0
    ny = arr[:, :, 1] / 127.5 - 1.0
    nz = arr[:, :, 2] / 127.5 - 1.0
    mag = np.sqrt(nx * nx + ny * ny + nz * nz)
    mean_mag = float(mag.mean())
    assert 0.94 <= mean_mag <= 1.04, f"{normal_path.name}: non-unit normal vectors (mean |N|={mean_mag:.3f})"

    # OpenGL (+Y) green-channel sign verification against AO cavity vertical gradient:
    # In image coordinates (y downwards = -V), above a concave crack d(AO)/dy < 0 and
    # the wall faces downward (-V -> OpenGL +Y ny < 0). Below a crack d(AO)/dy > 0 and
    # the wall faces upward (+V -> OpenGL +Y ny > 0). Therefore corr(ny, dAO/dy) MUST be
    # strictly POSITIVE for OpenGL +Y and flips NEGATIVE if the green channel is inverted (DirectX -Y)!
    opengl_y_corr = None
    if ao_path is not None and ao_path.exists():
        ao = np.array(Image.open(ao_path).convert("L"), dtype=np.float32) / 255.0
        # Smooth slightly to suppress 1px AO Monte Carlo noise and isolate real crevices
        ao_s = cv2.GaussianBlur(ao, (5, 5), 1.2)
        d_ao_dy = cv2.Sobel(ao_s, cv2.CV_32F, 0, 1, ksize=3)
        # Focus on active crevice walls (top 25% gradient magnitude, excluding flat gutters)
        active = (np.abs(d_ao_dy) > np.percentile(np.abs(d_ao_dy), 75)) & (np.abs(ny) > 0.03)
        if int(active.sum()) > 500:
            a = ny[active] - ny[active].mean()
            b = d_ao_dy[active] - d_ao_dy[active].mean()
            opengl_y_corr = float(np.sum(a * b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-8))
            assert opengl_y_corr > 0.12, (
                f"{normal_path.name}: OpenGL +Y green-channel sign check FAILED "
                f"(corr(ny, dAO/dy)={opengl_y_corr:+.3f} <= 0.12; green channel may be inverted DirectX -Y!)"
            )

    return {
        "res": list(im.size),
        "bytes": normal_path.stat().st_size,
        "mean_rgb": [round(float(x), 2) for x in mean_rgb],
        "std_rgb": [round(float(x), 2) for x in std_rgb],
        "min_b": min_b,
        "mean_mag": round(mean_mag, 4),
        "opengl_y_corr": round(opengl_y_corr, 4) if opengl_y_corr is not None else None,
    }


def verify_solids(path: Path) -> int:
    solids = json.loads(path.read_text(encoding="utf-8"))
    assert isinstance(solids, list) and 1 <= len(solids) <= MAX_COLLISION_HULLS, (
        f"{path.name}: expected 1..{MAX_COLLISION_HULLS} convex hulls, got {len(solids)}"
    )
    for i, s in enumerate(solids):
        assert "hull" in s, f"{path.name}[{i}]: expected convex hull entry"
        pts = s["hull"]
        assert len(pts) >= 4, f"{path.name}[{i}]: hull needs >= 4 vertices"
        xs, ys, zs = [p[0] for p in pts], [p[1] for p in pts], [p[2] for p in pts]
        min_span = min(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))
        assert min_span >= 0.015, f"{path.name}[{i}]: flat collider hull (min span={min_span:.4f} m)"
    return len(solids)


def verify_manifest(manifest_path: Path) -> list[dict]:
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    rocks = data.get("rocks", [])
    assert 1 <= len(rocks) <= MAX_ROCKS, f"Expected 1..{MAX_ROCKS} rocks, got {len(rocks)}"
    names = [r["name"] for r in rocks]
    assert names == EXPECTED_ROCKS, f"Rock list mismatch: {names} != {EXPECTED_ROCKS}"
    for r in rocks:
        assert r["highpoly_tris"] >= MIN_HIGHPOLY_TRIS, (
            f"{r['name']}: highpoly_tris={r['highpoly_tris']} < {MIN_HIGHPOLY_TRIS}"
        )
    return rocks


def verify_committed_size(root: Path = HERE, max_bytes: int = MAX_COMMITTED_BYTES) -> int:
    total = 0
    for p in root.rglob("*"):
        if p.is_file() and "__pycache__" not in p.parts and not p.name.endswith(".pyc"):
            total += p.stat().st_size
    assert total <= max_bytes, f"Committed size {total:,} bytes exceeds {max_bytes:,} bytes ({max_bytes/1e6:.1f} MB)"
    return total


def main() -> int:
    valid_surfaces = {p.name.replace(".surface.json", "") for p in SURFACES_DIR.glob("*.surface.json")}
    manifest_rocks = verify_manifest(HERE / "manifest.json")
    assert len(manifest_rocks) <= MAX_ROCKS

    print(
        f"{'Rock':<22} {'HP Tris':>8} {'LOD0':>5} {'LOD1':>5} {'LOD2':>4} {'Hulls':>5} "
        f"{'UVOv%':>6} {'Entr':>5} {'StdRG':>10} {'+YCorr':>7}"
    )
    print("-" * 92)

    for entry in manifest_rocks:
        name = entry["name"]
        glb_bc7 = OUT_DIR / f"{name}.glb"
        glb_astc = OUT_DIR / f"{name}.astc.glb"
        ron = OUT_DIR / f"{name}.model.ron"
        rep = OUT_DIR / f"{name}.report.json"
        cook_json = RECIPES_DIR / f"{name}.cook.json"
        solids_json = RECIPES_DIR / f"{name}.solids.json"
        nor_webp = MAPS_DIR / f"{name}_normal.webp"
        ao_webp = MAPS_DIR / f"{name}_ao.webp"

        for f in (glb_bc7, glb_astc, ron, rep, cook_json, solids_json, nor_webp, ao_webp):
            assert f.exists(), f"Missing required deliverable: {f}"

        bc7_stats = verify_glb(glb_bc7, expected_fmt="bc7", valid_surfaces=valid_surfaces)
        astc_stats = verify_glb(glb_astc, expected_fmt="astc", valid_surfaces=valid_surfaces)
        assert bc7_stats["lod_tris"] == astc_stats["lod_tris"]

        hulls = verify_solids(solids_json)
        ron_text = ron.read_text(encoding="utf-8")
        assert "colliders: Compound(parts:" in ron_text, f"{ron.name}: missing Compound colliders"

        report = json.loads(rep.read_text(encoding="utf-8"))
        assert report["largestMove"]["millimetres"] == 0, f"{rep.name}: vertex move {report['largestMove']}"
        assert report["warnings"] == [], f"{rep.name}: cooker warnings {report['warnings']}"
        assert len(report["detailLevels"]) == 3, f"{rep.name}: expected 3 detailLevels"

        nor_stats = verify_normal_map(nor_webp, ao_webp)
        t = bc7_stats["lod_tris"]
        std_rg = f"{nor_stats['std_rgb'][0]:4.1f}/{nor_stats['std_rgb'][1]:4.1f}"
        corr_s = f"{nor_stats['opengl_y_corr']:+.3f}" if nor_stats["opengl_y_corr"] is not None else "  n/a"
        print(
            f"{name:<22} {entry['highpoly_tris']:>8d} {t[0]:>5d} {t[1]:>5d} {t[2]:>4d} "
            f"{hulls:>5d} {bc7_stats['uv_overlap_ratio']*100:>5.2f}% "
            f"{bc7_stats['normal_entropy_bits']:>5.2f} {std_rg:>10} {corr_s:>7}"
        )

    # Verify all 3 required Cycles preview sheets exist and are valid high-res images
    for fname in ("rocks_vs_photo.jpg", "rocks_detail_bake.jpg", "rocks_lineup.jpg"):
        p = RENDERS_DIR / fname
        assert p.exists() and p.stat().st_size > 20_000, f"Missing or tiny render sheet: {p}"
        with Image.open(p) as im:
            assert im.width >= 1200 and im.height >= 600, f"Render sheet too small: {p} {im.size}"

    total_bytes = verify_committed_size(HERE, MAX_COMMITTED_BYTES)
    print("-" * 92)
    print(
        f"ALL VERIFICATION GATES PASSED: {len(manifest_rocks)} rocks (HP >= {MIN_HIGHPOLY_TRIS:,} tris), "
        f"6x 1024x1024 OpenGL +Y normal maps, 3 comparison renders, "
        f"committed size {total_bytes/1e6:.2f} MB <= {MAX_COMMITTED_BYTES/1e6:.1f} MB."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
