#!/usr/bin/env python3
"""Unified positive + explicit damaged-mesh negative verification test suite for `tools/props/`.

Proves both:
  1. Every committed prop across all installed batches (37 props in deck, quay, ship, interior, harbor)
     passes all geometry, bevel, UV, grounded-origin, shared-surface, LOD, collider, cooker-report,
     manifest, preview-sheet, and committed-size checks.
  2. Every single gate in `tools/props/verify.py` (and `tools/props/common.py` when run under `bpy`)
     actively catches a genuinely damaged mesh/asset and FAILS with the expected diagnostic.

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

import registry  # noqa: E402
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
    """24-vertex sharp 90-degree cube standing at y=0 (12 tris, 12/18 = 66.7% sharp edges)."""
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


class TestUnifiedPropsVerification(unittest.TestCase):
    """Positive + explicit negative verification tests for unified `tools/props/`."""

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

    def test_01_positive_registry_and_all_52_props_pass(self) -> None:
        batches = registry.discover_batch_orders()
        for expected in ("deck", "quay", "ship", "interior", "harbor", "gun_crew", "land"):
            self.assertIn(expected, batches)
        self.assertEqual(len(registry.all_prop_names(batches)), 52)
        summary = verify.verify_batches()
        self.assertEqual(summary["props"], 52)

    # --- Geometry negative cases ---

    def test_02_neg_hole_in_closed_shape_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        j["accessors"][prim["indices"]]["count"] -= 3
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "hole.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"boundary edge"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_03_neg_non_manifold_edge_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        idx = verify.read_accessor(j, bytes(buf), prim["indices"])
        extra_idx = idx + idx[:3]
        raw = struct.pack(f"<{len(extra_idx)}I", *extra_idx)
        prim["indices"] = append_accessor(j, buf, raw, 5125, "SCALAR", len(extra_idx), target=34963)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "nonmanifold.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"non-manifold edge"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_04_neg_paper_thin_mesh_fails(self) -> None:
        j, buf = self._clone_glb()
        prim = _find_mesh(j, "_LOD0")["primitives"][0]
        pos = verify.read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
        flat = bytearray()
        for x, _y, z in pos:
            flat.extend(struct.pack("<3f", x, 0.0, z))
        prim["attributes"]["POSITION"] = append_accessor(j, buf, bytes(flat), 5126, "VEC3", len(pos), target=34962)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "paper_thin.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"paper-thin"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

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
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_06_neg_unrounded_sharp_edges_fails(self) -> None:
        j, buf_b = verify.parse_glb(verify.OUT_DIR / "belaying_pin.glb")
        buf = bytearray(buf_b)
        pos_b, nrm_b, uv0_b, uv1_b, idx_b, n_verts, n_idx = _make_unbeveled_cube_arrays()
        p_acc = append_accessor(j, buf, pos_b, 5126, "VEC3", n_verts, target=34962)
        n_acc = append_accessor(j, buf, nrm_b, 5126, "VEC3", n_verts, target=34962)
        u0_acc = append_accessor(j, buf, uv0_b, 5126, "VEC2", n_verts, target=34962)
        u1_acc = append_accessor(j, buf, uv1_b, 5126, "VEC2", n_verts, target=34962)
        i_acc = append_accessor(j, buf, idx_b, 5123, "SCALAR", n_idx, target=34963)
        for suffix in ("_LOD0", "_LOD1", "_LOD2"):
            prim = _find_mesh(j, suffix)["primitives"][0]
            prim["attributes"]["POSITION"] = p_acc
            prim["attributes"]["NORMAL"] = n_acc
            prim["attributes"]["TEXCOORD_0"] = u0_acc
            prim["attributes"]["TEXCOORD_1"] = u1_acc
            prim["indices"] = i_acc
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "unbeveled_cube.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"unrounded edges"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="unbeveled_cube")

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
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_08_neg_missing_texcoord1_fails(self) -> None:
        j, buf = self._clone_glb()
        del _find_mesh(j, "_LOD0")["primitives"][0]["attributes"]["TEXCOORD_1"]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "no_uv1.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing TEXCOORD_1"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_09_neg_floating_origin_min_y_fails(self) -> None:
        j, buf = self._clone_glb()
        for m in j["meshes"]:
            if not m["name"].endswith("_LOD0"):
                continue
            for prim in m["primitives"]:
                pos = verify.read_accessor(j, bytes(buf), prim["attributes"]["POSITION"])
                shifted = bytearray()
                for x, y, z in pos:
                    shifted.extend(struct.pack("<3f", x, y + 0.25, z))
                prim["attributes"]["POSITION"] = append_accessor(
                    j, buf, bytes(shifted), 5126, "VEC3", len(pos), target=34962
                )
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "floating.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"not grounded at min_y=0"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    # --- LOD budget & material-set negative cases ---

    def test_10_neg_lod_triangle_budget_exceeded_fails(self) -> None:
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

            n_v = len(pos) * copies
            n_i = len(idx) * copies
            prim["attributes"]["POSITION"] = append_accessor(j, buf, bytes(pos_b), 5126, "VEC3", n_v, target=34962)
            prim["attributes"]["NORMAL"] = append_accessor(j, buf, bytes(nrm_b), 5126, "VEC3", n_v, target=34962)
            prim["attributes"]["TEXCOORD_0"] = append_accessor(j, buf, bytes(uv0_b), 5126, "VEC2", n_v, target=34962)
            prim["attributes"]["TEXCOORD_1"] = append_accessor(j, buf, bytes(uv1_b), 5126, "VEC2", n_v, target=34962)
            prim["indices"] = append_accessor(j, buf, bytes(idx_b), 5125, "SCALAR", n_i, target=34963)
            with tempfile.TemporaryDirectory() as td:
                p = self._write_temp_glb(td, f"lod{lod}_over.glb", j, buf)
                with self.assertRaisesRegex(AssertionError, rf"LOD{lod} tris=.*out of"):
                    verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_11_neg_lod_material_mismatch_fails(self) -> None:
        j, buf = self._clone_glb()
        # Drop one material's mesh from LOD2
        j["meshes"] = [m for m in j["meshes"] if not (m["name"].endswith("_LOD2") and "iron" in m["name"])]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "lod_mat_mismatch.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"LOD material mismatch"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    # --- Surface, texture & metadata negative cases ---

    def test_12_neg_embedded_texture_fails(self) -> None:
        j, buf = self._clone_glb()
        j["images"][0]["bufferView"] = 0
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "embedded_tex.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"embedded texture forbidden"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_13_neg_wrong_texture_format_uri_fails(self) -> None:
        j, buf = self._clone_glb()
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "wrong_fmt.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"unexpected image URI"):
                verify.verify_glb(p, "astc", self.valid_surfaces, prop_name="cleat")

    def test_14_neg_unknown_shared_surface_fails(self) -> None:
        j, buf = self._clone_glb()
        j["materials"][0]["name"] = "surface:unobtainium"
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "bad_surf.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"unknown surface"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_15_neg_non_surface_material_prefix_fails(self) -> None:
        j, buf = self._clone_glb()
        j["materials"][0]["name"] = "custom_oak"
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "bad_prefix.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"must start with 'surface:'"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_16_neg_missing_extras_surface_fails(self) -> None:
        j, buf = self._clone_glb()
        j["materials"][0]["extras"].pop("surface", None)
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "no_extras_surf.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing extras\.surface"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_17_neg_missing_public_private_false_flag_fails(self) -> None:
        j, buf = self._clone_glb()
        root_idx = j["scenes"][0]["nodes"][0]
        j["nodes"][root_idx]["extras"]["private"] = True
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "private_node.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"missing private:false"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    def test_18_neg_uncooked_generator_fails(self) -> None:
        j, buf = self._clone_glb()
        j["asset"]["generator"] = "Khronos glTF Blender I/O"
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "uncooked.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"not cooked by tools/cooker"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="cleat")

    # --- Collision solids negative cases ---

    def test_19_neg_too_many_collision_hulls_fails(self) -> None:
        solids = [{"box": {"at": [0.0, 0.1, 0.0], "half": [0.05, 0.05, 0.05]}} for _ in range(13)]
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "too_many.solids.json"
            p.write_text(json.dumps(solids), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"expected 1\.\.12"):
                verify.verify_solids(p)

    def test_20_neg_flat_or_thin_collision_solid_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            p_box = Path(td) / "thin_box.solids.json"
            p_box.write_text(json.dumps([{"box": {"at": [0, 0, 0], "half": [0.1, 0.0005, 0.1]}}]), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"box too thin"):
                verify.verify_solids(p_box)

            p_hull = Path(td) / "flat_hull.solids.json"
            p_hull.write_text(
                json.dumps([{"hull": [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]}]),
                encoding="utf-8",
            )
            with self.assertRaisesRegex(AssertionError, r"hull flat"):
                verify.verify_solids(p_hull)

    # --- Cooker report, manifest, size & determinism negative cases ---

    def test_21_neg_cooker_report_failures_caught(self) -> None:
        base_rep = json.loads((verify.OUT_DIR / "cleat.report.json").read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as td:
            r1 = copy.deepcopy(base_rep)
            r1["largestMove"]["millimetres"] = 2.5
            p1 = Path(td) / "moved.report.json"
            p1.write_text(json.dumps(r1), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"vertex move"):
                verify.verify_report(p1, "cleat")

            r2 = copy.deepcopy(base_rep)
            r2["warnings"] = ["dropped UV channel"]
            p2 = Path(td) / "warn.report.json"
            p2.write_text(json.dumps(r2), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"cooker warnings"):
                verify.verify_report(p2, "cleat")

            r3 = copy.deepcopy(base_rep)
            r3["collisionShapes"] = 99
            p3 = Path(td) / "shapes.report.json"
            p3.write_text(json.dumps(r3), encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"collisionShapes"):
                verify.verify_report(p3, "cleat", expected_hulls=3)

    def test_22_neg_manifest_missing_astc_or_colliders_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            p1 = Path(td) / "no_astc.model.ron"
            p1.write_text('(gltf_path: "cleat.glb", colliders: Compound(parts: []))', encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"missing gltf_path_astc"):
                verify.verify_manifest(p1, "cleat")

            p2 = Path(td) / "no_colliders.model.ron"
            p2.write_text('(gltf_path: "cleat.glb", gltf_path_astc: "cleat.astc.glb", colliders: None)', encoding="utf-8")
            with self.assertRaisesRegex(AssertionError, r"missing baked Compound colliders"):
                verify.verify_manifest(p2, "cleat")

    def test_23_neg_size_budget_and_determinism_mismatch_caught(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "big.bin").write_bytes(b"\x00" * 5000)
            with self.assertRaisesRegex(AssertionError, r"exceeds"):
                verify.verify_committed_size(root, max_bytes=4096)

            pa = root / "a.bin"
            pb = root / "b.bin"
            pa.write_bytes(b"run-1")
            pb.write_bytes(b"run-2")
            with self.assertRaisesRegex(AssertionError, r"Determinism mismatch"):
                verify.verify_determinism_pair(pa, pb, "synthetic")

    def test_24_neg_bpy_live_watertight_rejects_open_mesh(self) -> None:
        try:
            import bpy  # noqa: F401
            import bmesh
            import common
        except ImportError:
            self.skipTest("bpy not installed in this Python interpreter")

        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=False, cap_tris=False, segments=8, radius1=0.1, radius2=0.1, depth=0.2)
        try:
            with self.assertRaisesRegex(ValueError, r"not watertight"):
                common.check_watertight_and_outward(bm, "open_cylinder")
        finally:
            bm.free()

    def test_25_neg_non_monotonic_lod_tris_fails(self) -> None:
        j, buf_b = verify.parse_glb(verify.OUT_DIR / "belaying_pin.glb")
        buf = bytearray(buf_b)
        m0 = _find_mesh(j, "_LOD0")
        m1 = _find_mesh(j, "_LOD1")
        # Swap LOD0 and LOD1 primitives so LOD0 has fewer tris than LOD1
        m0["primitives"], m1["primitives"] = m1["primitives"], m0["primitives"]
        with tempfile.TemporaryDirectory() as td:
            p = self._write_temp_glb(td, "non_mono.glb", j, buf)
            with self.assertRaisesRegex(AssertionError, r"non-monotonic LOD tris"):
                verify.verify_glb(p, "bc7", self.valid_surfaces, prop_name="belaying_pin")


if __name__ == "__main__":
    unittest.main()
