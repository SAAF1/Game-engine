#!/usr/bin/env python3
"""Automated verification + paired positive/negative test suite for Item #8 Gun-Crew Tools (9 props)
and Fixed Land Props (6 props), including real Bevy `cooker-load-check poses` integration.

Usage:
    python3 tools/props/verify_gun_and_land.py                 # verify all 15 props + preview sheets
    python3 tools/props/verify_gun_and_land.py --test -v       # run positive + damaged-mesh negative tests
    python3 tools/props/verify_gun_and_land.py --bevy-check    # also run Bevy cooker-load-check poses on all 15 props
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import copy
import hashlib
import json
import math
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
OUT_DIR = HERE / "out"
RECIPES_DIR = HERE / "recipes"

GUN_CREW_PROPS: tuple[str, ...] = (
    "rammer",
    "sponge",
    "worm",
    "powder_box",
    "wad_basket",
    "shot_rack",
    "match_tub",
    "handspike",
    "gun_tackles",
)

LAND_PROPS: tuple[str, ...] = (
    "fence",
    "gate",
    "cart",
    "well",
    "trough",
    "beach_boat",
)

ALL_PROPS: tuple[str, ...] = GUN_CREW_PROPS + LAND_PROPS

PREVIEW_SHEETS: tuple[str, ...] = (
    "gun_crew_lineup.jpg",
    "gun_crew_closeups.jpg",
    "land_fixed_lineup.jpg",
    "land_fixed_closeups.jpg",
)

LOD_LIMITS: dict[int, int] = {0: 6000, 1: 1500, 2: 300}
MAX_HULLS = 12
MIN_THICKNESS_M = 0.004
MAX_SHARP_EDGE_RATIO = 0.15
MIN_Y_TOL_M = 0.006
DEFAULT_BEVY_BIN = Path("/tmp/cargo-target-lane5-props/debug/cooker-load-check")
DEFAULT_COOKER = REPO_ROOT / "tools" / "cooker" / "cook.mjs"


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


def verify_glb(path: Path, expected_fmt: str, valid_surfaces: set[str]) -> tuple[dict[int, int], float]:
    j, buf = parse_glb(path)
    assert j.get("asset", {}).get("generator") == "Game-engine tools/cooker", f"{path.name}: not cooked by tools/cooker"

    scenes = j.get("scenes", [])
    assert scenes, f"{path.name}: no scenes"
    for root_idx in scenes[0].get("nodes", []):
        node = j["nodes"][root_idx]
        assert node.get("extras", {}).get("private") is False, f"{path.name}: root node {node.get('name')} missing private:false"

    images = j.get("images", [])
    assert images, f"{path.name}: expected linked shared surface images"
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
        assert base in valid_surfaces, f"{path.name}: unknown shared surface '{base}'"
        assert "surface" in mat.get("extras", {}), f"{path.name}: material '{mname}' missing extras.surface"

    lod_tris = {0: 0, 1: 0, 2: 0}
    lod_mats: dict[int, set[str]] = {0: set(), 1: set(), 2: set()}
    lod0_sharp_edges = 0
    lod0_total_edges = 0
    lod0_min_y = 1e9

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
            if lod == 0:
                lod0_min_y = min(lod0_min_y, min(ys))
            min_span = min(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))
            assert min_span >= MIN_THICKNESS_M, (
                f"{path.name}:{mname} is paper-thin (min span {min_span:.5f} m < {MIN_THICKNESS_M} m)"
            )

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
            lod_mats[lod].add(j["materials"][prim["material"]]["name"])

    assert lod_mats[0] == lod_mats[1] == lod_mats[2], f"{path.name}: LOD material mismatch {lod_mats}"
    for lod, lim in LOD_LIMITS.items():
        assert 0 < lod_tris[lod] <= lim, f"{path.name}: LOD{lod} tris={lod_tris[lod]} out of (0, {lim}]"
    assert abs(lod0_min_y) <= MIN_Y_TOL_M, (
        f"{path.name}: LOD0 min_y={lod0_min_y:+.4f} m deviates from ground 0.000 m (> {MIN_Y_TOL_M} m)"
    )
    if lod0_total_edges > 0:
        sharp_ratio = lod0_sharp_edges / lod0_total_edges
        assert sharp_ratio <= MAX_SHARP_EDGE_RATIO, (
            f"{path.name}: LOD0 has {sharp_ratio:.1%} sharp >=85 deg edges (unrounded edges; limit {MAX_SHARP_EDGE_RATIO:.0%})"
        )
    return lod_tris, lod0_min_y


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


def verify_report(path: Path, prop_name: str, expected_hulls: int) -> dict:
    report = json.loads(path.read_text(encoding="utf-8"))
    assert report["largestMove"]["millimetres"] == 0, f"{prop_name}: vertex move {report['largestMove']}"
    assert report["warnings"] == [], f"{prop_name}: cooker warnings {report['warnings']}"
    assert report["textures"] == [], f"{prop_name}: unexpected embedded textures in report"
    assert len(report["detailLevels"]) == 3, f"{prop_name}: expected 3 detailLevels"
    if "collisionShapes" in report:
        assert report["collisionShapes"] == expected_hulls, (
            f"{prop_name}: report collisionShapes={report.get('collisionShapes')} != {expected_hulls}"
        )
    return report


def verify_manifest(path: Path, prop_name: str) -> str:
    ron_text = path.read_text(encoding="utf-8")
    assert f'gltf_path: "{prop_name}.glb"' in ron_text, f"{prop_name}.model.ron missing gltf_path"
    assert f'gltf_path_astc: "{prop_name}.astc.glb"' in ron_text, f"{prop_name}.model.ron missing gltf_path_astc"
    return ron_text


def run_bevy_load_check(
    props: tuple[str, ...] = ALL_PROPS,
    bevy_bin: Path = DEFAULT_BEVY_BIN,
    cooker: Path = DEFAULT_COOKER,
) -> list[str]:
    """Cook each prop with --poses into a temp folder and run Bevy's real `cooker-load-check poses`."""
    assert bevy_bin.exists(), f"Bevy cooker-load-check binary not found: {bevy_bin}"
    assert cooker.exists(), f"Cooker script not found: {cooker}"
    lines: list[str] = []
    with tempfile.TemporaryDirectory(prefix="bevy-check-") as td:
        tmp_out = Path(td)
        recipes = [RECIPES_DIR / f"{name}.cook.json" for name in props]
        subprocess.run(
            ["node", str(cooker), *[str(r) for r in recipes], "--out", str(tmp_out), "--poses"],
            cwd=str(REPO_ROOT),
            check=True,
            capture_output=True,
            text=True,
        )
        for name in props:
            manifest = tmp_out / f"{name}.model.ron"
            poses = tmp_out / f"{name}.poses.json"
            proc = subprocess.run(
                [str(bevy_bin), "poses", str(manifest), str(poses)],
                cwd=str(REPO_ROOT),
                check=True,
                capture_output=True,
                text=True,
            )
            out_line = (proc.stdout.strip() or proc.stderr.strip() or "OK").splitlines()[-1]
            lines.append(f"BEVY PASS  {name:<14} {out_line}")
    return lines


def verify_all(check_previews: bool = True, run_bevy: bool = False) -> int:
    valid_surfaces = {p.name.replace(".surface.json", "") for p in SURFACES_DIR.glob("*.surface.json")}
    assert valid_surfaces, f"No shared surfaces found in {SURFACES_DIR}"

    total_glb_bytes = 0
    for name in ALL_PROPS:
        bc7 = OUT_DIR / f"{name}.glb"
        astc = OUT_DIR / f"{name}.astc.glb"
        ron = OUT_DIR / f"{name}.model.ron"
        rep = OUT_DIR / f"{name}.report.json"
        recipe = RECIPES_DIR / f"{name}.cook.json"
        solids = RECIPES_DIR / f"{name}.solids.json"

        for p in (bc7, astc, ron, rep, recipe, solids):
            assert p.exists(), f"Missing required artifact: {p}"

        tris_bc7, min_y = verify_glb(bc7, "bc7", valid_surfaces)
        tris_astc, _ = verify_glb(astc, "astc", valid_surfaces)
        assert tris_bc7 == tris_astc, f"{name}: BC7/ASTC LOD triangle mismatch"
        n_hulls = verify_solids(solids)
        verify_report(rep, name, n_hulls)
        verify_manifest(ron, name)
        total_glb_bytes += bc7.stat().st_size + astc.stat().st_size

        print(
            f"PASS  {name:<14} LOD0={tris_bc7[0]:4d} LOD1={tris_bc7[1]:4d} LOD2={tris_bc7[2]:3d} "
            f"hulls={n_hulls:2d}  minY={min_y:+.3f}  glb={bc7.stat().st_size/1024:5.1f}KB"
        )

    if check_previews:
        for img_name in PREVIEW_SHEETS:
            p = HERE / img_name
            assert p.exists() and p.stat().st_size > 20_000, f"Missing or empty preview sheet: {p}"
            print(f"PASS  preview        {img_name} ({p.stat().st_size/1024:.1f} KB)")

    if run_bevy:
        for line in run_bevy_load_check():
            print(line)

    print(
        f"\nALL CHECKS PASSED: {len(ALL_PROPS)} props verified (9 gun_crew + 6 land), "
        f"cooked GLB pair total {total_glb_bytes/1024:.1f} KB."
    )
    return 0


# ---------------------------------------------------------------------------
# Paired Positive + Damaged-Mesh Negative Verification Tests
# ---------------------------------------------------------------------------

def _write_glb(path: Path, gltf_json: dict, bin_buf: bytes) -> Path:
    j_bytes = json.dumps(gltf_json, separators=(",", ":")).encode("utf-8")
    j_bytes += b" " * ((4 - (len(j_bytes) % 4)) % 4)
    b_bytes = bin_buf + (b"\x00" * ((4 - (len(bin_buf) % 4)) % 4))
    total_len = 12 + 8 + len(j_bytes) + 8 + len(b_bytes)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    j_hdr = struct.pack("<II", len(j_bytes), 0x4E4F534A)
    b_hdr = struct.pack("<II", len(b_bytes), 0x004E4942)
    path.write_bytes(header + j_hdr + j_bytes + b_hdr + b_bytes)
    return path


def _append_accessor(
    gltf_json: dict,
    bin_buf: bytearray,
    raw: bytes,
    component_type: int,
    acc_type: str,
    count: int,
    target: int | None = None,
) -> int:
    pad = (4 - (len(bin_buf) % 4)) % 4
    if pad:
        bin_buf.extend(b"\x00" * pad)
    offset = len(bin_buf)
    bin_buf.extend(raw)
    gltf_json["buffers"][0]["byteLength"] = len(bin_buf)
    bv: dict = {"buffer": 0, "byteOffset": offset, "byteLength": len(raw)}
    if target is not None:
        bv["target"] = target
    bv_idx = len(gltf_json["bufferViews"])
    gltf_json["bufferViews"].append(bv)
    acc = {"bufferView": bv_idx, "componentType": component_type, "count": count, "type": acc_type}
    acc_idx = len(gltf_json["accessors"])
    gltf_json["accessors"].append(acc)
    return acc_idx


def _find_mesh(gltf_json: dict, suffix: str) -> dict:
    for m in gltf_json["meshes"]:
        if m["name"].endswith(suffix):
            return m
    raise KeyError(f"No mesh ending with {suffix}")


def _make_unbeveled_cube_arrays() -> tuple[bytes, bytes, bytes, bytes, bytes, int, int]:
    s = 0.08
    faces = [
        ((0, 0, 1), [(-s, 0.0, s), (s, 0.0, s), (s, 2 * s, s), (-s, 2 * s, s)]),
        ((0, 0, -1), [(s, 0.0, -s), (-s, 0.0, -s), (-s, 2 * s, -s), (s, 2 * s, -s)]),
        ((1, 0, 0), [(s, 0.0, s), (s, 0.0, -s), (s, 2 * s, -s), (s, 2 * s, s)]),
        ((-1, 0, 0), [(-s, 0.0, -s), (-s, 0.0, s), (-s, 2 * s, s), (-s, 2 * s, -s)]),
        ((0, 1, 0), [(-s, 2 * s, s), (s, 2 * s, s), (s, 2 * s, -s), (-s, 2 * s, -s)]),
        ((0, -1, 0), [(-s, 0.0, -s), (s, 0.0, -s), (s, 0.0, s), (-s, 0.0, s)]),
    ]
    pos_b, nrm_b, uv0_b, uv1_b, idx_b = bytearray(), bytearray(), bytearray(), bytearray(), bytearray()
    vbase = 0
    for n, quad in faces:
        for (x, y, z), (u, v) in zip(quad, ((0, 0), (1, 0), (1, 1), (0, 1))):
            pos_b.extend(struct.pack("<3f", x, y, z))
            nrm_b.extend(struct.pack("<3f", *n))
            uv0_b.extend(struct.pack("<2f", u, v))
            uv1_b.extend(struct.pack("<2f", 0.5, 0.5))
        idx_b.extend(struct.pack("<6H", vbase, vbase + 1, vbase + 2, vbase, vbase + 2, vbase + 3))
        vbase += 4
    return bytes(pos_b), bytes(nrm_b), bytes(uv0_b), bytes(uv1_b), bytes(idx_b), 24, 36


class TestGunAndLandVerification(unittest.TestCase):
    """Paired positive + damaged-mesh negative tests for all 15 gun_crew & land props."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.valid_surfaces = {p.name.replace(".surface.json", "") for p in SURFACES_DIR.glob("*.surface.json")}
        cls.base_json, cls.base_buf = parse_glb(OUT_DIR / "handspike.glb")

    def _clone(self) -> tuple[dict, bytearray]:
        return copy.deepcopy(self.base_json), bytearray(self.base_buf)

    def test_01_positive_all_15_props_pass(self) -> None:
        self.assertEqual(verify_all(check_previews=True, run_bevy=False), 0)

    def test_02_positive_no_second_cannon_present(self) -> None:
        for name in ALL_PROPS:
            self.assertNotIn("cannon", name)
            self.assertNotIn("carronade", name)
        for p in OUT_DIR.glob("*cannon*"):
            self.fail(f"Unexpected cannon artifact found: {p}")

    def test_03_neg_hole_in_closed_mesh_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        j["accessors"][prim["indices"]]["count"] -= 3
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "hole.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"boundary edge"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_04_neg_non_manifold_edge_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx = read_accessor(j, bytes(buf), prim["indices"])
        extra = idx + idx[:3]
        raw = struct.pack(f"<{len(extra)}I", *extra)
        prim["indices"] = _append_accessor(j, buf, raw, 5125, "SCALAR", len(extra), target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "nonmanifold.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"non-manifold edge"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_05_neg_paper_thin_mesh_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        pos = read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        flat = b"".join(struct.pack("<3f", x, 0.0, z) for x, _y, z in pos)
        prim["attributes"]["POSITION"] = _append_accessor(j, buf, flat, 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "paper_thin.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"paper-thin"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_06_neg_inward_winding_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx = read_accessor(j, bytes(buf), prim["indices"])
        flipped = []
        for t in range(0, len(idx), 3):
            flipped.extend([idx[t], idx[t + 2], idx[t + 1]])
        raw = struct.pack(f"<{len(flipped)}I", *flipped)
        prim["indices"] = _append_accessor(j, buf, raw, 5125, "SCALAR", len(flipped), target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "flipped.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"inward-facing triangles"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_07_neg_unrounded_sharp_edges_fails(self) -> None:
        j, buf = self._clone()
        pos_b, nrm_b, uv0_b, uv1_b, idx_b, nv, ni = _make_unbeveled_cube_arrays()
        for m in j["meshes"]:
            if m["name"].endswith("_LOD0"):
                prim = m["primitives"][0]
                prim["attributes"]["POSITION"] = _append_accessor(j, buf, pos_b, 5126, "VEC3", nv, target=34962)
                prim["attributes"]["NORMAL"] = _append_accessor(j, buf, nrm_b, 5126, "VEC3", nv, target=34962)
                prim["attributes"]["TEXCOORD_0"] = _append_accessor(j, buf, uv0_b, 5126, "VEC2", nv, target=34962)
                prim["attributes"]["TEXCOORD_1"] = _append_accessor(j, buf, uv1_b, 5126, "VEC2", nv, target=34962)
                prim["indices"] = _append_accessor(j, buf, idx_b, 5123, "SCALAR", ni, target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "sharp.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"unrounded edges"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_08_neg_non_finite_position_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        pos = read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        corrupt = b"".join(struct.pack("<3f", math.nan if i == 0 else x, y, z) for i, (x, y, z) in enumerate(pos))
        prim["attributes"]["POSITION"] = _append_accessor(j, buf, corrupt, 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "nan.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"non-finite POSITION"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_09_neg_missing_texcoord1_fails(self) -> None:
        j, buf = self._clone()
        del _find_mesh(j, "_LOD0")["primitives"][0]["attributes"]["TEXCOORD_1"]
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "no_uv1.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"missing TEXCOORD_1"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_10_neg_embedded_texture_fails(self) -> None:
        j, buf = self._clone()
        j["images"][0]["bufferView"] = 0
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "embedded.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"embedded texture forbidden"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_11_neg_unknown_surface_fails(self) -> None:
        j, buf = self._clone()
        j["materials"][0]["name"] = "surface:bare_clay_fake"
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "bad_surface.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"unknown shared surface"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_12_neg_floating_min_y_fails(self) -> None:
        j, buf = self._clone()
        for m in j["meshes"]:
            if m["name"].endswith("_LOD0"):
                prim = m["primitives"][0]
                pos = read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
                lifted = b"".join(struct.pack("<3f", x, y + 0.15, z) for x, y, z in pos)
                prim["attributes"]["POSITION"] = _append_accessor(j, buf, lifted, 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "floating.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"deviates from ground"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_13_neg_lod_budget_exceeded_fails(self) -> None:
        j, buf = self._clone()
        prim = _find_mesh(j, "_LOD2")["primitives"][0]
        pos = read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        nrm = read_accessor(j, bytes(buf), prim["attributes"]["NORMAL"])
        uv0 = read_accessor(j, bytes(buf), prim["attributes"]["TEXCOORD_0"])
        uv1 = read_accessor(j, bytes(buf), prim["attributes"]["TEXCOORD_1"])
        idx = read_accessor(j, bytes(buf), prim["indices"])
        copies = (LOD_LIMITS[2] // (len(idx) // 3)) + 2
        pos_b, nrm_b, uv0_b, uv1_b, idx_b = bytearray(), bytearray(), bytearray(), bytearray(), bytearray()
        for c in range(copies):
            base = c * len(pos)
            for x, y, z in pos:
                pos_b.extend(struct.pack("<3f", x + c * 0.5, y, z))
            for nx, ny, nz in nrm:
                nrm_b.extend(struct.pack("<3f", nx, ny, nz))
            for u, v in uv0:
                uv0_b.extend(struct.pack("<2f", u, v))
            for u, v in uv1:
                uv1_b.extend(struct.pack("<2f", u, v))
            for iv in idx:
                idx_b.extend(struct.pack("<I", base + iv))
        prim["attributes"]["POSITION"] = _append_accessor(j, buf, bytes(pos_b), 5126, "VEC3", len(pos) * copies, target=34962)
        prim["attributes"]["NORMAL"] = _append_accessor(j, buf, bytes(nrm_b), 5126, "VEC3", len(nrm) * copies, target=34962)
        prim["attributes"]["TEXCOORD_0"] = _append_accessor(j, buf, bytes(uv0_b), 5126, "VEC2", len(uv0) * copies, target=34962)
        prim["attributes"]["TEXCOORD_1"] = _append_accessor(j, buf, bytes(uv1_b), 5126, "VEC2", len(uv1) * copies, target=34962)
        prim["indices"] = _append_accessor(j, buf, bytes(idx_b), 5125, "SCALAR", len(idx) * copies, target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = _write_glb(Path(td) / "over_budget.glb", j, bytes(buf))
            with self.assertRaisesRegex(AssertionError, r"LOD2 tris=.*out of"):
                verify_glb(p, "bc7", self.valid_surfaces)

    def test_14_neg_too_many_colliders_fails(self) -> None:
        solids = [{"box": {"at": [0.0, 0.5, 0.0], "half": [0.1, 0.1, 0.1]}}] * (MAX_HULLS + 1)
        with tempfile.TemporaryDirectory() as td:
            sp = Path(td) / "too_many.solids.json"
            sp.write_text(json.dumps(solids), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"expected 1\.\.12"):
                verify_solids(sp)

    def test_15_neg_flat_collider_fails(self) -> None:
        solids = [{"box": {"at": [0.0, 0.5, 0.0], "half": [0.1, 0.0005, 0.1]}}]
        with tempfile.TemporaryDirectory() as td:
            sp = Path(td) / "flat.solids.json"
            sp.write_text(json.dumps(solids), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"box too thin"):
                verify_solids(sp)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", action="store_true", help="Run paired positive + damaged-mesh negative unittest suite.")
    parser.add_argument("--bevy-check", action="store_true", help="Run real Bevy cooker-load-check poses on all 15 props.")
    parser.add_argument("--no-previews", action="store_true", help="Skip checking rendered preview JPGs.")
    args, remaining = parser.parse_known_args()

    if args.test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestGunAndLandVerification)
        runner = unittest.TextTestRunner(verbosity=2 if "-v" in remaining else 1)
        res = runner.run(suite)
        return 0 if res.wasSuccessful() else 1

    return verify_all(check_previews=not args.no_previews, run_bevy=args.bevy_check)


if __name__ == "__main__":
    raise SystemExit(main())
