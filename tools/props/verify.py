#!/usr/bin/env python3
"""Unified automated verification suite for all maritime & harbor prop batches (`tools/props/`).

Checks across every installed batch (`deck`, `quay`, `ship`, `interior`, `harbor`, plus pluggable `gun_crew`/`land`):
1. All cooked artifacts exist in `tools/props/out/` (.glb, .astc.glb, .model.ron, .report.json)
   and `tools/props/recipes/` (.cook.json, .solids.json).
2. Zero embedded images/textures; every material is a valid `surface:<name>[/<variant>]`
   linked to `../surfaces/<name>_{color,normal,orm}.{bc7,astc}.ktx2` with `extras.surface`.
3. Every root node carries `extras.private === false` (public asset).
4. Finite POSITION, NORMAL, TEXCOORD_0, TEXCOORD_1 attributes, watertight closed shells
   (0 boundary edges, 0 non-manifold edges, positive volume), zero inward-facing triangles,
   non-paper-thin (>= 4 mm span), and rounded light-catching edges on LOD0 (<= 15% sharp >=85 deg).
5. Grounded origin check: `|min_y| <= 5 mm` for standing props (`|max_y| <= 5 mm` for hanging blocks,
   `min_y < 0 < max_y` for pinrail-seated `belaying_pin`).
6. Exact 3 LOD levels (`_LOD0`, `_LOD1`, `_LOD2`) with matching materials and triangle budgets
   (<= 6000, <= 1500, <= 300), monotonically non-increasing (`LOD0 >= LOD1 >= LOD2`).
7. Convex collision solids (`1 <= count <= 12`, non-flat >= 4 mm per axis) baked into `.model.ron`
   as `colliders: Compound(...)`.
8. Cooker reports show 0 mm vertex move, 0 warnings, 0 embedded textures, 3 detail levels, and
   matching collision shape count.
9. Preview sheets (`renders/<batch>_lineup.jpg`, `renders/<batch>_closeups.jpg`) exist and are > 10 KB.
10. Reports per-batch and total committed bytes under `tools/props/` (<= 3.0 MB average per batch).
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import hashlib
import json
import math
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
OUT_DIR = HERE / "out"
RECIPES_DIR = HERE / "recipes"
RENDERS_DIR = HERE / "renders"

if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from registry import COLLAR_ORIGIN_PROPS, HANGING_ORIGIN_PROPS, discover_batch_orders  # noqa: E402

LOD_LIMITS = {0: 6000, 1: 1500, 2: 300}
MAX_HULLS = 12
MAX_BYTES_PER_BATCH = 3_000_000
MAX_SINGLE_BATCH_BYTES = 3_600_000
MIN_THICKNESS_M = 0.004
MAX_SHARP_EDGE_RATIO = 0.15
ORIGIN_TOL_M = 0.005


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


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


def verify_glb(
    path: Path,
    expected_fmt: str,
    valid_surfaces: set[str],
    prop_name: str | None = None,
) -> dict[int, int]:
    j, buf = parse_glb(path)
    assert j.get("asset", {}).get("generator") == "Game-engine tools/cooker", f"{path.name}: not cooked by tools/cooker"

    scenes = j.get("scenes", [])
    assert scenes, f"{path.name}: no scenes"
    for root_idx in scenes[0].get("nodes", []):
        node = j["nodes"][root_idx]
        assert node.get("extras", {}).get("private") is False, f"{path.name}: root node {node.get('name')} missing private:false"

    images = j.get("images", [])
    assert images, f"{path.name}: expected linked surface images"
    for img in images:
        assert "bufferView" not in img, f"{path.name}: embedded texture forbidden ({img})"
        uri = img.get("uri", "")
        assert uri.startswith("../surfaces/") and uri.endswith(f".{expected_fmt}.ktx2"), (
            f"{path.name}: unexpected image URI {uri}"
        )
        assert img.get("mimeType") == "image/ktx2", f"{path.name}: unexpected mimeType {img}"

    for mat in j.get("materials", []):
        mname = mat.get("name", "")
        assert mname.startswith("surface:"), f"{path.name}: material '{mname}' must start with 'surface:'"
        base = mname.split(":", 1)[1].split("/", 1)[0]
        assert base in valid_surfaces, f"{path.name}: unknown surface '{base}'"
        assert "surface" in mat.get("extras", {}), f"{path.name}: material '{mname}' missing extras.surface"

    lod_tris = {0: 0, 1: 0, 2: 0}
    lod_mats: dict[int, set[str]] = {0: set(), 1: set(), 2: set()}
    lod0_sharp_edges = 0
    lod0_total_edges = 0
    lod0_min_y = 1e9
    lod0_max_y = -1e9

    for mesh in j.get("meshes", []):
        mname = mesh["name"]
        assert mname[-5:-1] == "_LOD" and mname[-1] in "012", f"{path.name}: unexpected mesh name {mname}"
        lod = int(mname[-1])
        for prim in mesh["primitives"]:
            attrs = prim["attributes"]
            for req in ("POSITION", "NORMAL", "TEXCOORD_0", "TEXCOORD_1"):
                assert req in attrs, f"{path.name}:{mname} missing {req}"
            pos = read_accessor(j, buf, attrs["POSITION"])
            nrm = read_accessor(j, buf, attrs["NORMAL"])
            uv0 = read_accessor(j, buf, attrs["TEXCOORD_0"])
            uv1 = read_accessor(j, buf, attrs["TEXCOORD_1"])
            idx = read_accessor(j, buf, prim["indices"])

            for arr_name, arr in (("POSITION", pos), ("NORMAL", nrm), ("TEXCOORD_0", uv0), ("TEXCOORD_1", uv1)):
                for vec in arr:
                    if not all(math.isfinite(x) for x in vec):
                        raise AssertionError(f"{path.name}:{mname} non-finite {arr_name}")

            xs = [p[0] for p in pos]
            ys = [p[1] for p in pos]
            zs = [p[2] for p in pos]
            min_span = min(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))
            assert min_span >= MIN_THICKNESS_M, (
                f"{path.name}:{mname} is paper-thin (min span {min_span:.5f} m < {MIN_THICKNESS_M} m)"
            )
            if lod == 0:
                lod0_min_y = min(lod0_min_y, min(ys))
                lod0_max_y = max(lod0_max_y, max(ys))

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
                if qa != qb and qb != qc and qc != qa:
                    fn = (face[0] / fmag, face[1] / fmag, face[2] / fmag) if fmag > 1e-12 else (0.0, 0.0, 0.0)
                    for e0, e1 in ((qa, qb), (qb, qc), (qc, qa)):
                        edge_faces[(min(e0, e1), max(e0, e1))].append(fn)

            assert inward == 0, f"{path.name}:{mname} has {inward} inward-facing triangles"

            boundary = sum(1 for fns in edge_faces.values() if len(fns) == 1)
            non_manifold = sum(1 for fns in edge_faces.values() if len(fns) > 2)
            assert boundary == 0, f"{path.name}:{mname} has {boundary} boundary edge(s) (hole in closed shape)"
            assert non_manifold == 0, f"{path.name}:{mname} has {non_manifold} non-manifold edge(s)"
            assert vol6 / 6.0 > 1e-10, f"{path.name}:{mname} has non-positive volume ({vol6 / 6.0:.3e})"

            if lod == 0:
                for fns in edge_faces.values():
                    if len(fns) == 2:
                        lod0_total_edges += 1
                        d = max(-1.0, min(1.0, fns[0][0] * fns[1][0] + fns[0][1] * fns[1][1] + fns[0][2] * fns[1][2]))
                        if math.degrees(math.acos(d)) >= 85.0:
                            lod0_sharp_edges += 1

            lod_tris[lod] += len(idx) // 3
            mat_name = j["materials"][prim["material"]]["name"]
            lod_mats[lod].add(mat_name)

    assert lod_mats[0] == lod_mats[1] == lod_mats[2], f"{path.name}: LOD material mismatch {lod_mats}"
    for lod, lim in LOD_LIMITS.items():
        assert 0 < lod_tris[lod] <= lim, f"{path.name}: LOD{lod} tris={lod_tris[lod]} out of (0, {lim}]"
    assert lod_tris[0] >= lod_tris[1] >= lod_tris[2], f"{path.name}: non-monotonic LOD tris {lod_tris}"

    if lod0_total_edges > 0:
        sharp_ratio = lod0_sharp_edges / lod0_total_edges
        assert sharp_ratio <= MAX_SHARP_EDGE_RATIO, (
            f"{path.name}: LOD0 has {sharp_ratio:.1%} sharp >=85 deg edges (unrounded edges; limit {MAX_SHARP_EDGE_RATIO:.0%})"
        )

    pname = prop_name or path.name.replace(".astc.glb", "").replace(".glb", "")
    if pname in HANGING_ORIGIN_PROPS:
        assert abs(lod0_max_y) <= ORIGIN_TOL_M and lod0_min_y < -0.05, (
            f"{path.name}: hanging prop origin should be at top hook (max_y={lod0_max_y:.4f}, min_y={lod0_min_y:.4f})"
        )
    elif pname in COLLAR_ORIGIN_PROPS:
        assert lod0_min_y < -0.05 and lod0_max_y > 0.05, (
            f"{path.name}: collar-seated prop origin should straddle y=0 (y=[{lod0_min_y:.4f}, {lod0_max_y:.4f}])"
        )
    else:
        assert abs(lod0_min_y) <= ORIGIN_TOL_M, (
            f"{path.name}: standing prop not grounded at min_y=0 (min_y={lod0_min_y:.4f} m, tol={ORIGIN_TOL_M} m)"
        )

    return lod_tris


def verify_solids(path: Path) -> int:
    solids = json.loads(path.read_text(encoding="utf-8"))
    assert isinstance(solids, list) and 1 <= len(solids) <= MAX_HULLS, (
        f"{path.name}: expected 1..{MAX_HULLS} collision pieces, got {len(solids)}"
    )
    for i, s in enumerate(solids):
        if "box" in s:
            hx, hy, hz = s["box"]["half"]
            assert min(hx, hy, hz) >= 0.002, f"{path.name}[{i}]: box too thin {s['box']['half']}"
        elif "hull" in s:
            pts = s["hull"]
            assert len(pts) >= 4, f"{path.name}[{i}]: hull < 4 pts"
            for axis in range(3):
                span = max(p[axis] for p in pts) - min(p[axis] for p in pts)
                assert span >= 0.004, f"{path.name}[{i}]: hull flat on axis {axis} ({span})"
        else:
            raise AssertionError(f"{path.name}[{i}]: unknown solid shape")
    return len(solids)


def verify_report(path: Path, prop_name: str, expected_hulls: int | None = None) -> dict:
    report = json.loads(path.read_text(encoding="utf-8"))
    assert report["largestMove"]["millimetres"] == 0, f"{prop_name}: vertex move {report['largestMove']}"
    assert report["warnings"] == [], f"{prop_name}: cooker warnings {report['warnings']}"
    assert report["textures"] == [], f"{prop_name}: unexpected embedded textures in report"
    assert len(report["detailLevels"]) == 3, f"{prop_name}: expected 3 detailLevels"
    if expected_hulls is not None:
        assert report.get("collisionShapes") == expected_hulls, (
            f"{prop_name}: report collisionShapes={report.get('collisionShapes')} != {expected_hulls}"
        )
    return report


def verify_manifest(path: Path, prop_name: str) -> str:
    ron_text = path.read_text(encoding="utf-8")
    assert f'gltf_path: "{prop_name}.glb"' in ron_text, f"{prop_name}.model.ron missing gltf_path"
    assert f'gltf_path_astc: "{prop_name}.astc.glb"' in ron_text, f"{prop_name}.model.ron missing gltf_path_astc"
    assert "colliders: Compound(parts:" in ron_text, f"{prop_name}.model.ron missing baked Compound colliders"
    return ron_text


def verify_committed_size(root: Path, max_bytes: int) -> int:
    total_bytes = 0
    for p in root.rglob("*"):
        if "__pycache__" in p.parts:
            continue
        if p.is_file():
            total_bytes += p.stat().st_size
    assert total_bytes <= max_bytes, (
        f"Committed size {total_bytes:,} bytes exceeds {max_bytes:,} byte ({max_bytes/1e6:.2f} MB) budget"
    )
    return total_bytes


def verify_determinism_pair(path_a: Path, path_b: Path, label: str = "") -> str:
    ha = sha256_file(path_a)
    hb = sha256_file(path_b)
    assert ha == hb, f"Determinism mismatch{f' ({label})' if label else ''}: {ha} != {hb}"
    return ha


def verify_batches(
    selected_batches: list[str] | None = None,
    check_renders: bool = True,
    load_check_bin: Path | None = None,
    poses_dir: Path | None = None,
) -> dict:
    registry = discover_batch_orders()
    valid_surfaces = {p.name.replace(".surface.json", "") for p in SURFACES_DIR.glob("*.surface.json")}
    assert valid_surfaces, f"No shared surfaces found in {SURFACES_DIR}"

    batches = selected_batches if selected_batches is not None else list(registry.keys())
    total_props = 0
    batch_bytes: dict[str, int] = {}

    for batch in batches:
        order = registry[batch]
        b_out_bytes = 0
        for name in order:
            bc7 = OUT_DIR / f"{name}.glb"
            astc = OUT_DIR / f"{name}.astc.glb"
            ron = OUT_DIR / f"{name}.model.ron"
            rep = OUT_DIR / f"{name}.report.json"
            recipe = RECIPES_DIR / f"{name}.cook.json"
            solids = RECIPES_DIR / f"{name}.solids.json"

            for p in (bc7, astc, ron, rep, recipe, solids):
                assert p.exists(), f"Missing required artifact: {p}"
                b_out_bytes += p.stat().st_size

            tris_bc7 = verify_glb(bc7, "bc7", valid_surfaces, prop_name=name)
            tris_astc = verify_glb(astc, "astc", valid_surfaces, prop_name=name)
            assert tris_bc7 == tris_astc, f"{name}: BC7/ASTC LOD triangle mismatch"
            n_hulls = verify_solids(solids)
            verify_report(rep, name, expected_hulls=n_hulls)
            verify_manifest(ron, name)

            if load_check_bin is not None:
                p_dir = poses_dir if poses_dir is not None else OUT_DIR
                manifest_for_check = p_dir / f"{name}.model.ron"
                poses_json = p_dir / f"{name}.poses.json"
                assert poses_json.exists(), f"Missing poses file for Bevy load-check: {poses_json}"
                subprocess.run(
                    [str(load_check_bin), "poses", str(manifest_for_check), str(poses_json)],
                    check=True,
                    capture_output=True,
                    text=True,
                )

            total_props += 1
            print(
                f"PASS  [{batch:<8}] {name:<18} LOD0={tris_bc7[0]:4d} LOD1={tris_bc7[1]:4d} LOD2={tris_bc7[2]:3d} "
                f"hulls={n_hulls:2d}  glb={bc7.stat().st_size/1024:5.1f}KB"
            )

        if check_renders:
            for kind in ("lineup", "closeups"):
                rp = RENDERS_DIR / f"{batch}_{kind}.jpg"
                assert rp.exists() and rp.stat().st_size > 10_000, f"Missing or empty preview sheet: {rp}"
                b_out_bytes += rp.stat().st_size

        batch_bytes[batch] = b_out_bytes
        assert b_out_bytes <= MAX_SINGLE_BATCH_BYTES, (
            f"Batch '{batch}' artifacts {b_out_bytes:,} bytes exceed {MAX_SINGLE_BATCH_BYTES:,} byte single-batch ceiling"
        )

    max_total = MAX_BYTES_PER_BATCH * len(registry)
    total_committed = verify_committed_size(HERE, max_bytes=max_total)
    print(
        f"\nALL CHECKS PASSED: {total_props} props across {len(batches)} batch(es), "
        f"total committed size {total_committed:,} bytes ({total_committed/1e6:.3f} MB / "
        f"{total_committed/1024/1024:.3f} MiB, limit {max_total/1e6:.1f} MB across {len(registry)} batches)."
    )
    return {
        "props": total_props,
        "batches": batches,
        "batch_bytes": batch_bytes,
        "total_committed_bytes": total_committed,
    }


def main(argv: list[str] | None = None) -> int:
    registry = discover_batch_orders()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", choices=[*registry.keys(), "all"], default="all")
    parser.add_argument("--skip-renders", action="store_true", help="Skip render sheet existence checks.")
    parser.add_argument("--load-check", type=Path, default=None, help="Path to Bevy cooker-load-check binary.")
    parser.add_argument("--poses-dir", type=Path, default=None, help="Directory holding cooked manifests + .poses.json.")
    args = parser.parse_args(argv)

    selected = None if args.batch == "all" else [args.batch]
    verify_batches(
        selected_batches=selected,
        check_renders=not args.skip_renders,
        load_check_bin=args.load_check,
        poses_dir=args.poses_dir,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
