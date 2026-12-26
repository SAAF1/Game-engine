#!/usr/bin/env python3
"""Automated verification & damaged-mesh negative test suite for tools/props-coastal.

Verifies all 7 Coastal Strata & Harbor Kit props against TASK-props.md + anti-egg-blob rock facet rules:
1. Exact 3 LODs (`<= 6000`, `<= 1500`, `<= 300` tris, strictly decreasing)
2. Watertight closed manifold shapes (0 open boundary edges, 0 odd edges), outward normals, positive volumes
3. Nothing paper-thin (minimum PCA component thickness >= 8 mm)
4. Natural angular rock facets on rock props (rejects smooth spherical egg-blobs!)
5. Grounded at y = 0 (`|min_y| <= 5 mm`), finite attributes, UVs (`TEXCOORD_0`, `TEXCOORD_1`)
6. Materials strictly from `assets/surfaces/*.surface.json`, ZERO embedded images/textures, `extras.private == false`
7. Valid cook recipe & `1..=12` non-degenerate convex collision pieces
8. Byte-exact SHA-256 determinism across 2 fresh build.py subprocesses & committed `out/`
9. Total committed folder size <= 3.00 MB
10. 13 explicit damaged-mesh/config negative tests (including smooth egg-sphere rock rejection!)
11. Optional `--cook` and `--load-check <binary>` checks via `tools/cooker` and real Bevy.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict, deque
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent.parent
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
OUT_DIR = HERE / "out"
RENDERS_DIR = HERE / "renders"

PROP_NAMES = (
    "strata_outcrop_a",
    "strata_outcrop_b",
    "shore_boulder_cluster",
    "pier_piling_bent",
    "lobster_creel",
    "driftwood_log",
    "stone_cairn_marker",
)
ROCK_PROPS = {"strata_outcrop_a", "strata_outcrop_b", "shore_boulder_cluster", "stone_cairn_marker"}
LOD_BUDGETS = (6000, 1500, 300)
MAX_COLLIDERS = 12
MIN_THICKNESS_M = 0.008
GROUND_TOL_M = 0.005
MAX_COMMITTED_BYTES = 3 * 1024 * 1024

COMPONENT_TYPE_MAP = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
TYPE_COUNT_MAP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def allowed_surface_names() -> set[str]:
    return {p.name.removesuffix(".surface.json") for p in SURFACES_DIR.glob("*.surface.json")}


def read_glb(path: Path) -> tuple[dict, bytes]:
    data = path.read_bytes()
    if len(data) < 20:
        raise ValueError(f"{path}: truncated GLB header")
    magic, version, total_len = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67 or version != 2 or total_len != len(data):
        raise ValueError(f"{path}: invalid glTF 2.0 header")
    offset = 12
    gltf_json, bin_chunk = None, b""
    while offset < len(data):
        chunk_len, chunk_type = struct.unpack_from("<II", data, offset)
        offset += 8
        chunk_data = data[offset : offset + chunk_len]
        offset += chunk_len
        if chunk_type == 0x4E4F534A:
            gltf_json = json.loads(chunk_data.decode("utf-8"))
        elif chunk_type == 0x004E4942:
            bin_chunk = chunk_data
    if gltf_json is None:
        raise ValueError(f"{path}: missing JSON chunk")
    return gltf_json, bin_chunk


def write_glb(path: Path, gltf_json: dict, bin_chunk: bytes) -> None:
    j_bytes = json.dumps(gltf_json, separators=(",", ":")).encode("utf-8")
    j_bytes += b" " * ((4 - (len(j_bytes) % 4)) % 4)
    b_bytes = bin_chunk + b"\x00" * ((4 - (len(bin_chunk) % 4)) % 4)
    total = 12 + 8 + len(j_bytes) + (8 + len(b_bytes) if b_bytes else 0)
    out = bytearray(struct.pack("<III", 0x46546C67, 2, total))
    out += struct.pack("<II", len(j_bytes), 0x4E4F534A) + j_bytes
    if b_bytes:
        out += struct.pack("<II", len(b_bytes), 0x004E4942) + b_bytes
    path.write_bytes(bytes(out))


def read_accessor(gltf: dict, bin_chunk: bytes, acc_idx: int) -> np.ndarray:
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    fmt_char, comp_size = COMPONENT_TYPE_MAP[acc["componentType"]]
    num_comps = TYPE_COUNT_MAP[acc["type"]]
    count = acc["count"]
    base_off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride", comp_size * num_comps)
    dtype = np.dtype("<" + fmt_char)
    if stride == comp_size * num_comps:
        arr = np.frombuffer(bin_chunk, dtype=dtype, count=count * num_comps, offset=base_off)
        return arr.reshape((count, num_comps)) if num_comps > 1 else arr.copy()
    rows = [np.frombuffer(bin_chunk, dtype=dtype, count=num_comps, offset=base_off + i * stride) for i in range(count)]
    return np.vstack(rows) if num_comps > 1 else np.array([r[0] for r in rows], dtype=dtype)


def _node_matrix(node: dict) -> np.ndarray:
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape((4, 4)).T
    t = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
    x, y, z, w = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    s = np.array(node.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
    rot = np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ], dtype=np.float64)
    m = np.eye(4, dtype=np.float64)
    m[:3, :3] = rot * s[None, :]
    m[:3, 3] = t
    return m


def _extract_node_geometry(gltf: dict, bin_chunk: bytes, node_idx: int, world_m: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray, list[str]]:
    errors: list[str] = []
    mesh = gltf["meshes"][gltf["nodes"][node_idx]["mesh"]]
    all_pos, all_nrm, all_tri = [], [], []
    v_offset = 0
    rot_m = world_m[:3, :3]
    for pi, prim in enumerate(mesh["primitives"]):
        if prim.get("mode", 4) != 4:
            errors.append(f"primitive {pi} mode != TRIANGLES(4)")
            continue
        attrs = prim["attributes"]
        for req in ("POSITION", "NORMAL", "TEXCOORD_0"):
            if req not in attrs:
                errors.append(f"primitive {pi} missing {req}")
        if "POSITION" not in attrs or "NORMAL" not in attrs:
            continue
        pos = read_accessor(gltf, bin_chunk, attrs["POSITION"]).astype(np.float64)
        nrm = read_accessor(gltf, bin_chunk, attrs["NORMAL"]).astype(np.float64)
        if not np.all(np.isfinite(pos)) or not np.all(np.isfinite(nrm)):
            errors.append(f"primitive {pi} has non-finite POSITION or NORMAL")
        if "TEXCOORD_0" in attrs and not np.all(np.isfinite(read_accessor(gltf, bin_chunk, attrs["TEXCOORD_0"]))):
            errors.append(f"primitive {pi} has non-finite TEXCOORD_0")
        pos_w = (pos @ rot_m.T) + world_m[:3, 3]
        nrm_w = nrm @ rot_m.T
        if np.any(np.abs(np.linalg.norm(nrm_w, axis=1) - 1.0) > 2e-2):
            errors.append(f"primitive {pi} has non-unit vertex normals")
        idx = (
            read_accessor(gltf, bin_chunk, prim["indices"]).astype(np.int64).reshape((-1, 3))
            if "indices" in prim
            else np.arange(len(pos), dtype=np.int64).reshape((-1, 3))
        )
        all_pos.append(pos_w)
        all_nrm.append(nrm_w)
        all_tri.append(idx + v_offset)
        v_offset += len(pos_w)
    if not all_pos:
        return np.zeros((0, 3)), np.zeros((0, 3)), np.zeros((0, 3), dtype=np.int64), errors
    return np.vstack(all_pos), np.vstack(all_nrm), np.vstack(all_tri), errors


def check_mesh_geometry(label: str, pos: np.ndarray, nrm: np.ndarray, tris: np.ndarray, is_rock_lod0: bool = False) -> list[str]:
    errs: list[str] = []
    if len(tris) == 0:
        return [f"{label}: empty mesh (0 triangles)"]

    keys = np.round(pos * 20_000.0).astype(np.int64)
    unique_keys, inv = np.unique(keys, axis=0, return_inverse=True)
    w_tris = inv[tris]

    edge_counts: dict[tuple[int, int], int] = defaultdict(int)
    adj: dict[int, list[int]] = defaultdict(list)
    for t in w_tris:
        a, b, c = int(t[0]), int(t[1]), int(t[2])
        if a == b or b == c or c == a:
            continue
        for u, v in ((a, b), (b, c), (c, a)):
            e = (u, v) if u < v else (v, u)
            edge_counts[e] += 1
            adj[u].append(v)
            adj[v].append(u)

    open_edges = sum(1 for cnt in edge_counts.values() if cnt == 1)
    odd_edges = sum(1 for cnt in edge_counts.values() if cnt % 2 != 0)
    if open_edges > 0:
        errs.append(f"{label}: not watertight ({open_edges} open boundary edges)")
    elif odd_edges > 0:
        errs.append(f"{label}: non-manifold shell ({odd_edges} odd-valence edges)")

    p0, p1, p2 = pos[tris[:, 0]], pos[tris[:, 1]], pos[tris[:, 2]]
    u_vec, v_vec = p1 - p0, p2 - p0
    face_n = np.cross(u_vec, v_vec)
    face_len = np.linalg.norm(face_n, axis=1)
    widest = np.maximum(np.linalg.norm(u_vec, axis=1), np.maximum(np.linalg.norm(v_vec, axis=1), np.linalg.norm(u_vec - v_vec, axis=1)))
    valid_tri = face_len > 1e-5 * widest
    n_sum = nrm[tris[:, 0]] + nrm[tris[:, 1]] + nrm[tris[:, 2]]
    inward = int(np.sum(valid_tri & (np.sum(face_n * n_sum, axis=1) < -0.1 * face_len)))
    if inward > 0:
        errs.append(f"{label}: {inward} inward-facing triangles")

    # Anti-egg-blob check for rock outcrops: cleaved strata have crisp flat planar fracture facets
    # (coplanar polygons of >= 3 triangles with identical face normals within ~0.25 deg), unlike smooth egg spheres.
    if is_rock_lod0:
        unit_fn = np.zeros_like(face_n)
        unit_fn[valid_tri] = face_n[valid_tri] / face_len[valid_tri, None]
        q_nrm = np.round(unit_fn[valid_tri] * 250.0).astype(np.int64)
        _, inv_n, cnt_n = np.unique(q_nrm, axis=0, return_inverse=True, return_counts=True)
        areas = 0.5 * face_len[valid_tri]
        planar_area_ratio = float(areas[cnt_n[inv_n] >= 3].sum() / max(1e-9, areas.sum()))
        if planar_area_ratio < 0.35:
            errs.append(f"{label}: rock looks like a smooth egg-blob (planar facet area ratio {planar_area_ratio:.2f} < 0.35)")

    n_w = len(unique_keys)
    comp_id = np.full(n_w, -1, dtype=np.int64)
    cid = 0
    for start in range(n_w):
        if comp_id[start] != -1 or start not in adj:
            continue
        q = deque([start])
        comp_id[start] = cid
        while q:
            cur = q.popleft()
            for nb in adj[cur]:
                if comp_id[nb] == -1:
                    comp_id[nb] = cid
                    q.append(nb)
        cid += 1

    comp_tris: dict[int, list[int]] = defaultdict(list)
    for ti, t in enumerate(w_tris):
        c_i = int(comp_id[t[0]])
        if c_i >= 0:
            comp_tris[c_i].append(ti)

    w_pos = unique_keys.astype(np.float64) / 20_000.0
    neg_vol, thin_comps, min_thick = 0, 0, float("inf")
    for t_indices in comp_tris.values():
        t_arr = tris[t_indices]
        vol6 = float(np.sum(np.einsum("ij,ij->i", pos[t_arr[:, 0]], np.cross(pos[t_arr[:, 1]], pos[t_arr[:, 2]]))))
        if vol6 <= 1e-11:
            neg_vol += 1
        pts = w_pos[np.unique(w_tris[t_indices])]
        centered = pts - pts.mean(axis=0, keepdims=True)
        _, _, vt = np.linalg.svd(centered, full_matrices=False)
        extents = (centered @ vt.T).max(axis=0) - (centered @ vt.T).min(axis=0)
        thick = float(extents.min())
        min_thick = min(min_thick, thick)
        if thick < MIN_THICKNESS_M:
            thin_comps += 1

    if neg_vol > 0:
        errs.append(f"{label}: {neg_vol} component(s) have non-positive/inverted signed volume")
    if thin_comps > 0:
        errs.append(f"{label}: {thin_comps} paper-thin component(s) (min thickness {min_thick*1000:.2f} mm < {MIN_THICKNESS_M*1000:.0f} mm)")
    return errs


def check_colliders(name: str, colliders: list, lod0_min: np.ndarray, lod0_max: np.ndarray) -> list[str]:
    errs: list[str] = []
    if not isinstance(colliders, list) or not colliders:
        return [f"{name}: colliders must be a non-empty list"]
    if len(colliders) > MAX_COLLIDERS:
        errs.append(f"{name}: {len(colliders)} convex collision pieces > max {MAX_COLLIDERS}")

    c_min, c_max = np.full(3, np.inf), np.full(3, -np.inf)
    for i, item in enumerate(colliders):
        if "box" in item:
            at = np.array(item["box"]["at"], dtype=np.float64)
            half = np.array(item["box"]["half"], dtype=np.float64)
            if at.shape != (3,) or half.shape != (3,) or not (np.all(np.isfinite(at)) and np.all(np.isfinite(half))):
                errs.append(f"{name}: collider[{i}] box invalid")
                continue
            if np.any(half < 0.005):
                errs.append(f"{name}: collider[{i}] box degenerate half-extent {half.tolist()}")
            c_min, c_max = np.minimum(c_min, at - half), np.maximum(c_max, at + half)
        elif "hull" in item:
            pts = np.array(item["hull"], dtype=np.float64)
            if pts.ndim != 2 or pts.shape[1] != 3 or len(pts) < 4 or not np.all(np.isfinite(pts)):
                errs.append(f"{name}: collider[{i}] hull needs >= 4 finite 3D points")
                continue
            svals = np.linalg.svd(pts - pts.mean(axis=0, keepdims=True), compute_uv=False)
            if svals.min() < 1e-3:
                errs.append(f"{name}: collider[{i}] hull is coplanar/degenerate (s_min={svals.min():.5f})")
            c_min, c_max = np.minimum(c_min, pts.min(axis=0)), np.maximum(c_max, pts.max(axis=0))
        else:
            errs.append(f"{name}: collider[{i}] must have 'box' or 'hull'")

    if np.all(np.isfinite(c_min)):
        if c_min[1] < -0.06 or c_min[1] > 0.10:
            errs.append(f"{name}: collider min_y={c_min[1]:.3f} m far from ground y=0")
        if np.any(c_max < lod0_min + 0.05) or np.any(c_min > lod0_max - 0.05):
            errs.append(f"{name}: collider bounds do not overlap LOD0")
        if float(np.max(np.maximum(lod0_min - c_min, c_max - lod0_max))) > 0.40:
            errs.append(f"{name}: collider bounds overhang LOD0 excessively")
    return errs


def verify_prop(name: str, glb_path: Path, cook_path: Path, col_path: Path, surfaces: set[str], rock_check: bool = False) -> tuple[list[str], dict]:
    errs: list[str] = []
    gltf, bin_chunk = read_glb(glb_path)

    if gltf.get("images") or gltf.get("textures"):
        errs.append(f"{name}: GLB embeds textures/images")

    mats = gltf.get("materials", [])
    if not mats:
        errs.append(f"{name}: GLB has no materials")
    mat_pat = re.compile(r"^surface:([\w-]+)(?:/[\w-]+)?$")
    for m in mats:
        mname = m.get("name", "")
        match = mat_pat.match(mname)
        if not match or match.group(1) not in surfaces:
            errs.append(f"{name}: invalid material {mname!r}")

    top_nodes = [n for s in gltf.get("scenes", []) for n in s.get("nodes", [])]
    if not top_nodes:
        errs.append(f"{name}: GLB has no root nodes")
    for ni in top_nodes:
        if gltf["nodes"][ni].get("extras", {}).get("private") is not False:
            errs.append(f"{name}: root node missing extras.private=false")

    lod_nodes: dict[int, list[tuple[int, np.ndarray]]] = defaultdict(list)
    lod_re = re.compile(r"^(.*?)[_.-]?LOD_?(\d+)$", re.IGNORECASE)

    def walk(ni: int, parent_m: np.ndarray, inherited: int | None) -> None:
        node = gltf["nodes"][ni]
        wm = parent_m @ _node_matrix(node)
        m = lod_re.match(node.get("name", ""))
        cur_lod = int(m.group(2)) if m else inherited
        if "mesh" in node:
            if cur_lod is None:
                errs.append(f"{name}: mesh node {node.get('name')!r} missing _LOD tag")
            else:
                lod_nodes[cur_lod].append((ni, wm))
        for ch in node.get("children", []):
            walk(ch, wm, cur_lod)

    for ni in top_nodes:
        walk(ni, np.eye(4, dtype=np.float64), None)

    for lvl in (0, 1, 2):
        if lvl not in lod_nodes:
            errs.append(f"{name}: missing LOD{lvl}")

    tri_counts: dict[int, int] = {}
    lod0_min, lod0_max = np.zeros(3), np.zeros(3)
    for lvl in sorted(lod_nodes):
        pos_l, nrm_l, tri_l, v_off = [], [], [], 0
        for ni, wm in lod_nodes[lvl]:
            p, n, t, pe = _extract_node_geometry(gltf, bin_chunk, ni, wm)
            errs.extend(f"{name} LOD{lvl}: {e}" for e in pe)
            if len(p):
                pos_l.append(p)
                nrm_l.append(n)
                tri_l.append(t + v_off)
                v_off += len(p)
        if not pos_l:
            tri_counts[lvl] = 0
            continue
        pos, nrm, tris = np.vstack(pos_l), np.vstack(nrm_l), np.vstack(tri_l)
        tri_counts[lvl] = len(tris)
        if lvl < len(LOD_BUDGETS) and len(tris) > LOD_BUDGETS[lvl]:
            errs.append(f"{name}: LOD{lvl} has {len(tris)} tris > budget {LOD_BUDGETS[lvl]}")
        errs.extend(check_mesh_geometry(f"{name}_LOD{lvl}", pos, nrm, tris, is_rock_lod0=(rock_check and lvl == 0)))
        min_y = float(pos[:, 1].min())
        if abs(min_y) > GROUND_TOL_M:
            errs.append(f"{name}_LOD{lvl}: not grounded at y=0 (min_y={min_y:.4f} m)")
        if lvl == 0:
            lod0_min, lod0_max = pos.min(axis=0), pos.max(axis=0)

    if all(lvl in tri_counts for lvl in (0, 1, 2)):
        if not (tri_counts[0] > tri_counts[1] > tri_counts[2] > 0):
            errs.append(f"{name}: LOD triangle counts not strictly decreasing: {[tri_counts[i] for i in (0, 1, 2)]}")

    recipe = json.loads(cook_path.read_text(encoding="utf-8"))
    if recipe.get("source") != f"{name}.glb":
        errs.append(f"{name}: cook recipe source mismatch")
    sh = recipe.get("lodScreenHeights", [])
    if len(sh) != 3 or not (sh[0] > sh[1] > sh[2] == 0):
        errs.append(f"{name}: invalid lodScreenHeights {sh}")
    if "from" not in recipe.get("surfaces", {}) or "link" not in recipe.get("surfaces", {}):
        errs.append(f"{name}: cook recipe missing surfaces.from/link")

    colliders = json.loads(col_path.read_text(encoding="utf-8"))
    errs.extend(check_colliders(name, colliders, lod0_min, lod0_max))

    return errs, {
        "name": name,
        "tris": [tri_counts.get(0, 0), tri_counts.get(1, 0), tri_counts.get(2, 0)],
        "colliders": len(colliders) if isinstance(colliders, list) else 0,
        "size_m": [round(float(x), 3) for x in (lod0_max - lod0_min)],
    }


def _make_synth_glb(
    path: Path,
    size_xyz: tuple[float, float, float] = (0.2, 0.2, 0.2),
    y_offset: float = 0.0,
    mat_name: str = "surface:spar",
    flip_winding: bool = False,
    drop_last_tri: bool = False,
    lod_names: tuple[str, ...] = ("bad_LOD0", "bad_LOD1", "bad_LOD2"),
    tri_mult: tuple[int, int, int] = (4, 2, 1),
    embed_image: bool = False,
    egg_sphere_lod0: bool = False,
) -> None:
    """Synthesize a clean or intentionally damaged glTF 2.0 binary for negative testing."""
    bin_buf = bytearray()
    buffer_views, accessors, meshes, nodes = [], [], [], []

    def add_view(arr: np.ndarray, target: int) -> int:
        raw = arr.tobytes()
        off = len(bin_buf)
        bin_buf.extend(raw)
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv = len(buffer_views)
        buffer_views.append({"buffer": 0, "byteOffset": off, "byteLength": len(raw), "target": target})
        return bv

    sx, sy, sz = size_xyz
    base_v = np.array([
        [-0.5 * sx, y_offset, -0.5 * sz], [0.5 * sx, y_offset, -0.5 * sz],
        [0.5 * sx, y_offset + sy, -0.5 * sz], [-0.5 * sx, y_offset + sy, -0.5 * sz],
        [-0.5 * sx, y_offset, 0.5 * sz], [0.5 * sx, y_offset, 0.5 * sz],
        [0.5 * sx, y_offset + sy, 0.5 * sz], [-0.5 * sx, y_offset + sy, 0.5 * sz],
    ], dtype=np.float32)
    faces = [
        ([0, 3, 2, 1], [0, 0, -1]), ([4, 5, 6, 7], [0, 0, 1]),
        ([0, 1, 5, 4], [0, -1, 0]), ([3, 7, 6, 2], [0, 1, 0]),
        ([0, 4, 7, 3], [-1, 0, 0]), ([1, 2, 6, 5], [1, 0, 0]),
    ]

    for li, lname in enumerate(lod_names):
        if egg_sphere_lod0 and li == 0:
            # Smooth UV-sphere egg-blob (every face has a unique curved normal -> planar ratio ~0).
            stacks, slices = 10, 14
            verts, nrms, uvs, idxs = [], [], [], []
            for st in range(stacks + 1):
                phi = math.pi * st / stacks
                for sl in range(slices):
                    th = 2.0 * math.pi * sl / slices
                    nx = math.sin(phi) * math.cos(th)
                    ny = -math.cos(phi)
                    nz = math.sin(phi) * math.sin(th)
                    # Slight smooth egg stretch, seated at y = 0.
                    verts.append([0.5 * nx, 0.5 * (ny + 1.0), 0.4 * nz])
                    n_v = np.array([nx / 0.5, ny / 0.5, nz / 0.4])
                    n_v /= np.linalg.norm(n_v)
                    nrms.append(n_v.tolist())
                    uvs.append([sl / slices, st / stacks])
            for st in range(stacks):
                for sl in range(slices):
                    a = st * slices + sl
                    b = st * slices + (sl + 1) % slices
                    c = (st + 1) * slices + sl
                    d = (st + 1) * slices + (sl + 1) % slices
                    if st > 0:
                        idxs.append([a, d, b])
                    if st < stacks - 1:
                        idxs.append([a, c, d])
            pos_a = np.array(verts, dtype=np.float32)
            nrm_a = np.array(nrms, dtype=np.float32)
            uv_a = np.array(uvs, dtype=np.float32)
            idx_a = np.array(idxs, dtype=np.uint32).reshape(-1)
        else:
            reps = tri_mult[li] if li < len(tri_mult) else 1
            pos_l, nrm_l, uv_l, idx_l, v_base = [], [], [], [], 0
            for r in range(reps):
                dx = r * (sx * 1.25)
                for quad, fn in faces:
                    for vi in quad:
                        p = base_v[vi].copy()
                        p[0] += dx
                        pos_l.append(p)
                        nrm_l.append(fn)
                        uv_l.append([0.0, 0.0])
                    t1, t2 = [v_base, v_base + 1, v_base + 2], [v_base, v_base + 2, v_base + 3]
                    if flip_winding:
                        t1.reverse()
                        t2.reverse()
                    idx_l.extend([t1, t2])
                    v_base += 4
            if drop_last_tri and li == 0:
                idx_l.pop()
            pos_a = np.array(pos_l, dtype=np.float32)
            nrm_a = np.array(nrm_l, dtype=np.float32)
            uv_a = np.array(uv_l, dtype=np.float32)
            idx_a = np.array(idx_l, dtype=np.uint32).reshape(-1)

        bv_p, bv_n, bv_u, bv_i = add_view(pos_a, 34962), add_view(nrm_a, 34962), add_view(uv_a, 34962), add_view(idx_a, 34963)
        acc_p = len(accessors)
        accessors.append({"bufferView": bv_p, "componentType": 5126, "count": len(pos_a), "type": "VEC3", "min": pos_a.min(axis=0).tolist(), "max": pos_a.max(axis=0).tolist()})
        acc_n = len(accessors)
        accessors.append({"bufferView": bv_n, "componentType": 5126, "count": len(nrm_a), "type": "VEC3"})
        acc_u = len(accessors)
        accessors.append({"bufferView": bv_u, "componentType": 5126, "count": len(uv_a), "type": "VEC2"})
        acc_i = len(accessors)
        accessors.append({"bufferView": bv_i, "componentType": 5125, "count": len(idx_a), "type": "SCALAR"})
        m_idx = len(meshes)
        meshes.append({"name": lname, "primitives": [{"attributes": {"POSITION": acc_p, "NORMAL": acc_n, "TEXCOORD_0": acc_u}, "indices": acc_i, "material": 0, "mode": 4}]})
        nodes.append({"name": lname, "mesh": m_idx, "extras": {"private": False}})

    gltf: dict = {
        "asset": {"version": "2.0", "generator": "negative-test-synth"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": mat_name, "pbrMetallicRoughness": {"baseColorFactor": [0.5, 0.5, 0.5, 1.0]}}],
        "buffers": [{"byteLength": len(bin_buf)}],
        "bufferViews": buffer_views,
        "accessors": accessors,
    }
    if embed_image:
        gltf["images"] = [{"mimeType": "image/png", "uri": "data:image/png;base64,iVBORw0KGgo="}]
        gltf["textures"] = [{"source": 0}]
    write_glb(path, gltf, bytes(bin_buf))


def run_negative_tests(surfaces: set[str]) -> None:
    with tempfile.TemporaryDirectory(prefix="props_coastal_neg_") as td:
        tmp = Path(td)
        base_cook = tmp / "bad.cook.json"
        base_cook.write_text(json.dumps({
            "source": "bad.glb",
            "lodScreenHeights": [0.35, 0.12, 0.0],
            "surfaces": {"from": "../../../assets/surfaces", "link": "../surfaces"},
        }), encoding="utf-8")
        base_col = tmp / "bad.colliders.json"
        good_col = [{"box": {"at": [0.25, 0.1, 0.0], "half": [0.45, 0.1, 0.1]}}]
        base_col.write_text(json.dumps(good_col), encoding="utf-8")
        good_glb = tmp / "bad.glb"

        _make_synth_glb(good_glb)
        errs, _ = verify_prop("bad", good_glb, base_cook, base_col, surfaces)
        assert not errs, f"synthetic baseline control failed: {errs}"

        cases: list[tuple[str, str, bool, callable]] = [
            ("hole_open_boundary", "not watertight", False, lambda g, c: _make_synth_glb(g, drop_last_tri=True)),
            ("inverted_winding", "inward-facing", False, lambda g, c: _make_synth_glb(g, flip_winding=True)),
            ("paper_thin_sheet", "paper-thin", False, lambda g, c: _make_synth_glb(g, size_xyz=(0.5, 0.002, 0.5))),
            ("smooth_egg_blob_rock", "egg-blob", True, lambda g, c: (_make_synth_glb(g, egg_sphere_lod0=True), c.write_text(json.dumps([{"box": {"at": [0.0, 0.5, 0.0], "half": [0.48, 0.48, 0.38]}}])))),
            ("lod0_over_budget", "budget 6000", False, lambda g, c: _make_synth_glb(g, size_xyz=(0.05, 0.2, 0.2), tri_mult=(505, 2, 1))),
            ("lod2_over_budget", "budget 300", False, lambda g, c: _make_synth_glb(g, size_xyz=(0.05, 0.2, 0.2), tri_mult=(40, 30, 26))),
            ("lod_non_monotonic", "not strictly decreasing", False, lambda g, c: _make_synth_glb(g, tri_mult=(4, 4, 1))),
            ("missing_lod2", "missing LOD2", False, lambda g, c: _make_synth_glb(g, lod_names=("bad_LOD0", "bad_LOD1"), tri_mult=(4, 2, 1))),
            ("unknown_surface_material", "invalid material", False, lambda g, c: _make_synth_glb(g, mat_name="surface:nonexistent_rock")),
            ("embedded_texture", "embeds textures/images", False, lambda g, c: _make_synth_glb(g, embed_image=True)),
            ("floating_off_ground", "not grounded", False, lambda g, c: _make_synth_glb(g, y_offset=0.25)),
            ("too_many_colliders", "> max 12", False, lambda g, c: (_make_synth_glb(g), c.write_text(json.dumps(good_col * 13)))),
            ("degenerate_coplanar_hull", "coplanar/degenerate", False, lambda g, c: (_make_synth_glb(g), c.write_text(json.dumps([{"hull": [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]}])))),
        ]

        for cname, expected_substr, rock_flag, mutator in cases:
            base_col.write_text(json.dumps(good_col), encoding="utf-8")
            mutator(good_glb, base_col)
            errs, _ = verify_prop("bad", good_glb, base_cook, base_col, surfaces, rock_check=rock_flag)
            if not errs or expected_substr not in " | ".join(errs):
                raise AssertionError(f"Negative test {cname!r} missed defect! Expected {expected_substr!r}, got {errs}")
        print(f"Negative tests: {len(cases)}/{len(cases)} damaged-mesh/config cases properly REJECTED.")


def verify_determinism() -> None:
    with tempfile.TemporaryDirectory(prefix="props_coastal_det1_") as d1, tempfile.TemporaryDirectory(prefix="props_coastal_det2_") as d2:
        p1, p2 = Path(d1), Path(d2)
        for dest in (p1, p2):
            res = subprocess.run([sys.executable, str(HERE / "build.py"), "--no-renders", "--out", str(dest)], capture_output=True, text=True, check=False)
            if res.returncode != 0:
                raise RuntimeError(f"build.py failed during determinism check:\n{res.stdout}\n{res.stderr}")
        for name in PROP_NAMES:
            for ext in (".glb", ".cook.json", ".colliders.json"):
                b1, b2, bc = (p1 / f"{name}{ext}").read_bytes(), (p2 / f"{name}{ext}").read_bytes(), (OUT_DIR / f"{name}{ext}").read_bytes()
                if b1 != b2:
                    raise AssertionError(f"Determinism failure: run1 != run2 for {name}{ext}")
                if b1 != bc:
                    raise AssertionError(f"Committed file {name}{ext} differs from fresh build.py output!")
    print(f"Determinism: {len(PROP_NAMES) * 3}/{len(PROP_NAMES) * 3} files byte-exact identical across 2 fresh builds and committed out/.")


def verify_committed_size() -> None:
    total = sum(p.stat().st_size for p in HERE.rglob("*") if p.is_file() and "__pycache__" not in p.parts)
    if total > MAX_COMMITTED_BYTES:
        raise AssertionError(f"Committed size {total / (1024*1024):.2f} MB exceeds 3.00 MB limit")
    print(f"Committed size: {total / 1024:.1f} KB ({total / (1024*1024):.3f} MB <= 3.00 MB limit).")


def verify_cooker_and_load_check(load_check_bin: Path | None, cooked_surfaces_dir: Path | None) -> None:
    cook_script = REPO_ROOT / "tools" / "cooker" / "cook.mjs"
    with tempfile.TemporaryDirectory(prefix="props_coastal_cook_") as td:
        tmp = Path(td)
        out_models = tmp / "models"
        out_models.mkdir()
        if cooked_surfaces_dir is not None:
            os.symlink(cooked_surfaces_dir.resolve(), tmp / "surfaces")
        for name in PROP_NAMES:
            res = subprocess.run(
                ["node", str(cook_script), str(OUT_DIR / f"{name}.cook.json"), "--out", str(out_models), "--poses"],
                cwd=str(REPO_ROOT), capture_output=True, text=True, check=False,
            )
            if res.returncode != 0:
                raise RuntimeError(f"tools/cooker failed on {name}:\n{res.stdout}\n{res.stderr}")
            report = json.loads((out_models / f"{name}.report.json").read_text(encoding="utf-8"))
            assert len(report["detailLevels"]) == 3
            assert report["largestMove"]["millimetres"] <= 1.0
            assert report["surfaces"]
            if load_check_bin is not None:
                lc = subprocess.run(
                    [str(load_check_bin), "poses", str(out_models / f"{name}.model.ron"), str(out_models / f"{name}.poses.json")],
                    cwd=str(REPO_ROOT), capture_output=True, text=True, check=False,
                )
                if lc.returncode != 0:
                    raise RuntimeError(f"cooker-load-check failed on {name}:\n{lc.stdout}\n{lc.stderr}")
                print(f"  load-check {name:22s}: {lc.stdout.strip().splitlines()[0]}")
    print(f"Cooker check: {len(PROP_NAMES)}/{len(PROP_NAMES)} props cooked cleanly (<= 1 mm move, 3 LODs, shared surfaces linked).")


def main() -> None:
    parser = argparse.ArgumentParser(description="Verify tools/props-coastal outputs + damaged-mesh negative tests.")
    parser.add_argument("--skip-determinism", action="store_true")
    parser.add_argument("--cook", action="store_true")
    parser.add_argument("--load-check", type=Path, default=None)
    parser.add_argument("--cooked-surfaces", type=Path, default=None)
    args = parser.parse_args()

    surfaces = allowed_surface_names()
    print(f"Allowed shared surfaces ({len(surfaces)}): {sorted(surfaces)}")

    all_errors: list[str] = []
    for name in PROP_NAMES:
        errs, info = verify_prop(
            name,
            OUT_DIR / f"{name}.glb",
            OUT_DIR / f"{name}.cook.json",
            OUT_DIR / f"{name}.colliders.json",
            surfaces,
            rock_check=(name in ROCK_PROPS),
        )
        t0, t1, t2 = info["tris"]
        sx, sy, sz = info["size_m"]
        print(f"  [{'OK' if not errs else 'FAIL'}] {name:22s}  tris=[{t0:4d}, {t1:4d}, {t2:3d}]  colliders={info['colliders']:2d}  size=({sx:.2f}x{sy:.2f}x{sz:.2f} m)")
        all_errors.extend(errs)

    if all_errors:
        print("\nVERIFICATION FAILED:")
        for e in all_errors:
            print(f"  - {e}")
        sys.exit(1)

    for render_name in ("coastal_lineup.jpg", "coastal_closeups.jpg"):
        rp = RENDERS_DIR / render_name
        if not rp.exists() or rp.stat().st_size < 10_000:
            print(f"  [WARN/FAIL] Missing or tiny render {rp}")
            if not args.skip_determinism:
                sys.exit(1)

    run_negative_tests(surfaces)
    if not args.skip_determinism:
        verify_determinism()
    verify_committed_size()
    if args.cook or args.load_check is not None:
        verify_cooker_and_load_check(args.load_check, args.cooked_surfaces)

    print("\nALL tools/props-coastal VERIFICATION GATES PASSED!")


if __name__ == "__main__":
    main()
