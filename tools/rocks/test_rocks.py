#!/usr/bin/env python3
"""Paired positive + explicit damaged-result negative tests for tools/rocks/.

Verifies that every gate in verify.py passes on the real committed coastal rocks AND
explicitly catches deliberately damaged inputs:
  - High-poly triangle count < 60,000
  - Flat / constant 1024x1024 normal map (low normal variance)
  - Inverted green channel (DirectX -Y instead of OpenGL +Y)
  - Overlapping UV islands & missing TEXCOORD_0
  - Crystal-faceted low-res geometric rock (sharp dihedral clustering / low normal entropy)
  - LOD triangle budget overflow (> 6000 / > 1500 / > 300)
  - Non-watertight mesh hole (boundary edges)
  - More than 6 rocks in manifest
  - More than 8 convex colliders
  - Floating rock (min_y != 0)

Run with:
    /home/antigravity/.cache/bpy531-venv/bin/python -m unittest discover -s tools/rocks -p "test_*.py" -v
"""

from __future__ import annotations

import copy
import json
import math
import struct
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import verify as v  # noqa: E402


def _write_glb(j: dict, buf: bytes, out_path: Path) -> Path:
    """Serialize glTF JSON + BIN buffer into a valid GLB 2.0 file."""
    j_bytes = json.dumps(j, separators=(",", ":")).encode("utf-8")
    j_pad = (4 - (len(j_bytes) % 4)) % 4
    j_chunk = j_bytes + b" " * j_pad

    b_pad = (4 - (len(buf) % 4)) % 4
    b_chunk = buf + b"\x00" * b_pad

    total_len = 12 + 8 + len(j_chunk) + 8 + len(b_chunk)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    j_hdr = struct.pack("<II", len(j_chunk), 0x4E4F534A)
    b_hdr = struct.pack("<II", len(b_chunk), 0x004E4942)
    out_path.write_bytes(header + j_hdr + j_chunk + b_hdr + b_chunk)
    return out_path


def _mutate_accessor_vec(j: dict, buf: bytearray, acc_idx: int, fn) -> None:
    """Apply in-place transform fn(vec_tuple) -> new_tuple to a float VEC2/VEC3 accessor."""
    acc = j["accessors"][acc_idx]
    assert acc["componentType"] == 5126
    ncomp = {"VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    bv = j["bufferViews"][acc["bufferView"]]
    stride = bv.get("byteStride", 4 * ncomp)
    base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    for i in range(acc["count"]):
        off = base + i * stride
        vals = struct.unpack_from(f"<{ncomp}f", buf, off)
        new_vals = fn(vals)
        struct.pack_into(f"<{ncomp}f", buf, off, *new_vals)


class TestCoastalRocksGates(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.valid_surfaces = {
            p.name.replace(".surface.json", "") for p in v.SURFACES_DIR.glob("*.surface.json")
        }
        cls.sample_glb = v.OUT_DIR / "sea_boulder.glb"
        cls.sample_nor = v.MAPS_DIR / "sea_boulder_normal.webp"
        cls.sample_ao = v.MAPS_DIR / "sea_boulder_ao.webp"
        cls.sample_solids = v.RECIPES_DIR / "sea_boulder.solids.json"

    # ---- POSITIVE TESTS (real committed outputs) ----

    def test_positive_all_committed_rocks_pass_full_suite(self) -> None:
        self.assertEqual(v.main(), 0)

    def test_positive_sample_normal_map_opengl_plus_y(self) -> None:
        stats = v.verify_normal_map(self.sample_nor, self.sample_ao)
        self.assertEqual(stats["res"], [1024, 1024])
        self.assertGreater(stats["opengl_y_corr"], 0.12)
        self.assertGreaterEqual(stats["std_rgb"][0], v.MIN_NORMAL_STD)
        self.assertGreaterEqual(stats["std_rgb"][1], v.MIN_NORMAL_STD)

    # ---- NEGATIVE TESTS (deliberately damaged inputs MUST fail!) ----

    def test_negative_rejects_highpoly_below_60000_tris(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            # 1) Manifest mutation
            m = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
            m["rocks"][0]["highpoly_tris"] = 45000
            bad_m = Path(td) / "manifest.json"
            bad_m.write_text(json.dumps(m), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, "highpoly_tris=45000 < 60000"):
                v.verify_manifest(bad_m)

            # 2) GLB root extras mutation
            j, buf = v.parse_glb(self.sample_glb)
            j["nodes"][j["scenes"][0]["nodes"][0]]["extras"]["highpoly_triangles"] = 32000
            bad_glb = _write_glb(j, buf, Path(td) / "low_hp.glb")
            with self.assertRaisesRegex(AssertionError, "highpoly_triangles=32000 < 60000"):
                v.verify_glb(bad_glb, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)

    def test_negative_rejects_flat_constant_normal_map(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            flat = np.full((1024, 1024, 3), [128, 128, 255], dtype=np.uint8)
            bad_nor = Path(td) / "flat_normal.webp"
            Image.fromarray(flat, mode="RGB").save(bad_nor, format="WEBP", quality=92)
            with self.assertRaisesRegex(AssertionError, "flat/low-detail normal map"):
                v.verify_normal_map(bad_nor, self.sample_ao)

    def test_negative_rejects_inverted_green_channel_directx(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            arr = np.array(Image.open(self.sample_nor).convert("RGB"), dtype=np.uint8)
            # Flip green channel (OpenGL +Y -> DirectX -Y)
            arr[:, :, 1] = 255 - arr[:, :, 1]
            inv_nor = Path(td) / "dx_inverted_normal.webp"
            Image.fromarray(arr, mode="RGB").save(inv_nor, format="WEBP", quality=95)
            with self.assertRaisesRegex(AssertionError, "OpenGL \\+Y green-channel sign check FAILED"):
                v.verify_normal_map(inv_nor, self.sample_ao)

    def test_negative_rejects_uv_overlap_and_missing_uvs(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            # (a) Collapse all UV islands onto the same overlapping quadrant [0.1, 0.4]
            j, buf = v.parse_glb(self.sample_glb)
            ba = bytearray(buf)
            lod0_mesh = next(m for m in j["meshes"] if m["name"].endswith("_LOD0"))
            uv_acc = lod0_mesh["primitives"][0]["attributes"]["TEXCOORD_0"]
            _mutate_accessor_vec(j, ba, uv_acc, lambda uv: (0.10 + (uv[0] * 3.0) % 0.30, 0.10 + (uv[1] * 3.0) % 0.30))
            bad_ov = _write_glb(j, bytes(ba), Path(td) / "overlap_uv.glb")
            with self.assertRaisesRegex(AssertionError, "UV overlap"):
                v.verify_glb(bad_ov, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)

            # (b) Delete TEXCOORD_0 attribute completely
            j2, buf2 = v.parse_glb(self.sample_glb)
            lod0_mesh2 = next(m for m in j2["meshes"] if m["name"].endswith("_LOD0"))
            del lod0_mesh2["primitives"][0]["attributes"]["TEXCOORD_0"]
            bad_no_uv = _write_glb(j2, buf2, Path(td) / "missing_uv.glb")
            with self.assertRaisesRegex(AssertionError, "missing TEXCOORD_0"):
                v.verify_glb(bad_no_uv, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)

    def test_negative_rejects_crystal_faceted_rock(self) -> None:
        # Build a sharp geometric octahedron crystal (8 flat facets, 90°/70.5° dihedral angles)
        verts = [
            (1.0, 1.0, 0.0),
            (-1.0, 1.0, 0.0),
            (0.0, 2.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 1.0, 1.0),
            (0.0, 1.0, -1.0),
        ]
        tris = [
            (0, 4, 2), (4, 1, 2), (1, 5, 2), (5, 0, 2),
            (4, 0, 3), (1, 4, 3), (5, 1, 3), (0, 5, 3),
        ]
        edge_faces: dict[tuple[int, int], list[tuple[float, float, float]]] = {}
        face_normals: list[tuple[float, float, float]] = []
        for a, b, c in tris:
            pa, pb, pc = verts[a], verts[b], verts[c]
            u = (pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2])
            w = (pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2])
            fn = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
            mag = math.sqrt(fn[0] ** 2 + fn[1] ** 2 + fn[2] ** 2)
            fn = (fn[0] / mag, fn[1] / mag, fn[2] / mag)
            face_normals.append(fn)
            for e0, e1 in ((a, b), (b, c), (c, a)):
                edge_faces.setdefault((min(e0, e1), max(e0, e1)), []).append(fn)
        with self.assertRaisesRegex(AssertionError, "crystal-faceted"):
            v.check_mesh_crystal_faceting(face_normals, edge_faces, "crystal_octahedron")

    def test_negative_rejects_lod_triangle_overflow(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            # Duplicate LOD2 triangles to exceed 300-tri budget
            j, buf = v.parse_glb(self.sample_glb)
            lod2_mesh = next(m for m in j["meshes"] if m["name"].endswith("_LOD2"))
            prim = lod2_mesh["primitives"][0]
            # Append a second copy of the same primitive to double LOD2 tris (> 500 > 300)
            lod2_mesh["primitives"].append(copy.deepcopy(prim))
            bad_lod = _write_glb(j, buf, Path(td) / "lod2_overflow.glb")
            with self.assertRaisesRegex(AssertionError, "LOD2 tris=.*out of \\(0, 300\\]"):
                v.verify_glb(bad_lod, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)

    def test_negative_rejects_non_watertight_hole(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, buf = v.parse_glb(self.sample_glb)
            lod2_mesh = next(m for m in j["meshes"] if m["name"].endswith("_LOD2"))
            idx_acc = lod2_mesh["primitives"][0]["indices"]
            # Drop last triangle (3 indices) -> creates 3 boundary edges (an open hole!)
            j["accessors"][idx_acc]["count"] -= 3
            bad_hole = _write_glb(j, buf, Path(td) / "hole_lod2.glb")
            with self.assertRaisesRegex(AssertionError, "boundary edge\\(s\\) \\(hole\\)"):
                v.verify_glb(bad_hole, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)

    def test_negative_rejects_more_than_6_rocks(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            m = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
            extra = copy.deepcopy(m["rocks"][0])
            extra["name"] = "extra_seventh_rock"
            m["rocks"].append(extra)
            bad_m = Path(td) / "manifest_7.json"
            bad_m.write_text(json.dumps(m), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, "Expected 1\\.\\.6 rocks, got 7"):
                v.verify_manifest(bad_m)

    def test_negative_rejects_too_many_colliders_and_floating_min_y(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            # (a) 9 convex hulls (> 8 limit)
            solids = json.loads(self.sample_solids.read_text(encoding="utf-8"))
            while len(solids) < 9:
                solids.append(copy.deepcopy(solids[0]))
            bad_s = Path(td) / "too_many.solids.json"
            bad_s.write_text(json.dumps(solids), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, "expected 1\\.\\.8 convex hulls, got 9"):
                v.verify_solids(bad_s)

            # (b) Floating rock with min_y = +0.15 m
            j, buf = v.parse_glb(self.sample_glb)
            ba = bytearray(buf)
            lod0_mesh = next(m for m in j["meshes"] if m["name"].endswith("_LOD0"))
            pos_acc = lod0_mesh["primitives"][0]["attributes"]["POSITION"]
            _mutate_accessor_vec(j, ba, pos_acc, lambda p: (p[0], p[1] + 0.15, p[2]))
            bad_y = _write_glb(j, bytes(ba), Path(td) / "floating.glb")
            with self.assertRaisesRegex(AssertionError, "min_y=0\\.15"):
                v.verify_glb(bad_y, expected_fmt="bc7", valid_surfaces=self.valid_surfaces)


if __name__ == "__main__":
    unittest.main()
