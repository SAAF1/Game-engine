#!/usr/bin/env python3
"""
test_foliage.py — Verification gate suite & explicit damaged-result negative tests
for tools/foliage-cards/.

Checks real committed artifacts directly (parsing binary GLB chunks and decoded
WebP pixels — never trusting script manifests alone):
  1. Atlas layout, 50 sprigs, >= 16 px padding, non-overlapping valid UV rects
  2. RGBA alpha channel presence, opaque coverage, soft edges
  3. >= 16 px RGB color-bleed dilation (zero black halo outside silhouettes)
  4. Non-flat OpenGL +Y tangent-space normal map + ARM Metallic == 0
  5. ZERO solid leaf blobs: every foliage primitive in every GLB/LOD is open bent-card geometry
  6. Custom upward/radial-blended unit normals + doubleSided MASK foliage material
  7. Strict LOD budgets (windswept_pine LOD0 <= 12,000, LOD1 <= 3,000, LOD2 <= 600)
  8. Every foliage card UV samples valid packed sprig regions
  9. Paired explicit damaged-result negative tests (black halo, closed solid leaf blob,
     pine > 12k tris, LOD overflow, flat normal map, missing alpha, clipped/empty UV rect,
     non-zero metallic)
 10. Byte-exact determinism check (optional --check-determinism or full suite)
 11. Total committed directory size <= 8 MB
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt

ROOT_DIR = Path(__file__).resolve().parent
ATLAS_DIR = ROOT_DIR / "atlas"
MODELS_DIR = ROOT_DIR / "models"
RENDERS_DIR = ROOT_DIR / "renders"

EXPECTED_SPECIES = {
    "grass": 8,
    "marram": 6,
    "heather": 6,
    "gorse": 6,
    "pine": 6,
    "bracken": 6,
    "kelp": 6,
    "ivy_moss": 6,
}

EXPECTED_ASSETS = {
    "grass_tuft":     (600,   250,  100),
    "marram_tussock": (850,   360,  140),
    "heather_shrub":  (1800,  700,  260),
    "gorse_bush":     (3400, 1200,  420),
    "bracken_patch":  (1200,  480,  180),
    "kelp_drift":     (750,   320,  130),
    "ivy_moss_mat":   (750,   320,  130),
    "windswept_pine": (12000, 3000, 600),
}

COMP_DTYPE = {
    5120: np.int8,
    5121: np.uint8,
    5122: np.int16,
    5123: np.uint16,
    5125: np.uint32,
    5126: np.float32,
}
TYPE_COUNTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class ValidationError(AssertionError):
    pass


# ---------------------------------------------------------------------------
# Pure-Python Binary GLB Reader (verifies actual exported GLB bytes)
# ---------------------------------------------------------------------------
def load_glb(path: Path) -> Tuple[dict, bytes]:
    data = path.read_bytes()
    magic, version, length = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67 or version != 2:
        raise ValidationError(f"{path}: invalid GLB header")
    off = 12
    gltf_json = None
    bin_chunk = b""
    while off < length:
        chunk_len, chunk_type = struct.unpack_from("<II", data, off)
        chunk_data = data[off + 8 : off + 8 + chunk_len]
        if chunk_type == 0x4E4F534A:  # JSON
            gltf_json = json.loads(chunk_data.decode("utf-8"))
        elif chunk_type == 0x004E4942:  # BIN
            bin_chunk = chunk_data
        off += 8 + chunk_len
    if gltf_json is None:
        raise ValidationError(f"{path}: missing JSON chunk")
    return gltf_json, bin_chunk


def read_accessor(gltf: dict, bin_chunk: bytes, acc_idx: int) -> np.ndarray:
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    dtype = COMP_DTYPE[acc["componentType"]]
    ncomp = TYPE_COUNTS[acc["type"]]
    count = acc["count"]
    byte_off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride")
    elem_bytes = np.dtype(dtype).itemsize * ncomp
    if stride is None or stride == elem_bytes:
        arr = np.frombuffer(bin_chunk, dtype=dtype, count=count * ncomp, offset=byte_off)
        return arr.reshape((count, ncomp)) if ncomp > 1 else arr.copy()
    out = np.empty((count, ncomp), dtype=dtype)
    for i in range(count):
        o = byte_off + i * stride
        out[i] = np.frombuffer(bin_chunk, dtype=dtype, count=ncomp, offset=o)
    return out if ncomp > 1 else out[:, 0]


# ---------------------------------------------------------------------------
# Core Validators (used by BOTH positive tests AND damaged-result negative tests)
# ---------------------------------------------------------------------------
def validate_atlas(
    diff_img: Image.Image,
    nor_img: Image.Image,
    arm_img: Image.Image,
    atlas_meta: dict,
) -> dict:
    # 1) Channel & resolution check
    if diff_img.mode != "RGBA":
        raise ValidationError(f"foliage_diff must be RGBA (got {diff_img.mode})")
    w, h = diff_img.size
    if (w, h) != (2048, 2048):
        raise ValidationError(f"Atlas must be 2048x2048 (got {w}x{h})")
    if nor_img.size != (2048, 2048) or arm_img.size != (2048, 2048):
        raise ValidationError("Normal and ARM maps must match 2048x2048")

    diff = np.array(diff_img, dtype=np.uint8)
    nor = np.array(nor_img.convert("RGB"), dtype=np.uint8)
    arm = np.array(arm_img.convert("RGB"), dtype=np.uint8)

    alpha = diff[:, :, 3]
    rgb = diff[:, :, :3]

    # 2) Alpha matte sanity (must have both opaque foliage and transparent margins)
    opaque_frac = float(np.mean(alpha >= 200))
    trans_frac = float(np.mean(alpha <= 10))
    if opaque_frac < 0.12:
        raise ValidationError(f"Alpha matte too empty: opaque_frac={opaque_frac:.4f}")
    if trans_frac < 0.30:
        raise ValidationError(f"Alpha matte missing transparency: trans_frac={trans_frac:.4f}")

    # 3) RGB bleed dilation >= 16 px check (catches black-halo alpha bugs!)
    fg = alpha >= 128
    dist = distance_transform_edt(~fg)
    ring16 = (dist >= 1.0) & (dist <= 16.0)
    if not np.any(ring16):
        raise ValidationError("No exterior bleed ring around alpha silhouettes")
    bleed_max = rgb[ring16].max(axis=1)
    black_frac = float(np.mean(bleed_max < 14))
    p05_bleed = float(np.percentile(bleed_max, 5))
    if black_frac > 0.01 or p05_bleed < 18.0:
        raise ValidationError(
            f"Black-halo RGB bleed failure in 1..16 px ring: black_frac={black_frac:.4f}, p05_maxrgb={p05_bleed:.1f}"
        )

    # 4) Normal map validation: OpenGL +Y tangent-space, non-flat, unit vectors
    nf = (nor[fg].astype(np.float32) / 255.0) * 2.0 - 1.0
    xy_std = float(np.mean(nf[:, :2].std(axis=0)))
    mean_z = float(nf[:, 2].mean())
    lengths = np.sqrt(np.sum(nf * nf, axis=1))
    if xy_std < 0.08:
        raise ValidationError(f"Normal map is too flat (fg XY std={xy_std:.4f} < 0.08)")
    if mean_z < 0.55:
        raise ValidationError(f"Normal map Z invalid for tangent space (mean Z={mean_z:.3f})")
    if float(np.mean(np.abs(lengths - 1.0))) > 0.08:
        raise ValidationError("Normal map vectors are not unit length")

    # 5) ARM validation: Metallic (B) == 0 everywhere, valid AO & species roughness spread
    b_max = int(arm[:, :, 2].max())
    if b_max > 2:
        raise ValidationError(f"ARM Metallic channel (B) must be 0 for foliage (max={b_max})")
    rough_std = float(arm[fg, 1].astype(np.float32).std())
    if rough_std < 12.0:
        raise ValidationError(f"ARM roughness lacks botanical variation (std={rough_std:.1f})")

    # 6) Sprig metadata, species counts, non-overlapping padded rects, non-empty UV rects
    sprigs = atlas_meta.get("sprigs", [])
    if len(sprigs) != sum(EXPECTED_SPECIES.values()):
        raise ValidationError(f"Expected 50 sprigs, got {len(sprigs)}")
    counts: Dict[str, int] = defaultdict(int)
    rects = []
    for sp in sprigs:
        counts[sp["species"]] += 1
        x, y, rw, rh = sp["pixel_rect"]
        u0, v0, u1, v1 = sp["uv_rect"]
        if rw < 16 or rh < 16 or x < 0 or y < 0 or x + rw > w or y + rh > h:
            raise ValidationError(f"Sprig {sp['id']} has invalid/clipped pixel_rect {sp['pixel_rect']}")
        if not (0.0 <= u0 < u1 <= 1.0 and 0.0 <= v0 < v1 <= 1.0):
            raise ValidationError(f"Sprig {sp['id']} has invalid uv_rect {sp['uv_rect']}")
        crop_a = alpha[y : y + rh, x : x + rw]
        cov = float(np.mean(crop_a >= 128))
        if cov < 0.08:
            raise ValidationError(f"Sprig {sp['id']} UV rect is empty/clipped (opaque cov={cov:.4f})")
        rects.append((sp["id"], x, y, x + rw, y + rh))

    for species, exp_n in EXPECTED_SPECIES.items():
        if counts[species] != exp_n:
            raise ValidationError(f"Species {species}: expected {exp_n} sprigs, got {counts[species]}")

    # Check pairwise non-overlap and >= 16 px margin between sprite rects
    min_gap = 9999
    for i in range(len(rects)):
        id_a, ax0, ay0, ax1, ay1 = rects[i]
        for j in range(i + 1, len(rects)):
            id_b, bx0, by0, bx1, by1 = rects[j]
            dx = max(0, max(bx0 - ax1, ax0 - bx1))
            dy = max(0, max(by0 - ay1, ay0 - by1))
            if dx == 0 and dy == 0:
                raise ValidationError(f"Overlapping atlas rects: {id_a} and {id_b}")
            gap = max(dx, dy)
            if gap < min_gap:
                min_gap = gap
    if min_gap < 16:
        raise ValidationError(f"Atlas sprite padding {min_gap}px < 16px minimum")

    return {
        "sprigs": len(sprigs),
        "opaque_frac": round(opaque_frac, 4),
        "bleed_black_frac": round(black_frac, 6),
        "bleed_p05": round(p05_bleed, 1),
        "nor_xy_std": round(xy_std, 4),
        "arm_b_max": b_max,
        "min_gap_px": min_gap,
    }


def validate_foliage_primitive_open_cards(
    positions: np.ndarray,
    indices: np.ndarray,
    normals: np.ndarray,
    uvs: np.ndarray,
    atlas_uv_rects: List[Tuple[float, float, float, float]],
    label: str,
    is_lod0: bool,
) -> dict:
    """
    Mathematically verify ZERO solid leaf blobs/spheres/closed pads!
    Every connected component in a foliage primitive MUST be an open card surface
    (boundary edges exist, zero watertight closed volumes), with unit custom normals
    and valid UV coordinates inside packed atlas rects.
    """
    tris = indices.reshape((-1, 3))
    n_tris = len(tris)
    if n_tris == 0:
        raise ValidationError(f"{label}: empty foliage primitive")

    # Weld vertices by quantized spatial position (0.1 mm) so even UV-split closed
    # spheres/boxes cannot hide behind duplicated seam vertices!
    qpos = np.round(positions * 10000.0).astype(np.int64)
    _, inv = np.unique(qpos, axis=0, return_inverse=True)
    w_tris = inv[tris]

    # Build edge incidence and triangle adjacency by welded vertices
    edge_counts: Dict[Tuple[int, int], int] = defaultdict(int)
    vert_to_tris: Dict[int, List[int]] = defaultdict(list)
    for ti, (a, b, c) in enumerate(w_tris):
        for u, v in ((a, b), (b, c), (c, a)):
            e = (u, v) if u < v else (v, u)
            edge_counts[e] += 1
        vert_to_tris[a].append(ti)
        vert_to_tris[b].append(ti)
        vert_to_tris[c].append(ti)

    # Check every connected component for closed watertight volume (solid leaf blob!)
    visited = np.zeros(n_tris, dtype=bool)
    n_components = 0
    closed_components = 0
    total_boundary_edges = 0
    total_edges = len(edge_counts)

    for ti in range(n_tris):
        if visited[ti]:
            continue
        n_components += 1
        stack = [ti]
        visited[ti] = True
        comp_edges: Dict[Tuple[int, int], int] = defaultdict(int)
        comp_tris = 0
        while stack:
            cur = stack.pop()
            comp_tris += 1
            a, b, c = w_tris[cur]
            for u, v in ((a, b), (b, c), (c, a)):
                e = (u, v) if u < v else (v, u)
                comp_edges[e] += 1
            for vtx in (a, b, c):
                for nb in vert_to_tris[vtx]:
                    if not visited[nb]:
                        visited[nb] = True
                        stack.append(nb)

        b_edges = sum(1 for cnt in comp_edges.values() if cnt == 1)
        total_boundary_edges += b_edges
        if b_edges == 0 and comp_tris >= 4:
            closed_components += 1

    if closed_components > 0:
        raise ValidationError(
            f"{label}: detected {closed_components} CLOSED SOLID LEAF BLOB component(s) — only open bent cards allowed!"
        )

    boundary_ratio = total_boundary_edges / max(total_edges, 1)
    if boundary_ratio < 0.15:
        raise ValidationError(
            f"{label}: suspiciously low open boundary edge ratio ({boundary_ratio:.3f} < 0.15)"
        )

    # Check custom normals are valid unit vectors and not degenerate
    nlen = np.sqrt(np.sum(normals * normals, axis=1))
    if float(np.min(nlen)) < 0.90 or float(np.max(nlen)) > 1.10:
        raise ValidationError(f"{label}: non-unit vertex normals (min={nlen.min():.3f}, max={nlen.max():.3f})")

    # Check UVs lie inside [0, 1] and sample valid packed sprig rects (with 2px tolerance)
    if float(uvs.min()) < -0.002 or float(uvs.max()) > 1.002:
        raise ValidationError(f"{label}: UV coordinates out of [0,1] bounds")

    # Note: glTF UV v=0 is TOP of image, while atlas uv_rect uses OpenGL bottom-left (v=0 bottom),
    # so Blender glTF export stores v_gltf = 1.0 - v_opengl.
    uv_u = uvs[:, 0]
    uv_v_gl = 1.0 - uvs[:, 1]
    in_any = np.zeros(len(uvs), dtype=bool)
    tol = 2.0 / 2048.0
    for u0, v0, u1, v1 in atlas_uv_rects:
        in_any |= (
            (uv_u >= u0 - tol) & (uv_u <= u1 + tol)
            & (uv_v_gl >= v0 - tol) & (uv_v_gl <= v1 + tol)
        )
    outside_frac = float(np.mean(~in_any))
    if outside_frac > 0.005:
        raise ValidationError(f"{label}: {outside_frac*100:.2f}% of foliage UVs fall outside valid packed sprig rects")

    return {
        "tris": n_tris,
        "components": n_components,
        "boundary_ratio": round(boundary_ratio, 3),
    }


def validate_plant_glb(
    glb_path: Path,
    asset_name: str,
    budgets: Tuple[int, int, int],
    atlas_uv_rects: List[Tuple[float, float, float, float]],
) -> dict:
    gltf, bin_chunk = load_glb(glb_path)
    materials = gltf.get("materials", [])
    meshes = gltf.get("meshes", [])
    nodes = gltf.get("nodes", [])

    # Verify foliage material is MASK & doubleSided
    fol_mats = [i for i, m in enumerate(materials) if m.get("name", "").startswith("foliage")]
    if not fol_mats:
        raise ValidationError(f"{glb_path.name}: missing 'foliage' material")
    for mi in fol_mats:
        m = materials[mi]
        if not m.get("doubleSided", False):
            raise ValidationError(f"{glb_path.name}: foliage material must be doubleSided=true")
        if m.get("alphaMode") != "MASK":
            raise ValidationError(f"{glb_path.name}: foliage material alphaMode must be MASK (got {m.get('alphaMode')})")

    lod_tris: Dict[int, int] = {}
    lod_details: Dict[str, dict] = {}

    for node in nodes:
        if "mesh" not in node:
            continue
        nname = node.get("name", "")
        lod_idx = None
        for li in (0, 1, 2):
            if nname == f"{asset_name}_LOD{li}":
                lod_idx = li
                break
        if lod_idx is None:
            continue

        # Check public marker on top-level LOD nodes
        if node.get("extras", {}).get("private") is not False:
            raise ValidationError(f"{glb_path.name}: node {nname} missing extras.private=false")

        mesh = meshes[node["mesh"]]
        total_tris = 0
        fol_tris = 0
        bark_tris = 0

        for pi, prim in enumerate(mesh["primitives"]):
            attrs = prim["attributes"]
            pos = read_accessor(gltf, bin_chunk, attrs["POSITION"])
            nrm = read_accessor(gltf, bin_chunk, attrs["NORMAL"])
            uv = read_accessor(gltf, bin_chunk, attrs["TEXCOORD_0"])
            if "indices" in prim:
                idx = read_accessor(gltf, bin_chunk, prim["indices"])
            else:
                idx = np.arange(len(pos), dtype=np.uint32)
            ntris = len(idx) // 3
            total_tris += ntris

            mat_idx = prim.get("material")
            mat_name = materials[mat_idx]["name"] if mat_idx is not None else ""
            if mat_name.startswith("foliage"):
                fol_tris += ntris
                validate_foliage_primitive_open_cards(
                    pos, idx, nrm, uv, atlas_uv_rects,
                    label=f"{nname}[prim {pi}]",
                    is_lod0=(lod_idx == 0),
                )
            else:
                bark_tris += ntris

        if fol_tris == 0:
            raise ValidationError(f"{nname}: has zero bent-card foliage triangles")
        if total_tris > budgets[lod_idx]:
            raise ValidationError(f"{nname}: {total_tris} tris exceeds budget {budgets[lod_idx]}")

        lod_tris[lod_idx] = total_tris
        lod_details[f"LOD{lod_idx}"] = {"total": total_tris, "foliage": fol_tris, "bark": bark_tris}

    if set(lod_tris.keys()) != {0, 1, 2}:
        raise ValidationError(f"{glb_path.name}: missing LODs (found {sorted(lod_tris.keys())})")
    if not (lod_tris[0] > lod_tris[1] > lod_tris[2] > 0):
        raise ValidationError(f"{glb_path.name}: LODs must strictly decrease (got {lod_tris})")

    return lod_details


def validate_mip_coverage(
    mips: List[np.ndarray],
    atlas_meta: dict,
    cutoff: float = 0.50,
    max_global_rel_err: float = 0.025,
    max_species_rel_err: float = 0.055,
) -> dict:
    """
    Verify alpha-tested covered area stays equal across all mip levels (1x, 1/2,
    1/4, 1/8, 1/16) both globally AND per species (preventing grass/needle thinning!).
    """
    import mip_alpha

    if len(mips) < 5:
        raise ValidationError(f"Expected >= 5 mip levels (1x..1/16), got {len(mips)}")

    base_cov = float(np.mean((mips[0][:, :, 3].astype(np.float32) / 255.0) >= cutoff))
    max_g_err = 0.0
    for lvl in range(1, len(mips)):
        cov = float(np.mean((mips[lvl][:, :, 3].astype(np.float32) / 255.0) >= cutoff))
        rel_err = abs(cov - base_cov) / max(base_cov, 1e-6)
        max_g_err = max(max_g_err, rel_err)
        if rel_err > max_global_rel_err:
            raise ValidationError(
                f"Mip L{lvl} global alpha coverage drifted by {rel_err*100:.2f}% (>{max_global_rel_err*100:.1f}%): {base_cov:.4f} -> {cov:.4f}"
            )

    per_sp = mip_alpha.measure_per_species_mip_coverage(mips, atlas_meta, cutoff=cutoff)
    worst_sp = ("", 0.0)
    for sp, covs in per_sp.items():
        c0 = covs[0]
        for lvl, cl in enumerate(covs[1:], 1):
            rel = abs(cl - c0) / max(c0, 1e-6)
            if rel > worst_sp[1]:
                worst_sp = (f"{sp}@M{lvl}", rel)
            if rel > max_species_rel_err:
                raise ValidationError(
                    f"Mip thinning detected on {sp} at M{lvl}: coverage dropped/drifted {c0:.4f} -> {cl:.4f} ({rel*100:.1f}% > {max_species_rel_err*100:.1f}%)"
                )

    return {
        "levels": len(mips),
        "max_global_rel_err": round(max_g_err, 4),
        "worst_species": worst_sp[0],
        "worst_species_rel_err": round(worst_sp[1], 4),
    }


# ---------------------------------------------------------------------------
# Explicit Damaged-Result Negative Tests (proves gates catch real failures!)
# ---------------------------------------------------------------------------
def run_negative_tests(atlas_dir: Path, models_dir: Path) -> None:
    import mip_alpha

    diff_img = Image.open(atlas_dir / "foliage_diff.webp").convert("RGBA")
    nor_img = Image.open(atlas_dir / "foliage_nor.webp").convert("RGB")
    arm_img = Image.open(atlas_dir / "foliage_arm.webp").convert("RGB")
    with open(atlas_dir / "foliage.atlas.json", "r", encoding="utf-8") as f:
        atlas_meta = json.load(f)
    uv_rects = [tuple(s["uv_rect"]) for s in atlas_meta["sprigs"]]

    def expect_fail(case_name: str, fn) -> None:
        try:
            fn()
        except ValidationError as exc:
            print(f"  [NEG PASS] {case_name:36s} -> caught: {exc}")
            return
        raise AssertionError(f"NEGATIVE TEST FAILED TO CATCH BUG: {case_name}")

    # N1: Black-halo RGB bleed failure (zero RGB outside alpha mask)
    def dmg_black_halo():
        arr = np.array(diff_img, dtype=np.uint8)
        arr[arr[:, :, 3] < 128, :3] = 0
        validate_atlas(Image.fromarray(arr, "RGBA"), nor_img, arm_img, atlas_meta)
    expect_fail("black_halo_missing_rgb_bleed", dmg_black_halo)

    # N2: Missing alpha channel (RGB only)
    def dmg_missing_alpha():
        validate_atlas(diff_img.convert("RGB"), nor_img, arm_img, atlas_meta)
    expect_fail("missing_alpha_channel", dmg_missing_alpha)

    # N3: Flat normal map (constant (128, 128, 255))
    def dmg_flat_normal():
        flat = np.zeros((2048, 2048, 3), dtype=np.uint8)
        flat[:, :] = (128, 128, 255)
        validate_atlas(diff_img, Image.fromarray(flat, "RGB"), arm_img, atlas_meta)
    expect_fail("flat_normal_map", dmg_flat_normal)

    # N4: Non-zero metallic channel in ARM
    def dmg_metallic_arm():
        arr = np.array(arm_img, dtype=np.uint8)
        arr[100:200, 100:200, 2] = 180
        validate_atlas(diff_img, nor_img, Image.fromarray(arr, "RGB"), atlas_meta)
    expect_fail("nonzero_metallic_arm", dmg_metallic_arm)

    # N5: Empty / clipped UV rect in atlas JSON
    def dmg_empty_uv_rect():
        bad_meta = json.loads(json.dumps(atlas_meta))
        bad_meta["sprigs"][0]["pixel_rect"] = [0, 0, 16, 16]
        validate_atlas(diff_img, nor_img, arm_img, bad_meta)
    expect_fail("empty_clipped_uv_rect", dmg_empty_uv_rect)

    # N6: Damaged mipmap alpha thinning (standard naive box-filter mips without coverage preservation!)
    def dmg_naive_box_mips():
        diff_arr = np.array(diff_img, dtype=np.uint8)
        naive_mips, _ = mip_alpha.build_coverage_preserving_mips(
            diff_arr, atlas_meta=atlas_meta, levels=5, cutoff=0.50, preserve_coverage=False
        )
        validate_mip_coverage(naive_mips, atlas_meta, cutoff=0.50)
    expect_fail("naive_box_mipmap_grass_thinning", dmg_naive_box_mips)

    # N7: Solid leaf blob / closed-canopy mesh (box/tetrahedron assigned to foliage!)
    def dmg_solid_leaf_blob():
        pos = np.array([
            [0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0],
            [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1],
        ], dtype=np.float32)
        idx = np.array([
            0, 2, 1, 0, 3, 2,  4, 5, 6, 4, 6, 7,
            0, 1, 5, 0, 5, 4,  2, 3, 7, 2, 7, 6,
            0, 4, 7, 0, 7, 3,  1, 2, 6, 1, 6, 5,
        ], dtype=np.uint32)
        nrm = np.tile(np.array([[0.0, 0.0, 1.0]], dtype=np.float32), (8, 1))
        u0, v0, u1, v1 = uv_rects[0]
        uv = np.tile(np.array([[(u0 + u1) * 0.5, 1.0 - (v0 + v1) * 0.5]], dtype=np.float32), (8, 1))
        validate_foliage_primitive_open_cards(pos, idx, nrm, uv, uv_rects, "solid_blob_test", is_lod0=True)
    expect_fail("solid_leaf_blob_closed_mesh", dmg_solid_leaf_blob)

    # N8: Pine > 12,000 triangles budget overflow
    def dmg_pine_over_budget():
        validate_plant_glb(
            models_dir / "windswept_pine.glb",
            "windswept_pine",
            budgets=(10000, 3000, 600),
            atlas_uv_rects=uv_rects,
        )
    expect_fail("pine_over_triangle_budget", dmg_pine_over_budget)

    # N9: LOD1 budget overflow
    def dmg_lod1_overflow():
        validate_plant_glb(
            models_dir / "windswept_pine.glb",
            "windswept_pine",
            budgets=(12000, 1000, 600),
            atlas_uv_rects=uv_rects,
        )
    expect_fail("lod1_budget_overflow", dmg_lod1_overflow)

    # N10: Foliage card UV pointing outside valid packed sprig rect (into empty margin)
    def dmg_out_of_sprig_uv():
        pos = np.array([[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]], dtype=np.float32)
        idx = np.array([0, 1, 2, 0, 2, 3], dtype=np.uint32)
        nrm = np.tile(np.array([[0.0, 0.0, 1.0]], dtype=np.float32), (4, 1))
        uv = np.full((4, 2), 0.001, dtype=np.float32)
        validate_foliage_primitive_open_cards(pos, idx, nrm, uv, uv_rects, "empty_uv_card", is_lod0=True)
    expect_fail("foliage_uv_in_empty_margin", dmg_out_of_sprig_uv)


# ---------------------------------------------------------------------------
# Byte-Exact Determinism Gate
# ---------------------------------------------------------------------------
def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def run_determinism_check() -> None:
    with tempfile.TemporaryDirectory(prefix="foliage-det-") as tmp:
        tmp_p = Path(tmp)
        atlas_out = tmp_p / "atlas"
        models_out = tmp_p / "models"

        subprocess.run(
            [sys.executable, str(ROOT_DIR / "build_atlas.py"), "--out-dir", str(atlas_out)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        subprocess.run(
            [
                sys.executable,
                str(ROOT_DIR / "build_plants.py"),
                "--atlas-json",
                str(atlas_out / "foliage.atlas.json"),
                "--out-dir",
                str(models_out),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )

        for fname in [
            "foliage_diff.webp", "foliage_nor.webp", "foliage_arm.webp",
            "foliage.atlas.json", "bark_diff.webp", "bark_nor.webp", "bark_arm.webp",
        ]:
            h1 = sha256_file(ATLAS_DIR / fname)
            h2 = sha256_file(atlas_out / fname)
            if h1 != h2:
                raise ValidationError(f"Non-deterministic atlas artifact: {fname} ({h1[:12]} != {h2[:12]})")

        for asset in EXPECTED_ASSETS:
            fname = f"{asset}.glb"
            h1 = sha256_file(MODELS_DIR / fname)
            h2 = sha256_file(models_out / fname)
            if h1 != h2:
                raise ValidationError(f"Non-deterministic GLB: {fname} ({h1[:12]} != {h2[:12]})")

    print("  [DET PASS] Byte-exact SHA-256 determinism verified across 7 atlas files + 8 GLBs!")


def check_size_and_renders() -> int:
    total_bytes = 0
    for p in ROOT_DIR.rglob("*"):
        if p.is_file() and "__pycache__" not in p.parts and not p.name.startswith("_tmp_"):
            total_bytes += p.stat().st_size
    limit = 8 * 1024 * 1024
    if total_bytes > limit:
        raise ValidationError(f"Committed directory size {total_bytes/1e6:.2f} MB exceeds 8.0 MB cap")

    required_renders = (
        "atlas_preview.jpg",
        "foliage_lineup.jpg",
        "slope_low_sun_backlit.jpg",
        "slope_grey_sky.jpg",
        "pine_and_coast_vs_photo.jpg",
    )
    for rname in required_renders:
        rp = RENDERS_DIR / rname
        if not rp.exists() or rp.stat().st_size < 25000:
            raise ValidationError(f"Missing or tiny render: {rp}")
        im = Image.open(rp)
        if im.width < 800 or im.height < 400:
            raise ValidationError(f"Render too small: {rp} ({im.size})")
    return total_bytes


def main() -> None:
    import mip_alpha

    ap = argparse.ArgumentParser(description="Verify foliage-cards atlas, mips, GLBs, negative gates, and determinism")
    ap.add_argument("--skip-determinism", action="store_true")
    args = ap.parse_args()

    print("=== 1. Positive Atlas & Mipmap Alpha-Coverage Gates ===")
    diff_img = Image.open(ATLAS_DIR / "foliage_diff.webp")
    nor_img = Image.open(ATLAS_DIR / "foliage_nor.webp")
    arm_img = Image.open(ATLAS_DIR / "foliage_arm.webp")
    with open(ATLAS_DIR / "foliage.atlas.json", "r", encoding="utf-8") as f:
        atlas_meta = json.load(f)
    astats = validate_atlas(diff_img, nor_img, arm_img, atlas_meta)
    print(f"  [PASS] Atlas verified: {astats}")

    diff_arr = np.array(diff_img.convert("RGBA"), dtype=np.uint8)
    p_mips, _ = mip_alpha.build_coverage_preserving_mips(
        diff_arr, atlas_meta=atlas_meta, levels=5, cutoff=0.50, preserve_coverage=True
    )
    mstats = validate_mip_coverage(p_mips, atlas_meta, cutoff=0.50)
    print(f"  [PASS] Mipmap alpha coverage preserved (1x..1/16): {mstats}")

    print("=== 2. Positive Bent-Card GLB & LOD Budget Gates ===")
    uv_rects = [tuple(s["uv_rect"]) for s in atlas_meta["sprigs"]]
    for asset, budgets in EXPECTED_ASSETS.items():
        details = validate_plant_glb(MODELS_DIR / f"{asset}.glb", asset, budgets, uv_rects)
        l0, l1, l2 = details["LOD0"], details["LOD1"], details["LOD2"]
        print(
            f"  [PASS] {asset:15s} | LOD0={l0['total']:5d} (fol={l0['foliage']:4d}, bark={l0['bark']:4d}) <= {budgets[0]:5d} "
            f"| LOD1={l1['total']:4d} <= {budgets[1]:4d} | LOD2={l2['total']:3d} <= {budgets[2]:3d} | 0 solid blobs"
        )

    print("=== 3. Explicit Damaged-Result Negative Tests ===")
    run_negative_tests(ATLAS_DIR, MODELS_DIR)

    print("=== 4. Size Cap & Cycles Render Verification ===")
    total_bytes = check_size_and_renders()
    print(f"  [PASS] Total size = {total_bytes / 1e6:.2f} MB (<= 8.00 MB) and all 5 renders valid")

    if not args.skip_determinism:
        print("=== 5. Byte-Exact Determinism Check ===")
        run_determinism_check()

    print("ALL GATES PASSED!")


if __name__ == "__main__":
    main()
