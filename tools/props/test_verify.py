#!/usr/bin/env python3
"""Automated verification test suite with explicit negative cases for Batch 1 Deck Props.

Proves both:
  1. Every committed Batch-1 prop passes all geometry, surface, LOD, collider, cooker-report,
     manifest, preview-sheet, and 3 MB budget checks.
  2. Every single check in `tools/props/verify.py` (and `deck/common.py` when run under `bpy`)
     actively catches a genuinely damaged mesh/prop and FAILS with the expected diagnostic.

Usage:
    python3 tools/props/test_verify.py -v
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_verify.py -v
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

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import verify  # noqa: E402


def write_glb(path: Path, gltf_json: dict, bin_buf: bytes) -> Path:
    """Serialize a glTF JSON dict + BIN payload into a valid 4-byte-aligned GLB file."""
    j_bytes = json.dumps(gltf_json, separators=(",", ":")).encode("utf-8")
    j_pad = (4 - (len(j_bytes) % 4)) % 4
    j_bytes += b" " * j_pad

    b_pad = (4 - (len(bin_buf) % 4)) % 4
    b_bytes = bin_buf + (b"\x00" * b_pad)

    total_len = 12 + 8 + len(j_bytes) + 8 + len(b_bytes)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    j_hdr = struct.pack("<II", len(j_bytes), 0x4E4F534A)
    b_hdr = struct.pack("<II", len(b_bytes), 0x004E4942)
    path.write_bytes(header + j_hdr + j_bytes + b_hdr + b_bytes)
    return path


def append_accessor(
    gltf_json: dict,
    bin_buf: bytearray,
    raw: bytes,
    component_type: int,
    acc_type: str,
    count: int,
    target: int | None = None,
) -> int:
    """Append raw bytes as a new bufferView + accessor into a mutable GLB."""
    pad = (4 - (len(bin_buf) % 4)) % 4
    if pad:
        bin_buf.extend(b"\x00" * pad)
    offset = len(bin_buf)
    bin_buf.extend(raw)
    gltf_json["buffers"][0]["byteLength"] = len(bin_buf)

    bv = {"buffer": 0, "byteOffset": offset, "byteLength": len(raw)}
    if target is not None:
        bv["target"] = target
    bv_idx = len(gltf_json["bufferViews"])
    gltf_json["bufferViews"].append(bv)

    acc = {
        "bufferView": bv_idx,
        "componentType": component_type,
        "count": count,
        "type": acc_type,
    }
    acc_idx = len(gltf_json["accessors"])
    gltf_json["accessors"].append(acc)
    return acc_idx


def _find_mesh(gltf_json: dict, suffix: str) -> dict:
    for m in gltf_json["meshes"]:
        if m["name"].endswith(suffix):
            return m
    raise KeyError(f"No mesh ending with {suffix}")


def _make_unbeveled_cube_arrays() -> tuple[bytes, bytes, bytes, bytes, bytes, int, int]:
    """24-vertex sharp 90-degree cube (6 faces x 4 verts, 12 tris, 12/18 = 66.7% sharp edges)."""
    s = 0.08
    faces = [
        ((0, 0, 1), [(-s, -s, s), (s, -s, s), (s, s, s), (-s, s, s)]),
        ((0, 0, -1), [(s, -s, -s), (-s, -s, -s), (-s, s, -s), (s, s, -s)]),
        ((1, 0, 0), [(s, -s, s), (s, -s, -s), (s, s, -s), (s, s, s)]),
        ((-1, 0, 0), [(-s, -s, -s), (-s, -s, s), (-s, s, s), (-s, s, -s)]),
        ((0, 1, 0), [(-s, s, s), (s, s, s), (s, s, -s), (-s, s, -s)]),
        ((0, -1, 0), [(-s, -s, -s), (s, -s, -s), (s, -s, s), (-s, -s, s)]),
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


class TestDeckPropsVerification(unittest.TestCase):
    """Positive + explicit negative verification tests for Batch 1 Deck Props."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.valid_surfaces = {p.name.replace(".surface.json", "") for p in verify.SURFACES_DIR.glob("*.surface.json")}
        cls.base_glb = verify.OUT_DIR / "cleat.glb"
        cls.base_json, cls.base_buf = verify.parse_glb(cls.base_glb)

    def _clone_glb(self) -> tuple[dict, bytearray]:
        return copy.deepcopy(self.base_json), bytearray(self.base_buf)

    def _write_temp_glb(self, td: str, name: str, j: dict, buf: bytearray | bytes) -> Path:
        return write_glb(Path(td) / name, j, bytes(buf))

    # --- Positive baseline ---

    def test_01_positive_all_committed_props_pass(self) -> None:
        self.assertEqual(verify.main(), 0)

    # --- Geometry negative cases (holes, non-manifold, paper-thin, winding, unrounded, NaN, attrs) ---

    def test_02_neg_hole_in_closed_shape_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx_acc = j["accessors"][prim["indices"]]
        # Delete the last triangle (3 indices) to punch a hole in the closed mesh
        idx_acc["count"] -= 3
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "hole.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"boundary edge"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_03_neg_non_manifold_edge_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx = verify.read_accessor(j, bytes(buf), prim["indices"])
        # Append a duplicate triangle sharing the exact same 3 edges (3 faces on one edge)
        extra_idx = idx + idx[:3]
        raw = struct.pack(f"<{len(extra_idx)}I", *extra_idx)
        prim["indices"] = append_accessor(j, buf, raw, 5125, "SCALAR", len(extra_idx), target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "nonmanifold.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"non-manifold edge"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_04_neg_paper_thin_mesh_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        pos = verify.read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        # Flatten Y axis to 0.0 -> 0 mm paper-thin shell
        flat = bytearray()
        for x, _y, z in pos:
            flat.extend(struct.pack("<3f", x, 0.0, z))
        prim["attributes"]["POSITION"] = append_accessor(j, buf, bytes(flat), 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "paper_thin.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"paper-thin"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_05_neg_inward_facing_winding_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx = verify.read_accessor(j, bytes(buf), prim["indices"])
        flipped = []
        for t in range(0, len(idx), 3):
            flipped.extend([idx[t], idx[t + 2], idx[t + 1]])
        raw = struct.pack(f"<{len(flipped)}I", *flipped)
        prim["indices"] = append_accessor(j, buf, raw, 5125, "SCALAR", len(flipped), target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "flipped.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"inward-facing triangles"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_06_neg_unrounded_sharp_edges_fails(self) -> None:
        # Use belaying_pin (single-material prop) and replace LOD0 with a sharp 90-deg unbeveled cube
        j, buf_b = verify.parse_glb(verify.OUT_DIR / "belaying_pin.glb")
        buf = bytearray(buf_b)
        pos_b, nrm_b, uv0_b, uv1_b, idx_b, n_verts, n_idx = _make_unbeveled_cube_arrays()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        prim["attributes"]["POSITION"] = append_accessor(j, buf, pos_b, 5126, "VEC3", n_verts, target=34962)
        prim["attributes"]["NORMAL"] = append_accessor(j, buf, nrm_b, 5126, "VEC3", n_verts, target=34962)
        prim["attributes"]["TEXCOORD_0"] = append_accessor(j, buf, uv0_b, 5126, "VEC2", n_verts, target=34962)
        prim["attributes"]["TEXCOORD_1"] = append_accessor(j, buf, uv1_b, 5126, "VEC2", n_verts, target=34962)
        prim["indices"] = append_accessor(j, buf, idx_b, 5123, "SCALAR", n_idx, target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "unbeveled_cube.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"unrounded edges"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_07_neg_non_finite_position_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        pos = verify.read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        corrupt = bytearray()
        for i, (x, y, z) in enumerate(pos):
            corrupt.extend(struct.pack("<3f", math.nan if i == 0 else x, y, z))
        prim["attributes"]["POSITION"] = append_accessor(j, buf, bytes(corrupt), 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "nan_pos.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"non-finite POSITION"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_08_neg_missing_texcoord1_fails(self) -> None:
        j, buf = self._clone_glb()
        del _find_mesh(j, "_LOD0")["primitives"][0]["attributes"]["TEXCOORD_1"]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "no_uv1.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing TEXCOORD_1"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    # --- LOD budget & material-set negative cases ---

    def test_09_neg_lod_triangle_budget_exceeded_fails(self) -> None:
        # Repeat a watertight mesh into shifted copies to exceed each LOD budget while staying watertight
        for lod, limit in verify.LOD_LIMITS.items():
            j, buf = self._clone_glb()
            m_lod = _find_mesh(j, f"_LOD{lod}")
            prim = m_lod["primitives"][0]
            pos = verify.read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
            nrm = verify.read_accessor(j, bytes(buf), prim["attributes"]["NORMAL"])
            uv0 = verify.read_accessor(j, bytes(buf), prim["attributes"]["TEXCOORD_0"])
            uv1 = verify.read_accessor(j, bytes(buf), prim["attributes"]["TEXCOORD_1"])
            idx = verify.read_accessor(j, bytes(buf), prim["indices"])

            prim_tris = len(idx) // 3
            copies = (limit // prim_tris) + 2
            pos_b, nrm_b, uv0_b, uv1_b, idx_b = bytearray(), bytearray(), bytearray(), bytearray(), bytearray()
            for c in range(copies):
                base = c * len(pos)
                dx = c * 1.0
                for x, y, z in pos:
                    pos_b.extend(struct.pack("<3f", x + dx, y, z))
                for nx, ny, nz in nrm:
                    nrm_b.extend(struct.pack("<3f", nx, ny, nz))
                for u, v in uv0:
                    uv0_b.extend(struct.pack("<2f", u, v))
                for u, v in uv1:
                    uv1_b.extend(struct.pack("<2f", u, v))
                for i in idx:
                    idx_b.extend(struct.pack("<I", base + i))

            prim["attributes"]["POSITION"] = append_accessor(j, buf, bytes(pos_b), 5126, "VEC3", len(pos) * copies, 34962)
            prim["attributes"]["NORMAL"] = append_accessor(j, buf, bytes(nrm_b), 5126, "VEC3", len(nrm) * copies, 34962)
            prim["attributes"]["TEXCOORD_0"] = append_accessor(j, buf, bytes(uv0_b), 5126, "VEC2", len(uv0) * copies, 34962)
            prim["attributes"]["TEXCOORD_1"] = append_accessor(j, buf, bytes(uv1_b), 5126, "VEC2", len(uv1) * copies, 34962)
            prim["indices"] = append_accessor(j, buf, bytes(idx_b), 5125, "SCALAR", len(idx) * copies, 34963)
            with tempfile.TemporaryDirectory() as td:
                p = self._write_temp_glb(td, f"over_lod{lod}.glb", j, buf)
                with self.assertRaisesRegex(AssertionError, rf"LOD{lod} tris=.*out of \(0, {limit}\]"):
                    verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_10_neg_lod_material_mismatch_fails(self) -> None:
        j, buf = self._clone_glb()
        # Drop one material mesh from LOD2
        j["meshes"] = [m for m in j["meshes"] if m["name"] != "iron_LOD2"]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "lod_mat_mismatch.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"LOD material mismatch"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    # --- Shared surface, zero-embedded-texture, public-flag & cooker-generator negative cases ---

    def test_11_neg_embedded_texture_fails(self) -> None:
        j, buf = self._clone_glb()
        j["images"][0]["bufferView"] = 0
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "embedded_tex.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"embedded texture forbidden"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_12_neg_bad_image_uri_fails(self) -> None:
        j, buf = self._clone_glb()
        j["images"][0]["uri"] = "local_wood.png"
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "bad_uri.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"unexpected image URI"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_13_neg_unknown_or_non_shared_material_fails(self) -> None:
        for bad_name, pattern in (("custom_oak", r"must start with 'surface:'"), ("surface:ebony", r"unknown surface")):
            j, buf = self._clone_glb()
            j["materials"][0]["name"] = bad_name
            with tempfile.TemporaryDirectory() as td:
                p = self._write_temp_glb(td, "bad_mat.glb", j, buf)
                with self.assertRaisesRegex(AssertionError, pattern):
                    verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_14_neg_missing_surface_extras_fails(self) -> None:
        j, buf = self._clone_glb()
        del j["materials"][0]["extras"]["surface"]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "no_surface_extras.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing extras\.surface"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_15_neg_missing_public_flag_fails(self) -> None:
        j, buf = self._clone_glb()
        root_idx = j["scenes"][0]["nodes"][0]
        j["nodes"][root_idx]["extras"]["private"] = True
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "private_node.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing private:false"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    def test_16_neg_uncooked_generator_fails(self) -> None:
        j, buf = self._clone_glb()
        j["asset"]["generator"] = "Khronos glTF Blender I/O"
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "raw_blender.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"not cooked by tools/cooker"):
                verify.verify_glb(p, "bc7", self.valid_surfaces)

    # --- Collision solids, cooker report, manifest, 3 MB budget & determinism negative cases ---

    def test_17_neg_solids_over_12_hulls_fails(self) -> None:
        solids = [{"box": {"at": [0.0, 0.05 * i, 0.0], "half": [0.05, 0.02, 0.05]}} for i in range(13)]
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "too_many.solids.json"
            p.write_text(json.dumps(solids), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"expected 1\.\.12"):
                verify.verify_solids(p)

    def test_18_neg_solids_paper_thin_box_and_flat_hull_fail(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            thin_box = Path(td) / "thin_box.solids.json"
            thin_box.write_text(json.dumps([{"box": {"at": [0, 0, 0], "half": [0.1, 0.0005, 0.1]}}]), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"box too thin"):
                verify.verify_solids(thin_box)

            flat_hull = Path(td) / "flat_hull.solids.json"
            flat_hull.write_text(
                json.dumps([{"hull": [[0, 0, 0], [0.1, 0, 0], [0.1, 0, 0.1], [0, 0, 0.1]]}]),
                encoding="utf-8",
            )
            with self.assertRaisesRegex(AssertionError, r"hull flat"):
                verify.verify_solids(flat_hull)

    def test_19_neg_cooker_report_defects_fail(self) -> None:
        base = json.loads((verify.OUT_DIR / "cleat.report.json").read_text(encoding="utf-8"))
        mutations = [
            (lambda r: r["largestMove"].__setitem__("millimetres", 2), r"vertex move"),
            (lambda r: r["warnings"].append("dropped node"), r"cooker warnings"),
            (lambda r: r["textures"].append({"name": "leak.png"}), r"embedded textures"),
            (lambda r: r["detailLevels"].pop(), r"expected 3 detailLevels"),
        ]
        with tempfile.TemporaryDirectory() as td:
            for i, (mutate, pattern) in enumerate(mutations):
                r = copy.deepcopy(base)
                mutate(r)
                p = Path(td) / f"bad_{i}.report.json"
                p.write_text(json.dumps(r), encoding="utf-8")
                with self.assertRaisesRegex(AssertionError, pattern):
                    verify.verify_report(p, "cleat")

    def test_20_neg_manifest_missing_astc_path_fails(self) -> None:
        text = (verify.OUT_DIR / "cleat.model.ron").read_text(encoding="utf-8")
        damaged = text.replace('gltf_path_astc: "cleat.astc.glb",', "")
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "cleat.model.ron"
            p.write_text(damaged, encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"missing gltf_path_astc"):
                verify.verify_manifest(p, "cleat")

    def test_21_neg_committed_size_over_3mb_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            (Path(td) / "oversize.bin").write_bytes(b"\x00" * (verify.MAX_COMMITTED_BYTES + 1))
            with self.assertRaisesRegex(AssertionError, r"exceeds 3,000,000 byte"):
                verify.verify_committed_size(Path(td))

    def test_22_neg_determinism_byte_flip_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            p1 = Path(td) / "run1.glb"
            p2 = Path(td) / "run2.glb"
            raw = bytearray(self.base_glb.read_bytes())
            p1.write_bytes(raw)
            raw[-1] ^= 0x01
            p2.write_bytes(raw)
            with self.assertRaisesRegex(AssertionError, r"Determinism mismatch"):
                verify.verify_determinism_pair(p1, p2, "cleat.glb")

    def test_23_neg_bmesh_watertight_guard_when_bpy_present(self) -> None:
        try:
            import bpy  # noqa: F401
            import bmesh  # type: ignore
            from deck.common import check_watertight_and_outward
        except ImportError:
            self.skipTest("bpy not installed in current python interpreter")

        # 1. Cube with one face deleted -> open boundary hole
        bm_hole = bmesh.new()
        bmesh.ops.create_cube(bm_hole, size=0.1)
        bm_hole.faces.ensure_lookup_table()
        bmesh.ops.delete(bm_hole, geom=[bm_hole.faces[0]], context="FACES_ONLY")
        with self.assertRaisesRegex(ValueError, r"not watertight"):
            check_watertight_and_outward(bm_hole, "damaged_hole_cube")
        bm_hole.free()

        # 2. Flattened zero-volume cube -> degenerate volume
        bm_flat = bmesh.new()
        bmesh.ops.create_cube(bm_flat, size=0.1)
        for v in bm_flat.verts:
            v.co.z = 0.0
        with self.assertRaisesRegex(ValueError, r"zero/degenerate volume"):
            check_watertight_and_outward(bm_flat, "damaged_flat_cube")
        bm_flat.free()


if __name__ == "__main__":
    unittest.main()
