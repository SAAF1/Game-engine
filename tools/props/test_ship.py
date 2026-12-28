#!/usr/bin/env python3
"""Automated verification + explicit damaged-mesh negative tests for Batch 3 Ship Hero Fittings.

Usage:
    /home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_ship.py -v
"""

from __future__ import annotations

from collections import defaultdict
import copy
import json
import math
import struct
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SURFACES_DIR = REPO_ROOT / "assets" / "surfaces"
OUT_DIR = HERE / "out"
RECIPES_DIR = HERE / "ship" / "recipes"

SHIP_PROPS = [
    "ships_bell",
    "wheel",
    "binnacle",
    "capstan",
    "pump",
    "boat_on_chocks",
    "boat_hook",
]

LOD_LIMITS = {0: 6000, 1: 1500, 2: 300}
MAX_HULLS = 12
MAX_COMMITTED_BYTES = 3_000_000
MIN_THICKNESS_M = 0.004
MAX_SHARP_EDGE_RATIO = 0.18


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


def write_glb(path: Path, gltf_json: dict, bin_buf: bytes) -> Path:
    j_bytes = json.dumps(gltf_json, separators=(",", ":")).encode("utf-8")
    j_bytes += b" " * ((4 - (len(j_bytes) % 4)) % 4)
    b_bytes = bin_buf + (b"\x00" * ((4 - (len(bin_buf) % 4)) % 4))
    total_len = 12 + 8 + len(j_bytes) + 8 + len(b_bytes)
    hdr = struct.pack("<III", 0x46546C67, 2, total_len)
    j_hdr = struct.pack("<II", len(j_bytes), 0x4E4F534A)
    b_hdr = struct.pack("<II", len(b_bytes), 0x004E4942)
    path.write_bytes(hdr + j_hdr + j_bytes + b_hdr + b_bytes)
    return path


def read_accessor(j: dict, buf: bytes, acc_idx: int) -> list:
    acc = j["accessors"][acc_idx]
    bv = j["bufferViews"][acc["bufferView"]]
    fmt_map = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
    size_map = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}
    ncomp_map = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    ch = fmt_map[acc["componentType"]]
    ncomp = ncomp_map[acc["type"]]
    elem_size = size_map[acc["componentType"]] * ncomp
    stride = bv.get("byteStride", elem_size)
    base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    out = []
    for i in range(acc["count"]):
        vals = struct.unpack_from(f"<{ncomp}{ch}", buf, base + i * stride)
        out.append(vals[0] if ncomp == 1 else vals)
    return out


def verify_glb(path: Path, expected_fmt: str, valid_surfaces: set[str]) -> dict[int, int]:
    j, buf = parse_glb(path)
    assert j.get("asset", {}).get("generator") == "Game-engine tools/cooker", f"{path.name}: not cooked by tools/cooker"

    scenes = j.get("scenes", [])
    assert scenes, f"{path.name}: missing scene"
    for root_idx in scenes[0].get("nodes", []):
        node = j["nodes"][root_idx]
        assert node.get("extras", {}).get("private") is False, f"{path.name}: missing private:false"

    images = j.get("images", [])
    assert images, f"{path.name}: missing linked surface images"
    for img in images:
        assert "bufferView" not in img, f"{path.name}: embedded texture forbidden"
        uri = img.get("uri", "")
        assert uri.startswith("../surfaces/") and uri.endswith(f".{expected_fmt}.ktx2"), f"{path.name}: bad image URI {uri}"
        assert img.get("mimeType") == "image/ktx2", f"{path.name}: bad mimeType"

    for mat in j.get("materials", []):
        mname = mat.get("name", "")
        assert mname.startswith("surface:"), f"{path.name}: material '{mname}' must start with surface:"
        base = mname.split(":", 1)[1].split("/", 1)[0]
        assert base in valid_surfaces, f"{path.name}: unknown surface '{base}'"
        assert "surface" in mat.get("extras", {}), f"{path.name}: material '{mname}' missing extras.surface"

    lod_tris = {0: 0, 1: 0, 2: 0}
    lod_mats: dict[int, set[str]] = {0: set(), 1: set(), 2: set()}
    lod0_sharp = 0
    lod0_total_edges = 0

    for mesh in j.get("meshes", []):
        mname = mesh["name"]
        assert mname[-5:-1] == "_LOD" and mname[-1] in "012", f"{path.name}: bad mesh name {mname}"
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

            for aname, arr in (("POSITION", pos), ("NORMAL", nrm), ("TEXCOORD_0", uv0), ("TEXCOORD_1", uv1)):
                for vec in arr:
                    if not all(math.isfinite(x) for x in vec):
                        raise AssertionError(f"{path.name}:{mname} non-finite {aname}")

            xs = [p[0] for p in pos]
            ys = [p[1] for p in pos]
            zs = [p[2] for p in pos]
            min_span = min(max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))
            assert min_span >= MIN_THICKNESS_M, f"{path.name}:{mname} paper-thin ({min_span:.5f} m)"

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
            for t in range(0, len(idx), 3):
                ia, ib, ic = idx[t], idx[t + 1], idx[t + 2]
                pa, pb, pc = pos[ia], pos[ib], pos[ic]
                ux, uy, uz = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
                vx, vy, vz = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
                fnx = uy * vz - uz * vy
                fny = uz * vx - ux * vz
                fnz = ux * vy - uy * vx
                flen = math.sqrt(fnx * fnx + fny * fny + fnz * fnz)
                if flen > 1e-12:
                    fn = (fnx / flen, fny / flen, fnz / flen)
                else:
                    fn = (0.0, 1.0, 0.0)
                qa, qb, qc = qidx[ia], qidx[ib], qidx[ic]
                for e0, e1 in ((qa, qb), (qb, qc), (qc, qa)):
                    if e0 != e1:
                        edge = (e0, e1) if e0 < e1 else (e1, e0)
                        edge_faces[edge].append(fn)

            boundary = sum(1 for fs in edge_faces.values() if len(fs) == 1)
            assert boundary == 0, f"{path.name}:{mname} not watertight ({boundary} open boundary edges)"

            if lod == 0:
                for fs in edge_faces.values():
                    if len(fs) == 2:
                        dot = max(-1.0, min(1.0, sum(a * b for a, b in zip(fs[0], fs[1]))))
                        lod0_total_edges += 1
                        if math.degrees(math.acos(dot)) >= 75.0:
                            lod0_sharp += 1

            lod_tris[lod] += len(idx) // 3
            mat_name = j["materials"][prim["material"]]["name"]
            lod_mats[lod].add(mat_name)

    for lod, limit in LOD_LIMITS.items():
        assert 0 < lod_tris[lod] <= limit, f"{path.name}: LOD{lod} tris {lod_tris[lod]} outside (0, {limit}]"
    assert lod_mats[0] == lod_mats[1] == lod_mats[2], f"{path.name}: mismatched LOD material sets {lod_mats}"
    if lod0_total_edges > 0:
        sharp_ratio = lod0_sharp / lod0_total_edges
        assert sharp_ratio <= MAX_SHARP_EDGE_RATIO, f"{path.name}: too many sharp edges ({sharp_ratio:.1%} > {MAX_SHARP_EDGE_RATIO:.1%})"
    return lod_tris


def verify_solids(path: Path) -> int:
    solids = json.loads(path.read_text(encoding="utf-8"))
    assert 1 <= len(solids) <= MAX_HULLS, f"{path.name}: {len(solids)} solids outside [1, {MAX_HULLS}]"
    for i, s in enumerate(solids):
        if "box" in s:
            half = s["box"]["half"]
            assert len(half) == 3 and all(h * 2.0 >= MIN_THICKNESS_M for h in half), f"{path.name}[{i}]: thin box {half}"
        elif "hull" in s:
            pts = s["hull"]
            assert len(pts) >= 4, f"{path.name}[{i}]: hull needs >= 4 points"
            spans = [max(p[k] for p in pts) - min(p[k] for p in pts) for k in range(3)]
            assert all(sp >= MIN_THICKNESS_M for sp in spans), f"{path.name}[{i}]: flat hull {spans}"
        else:
            raise AssertionError(f"{path.name}[{i}]: unknown solid schema")
    return len(solids)


def ship_committed_bytes() -> int:
    total = 0
    for p in HERE.rglob("*"):
        if not p.is_file() or "__pycache__" in p.parts:
            continue
        rel = p.relative_to(HERE)
        is_ship = (
            rel.parts[0] == "ship"
            or p.name in ("make_ship.py", "test_ship.py", "README-ship.md", "ship_lineup.jpg", "ship_closeups.jpg")
            or (rel.parts[0] == "out" and any(p.name.startswith(f"{name}.") for name in SHIP_PROPS))
        )
        if is_ship:
            total += p.stat().st_size
    return total


class TestShipProps(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.valid_surfaces = {p.name.replace(".surface.json", "") for p in SURFACES_DIR.glob("*.surface.json")}

    def test_all_7_ship_props_pass_gates(self) -> None:
        for name in SHIP_PROPS:
            bc7 = verify_glb(OUT_DIR / f"{name}.glb", "bc7", self.valid_surfaces)
            astc = verify_glb(OUT_DIR / f"{name}.astc.glb", "astc", self.valid_surfaces)
            self.assertEqual(bc7, astc)
            hulls = verify_solids(RECIPES_DIR / f"{name}.solids.json")
            self.assertTrue(1 <= hulls <= MAX_HULLS)
            report = json.loads((OUT_DIR / f"{name}.report.json").read_text(encoding="utf-8"))
            self.assertEqual(report.get("warnings", []), [], f"{name}: cooker warnings")
            ron_text = (OUT_DIR / f"{name}.model.ron").read_text(encoding="utf-8")
            self.assertIn("lods:", ron_text, f"{name}: missing lods in model.ron")
            self.assertTrue((RECIPES_DIR / f"{name}.cook.json").exists())

    def test_previews_and_size_budget(self) -> None:
        for img_name in ("ship_lineup.jpg", "ship_closeups.jpg"):
            p = HERE / img_name
            self.assertTrue(p.exists() and p.stat().st_size > 15_000, f"missing/tiny preview {p}")
        total = ship_committed_bytes()
        self.assertLessEqual(total, MAX_COMMITTED_BYTES, f"Ship committed size {total} > {MAX_COMMITTED_BYTES}")

    # --- Explicit damaged-mesh / broken-data negative tests ---

    def _clone_bell(self, tmp: Path) -> tuple[dict, bytearray, Path]:
        j, b = parse_glb(OUT_DIR / "ships_bell.glb")
        return copy.deepcopy(j), bytearray(b), tmp / "bad.glb"

    def test_damaged_embedded_texture_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            j["images"][0]["bufferView"] = 0
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "embedded texture"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_unknown_surface_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            j["materials"][0]["name"] = "surface:unobtanium"
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "unknown surface"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_non_watertight_hole_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            # Truncate 3 indices (delete 1 triangle) from the first LOD0 primitive -> open hole!
            acc = j["accessors"][j["meshes"][0]["primitives"][0]["indices"]]
            acc["count"] -= 3
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "not watertight"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_nan_vertex_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            pos_acc = j["accessors"][j["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]
            bv = j["bufferViews"][pos_acc["bufferView"]]
            off = bv.get("byteOffset", 0) + pos_acc.get("byteOffset", 0)
            struct.pack_into("<f", b, off, float("nan"))
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "non-finite POSITION"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_paper_thin_mesh_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            pos_acc = j["accessors"][j["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]
            bv = j["bufferViews"][pos_acc["bufferView"]]
            off = bv.get("byteOffset", 0) + pos_acc.get("byteOffset", 0)
            stride = bv.get("byteStride", 12)
            for i in range(pos_acc["count"]):
                struct.pack_into("<f", b, off + i * stride + 4, 0.0)  # flatten Y to 0 mm
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "paper-thin"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_lod_material_mismatch_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            # Drop one LOD2 mesh primitive material mismatch by assigning material 0 across mismatch
            j["meshes"] = [m for m in j["meshes"] if not m["name"].endswith("_LOD2")] + [j["meshes"][-1]]
            # Verify lod2 material mismatch or empty check fires
            m_lod2 = j["meshes"][-1]
            m_lod2["primitives"][0]["material"] = (m_lod2["primitives"][0]["material"] + 1) % len(j["materials"])
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "mismatched LOD material"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_colliders_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            # 13 solids > MAX_HULLS
            too_many = td_p / "many.solids.json"
            too_many.write_text(json.dumps([{"box": {"at": [0, 0.1, 0], "half": [0.1, 0.1, 0.1]}}] * 13))
            with self.assertRaisesRegex(AssertionError, "outside \\[1, 12\\]"):
                verify_solids(too_many)
            # Paper-thin box solid
            thin = td_p / "thin.solids.json"
            thin.write_text(json.dumps([{"box": {"at": [0, 0.1, 0], "half": [0.1, 0.001, 0.1]}}]))
            with self.assertRaisesRegex(AssertionError, "thin box"):
                verify_solids(thin)

    def test_damaged_lod_over_budget_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            # Inflate LOD2 index count > 300 tris by duplicating existing LOD2 primitives inside the JSON
            lod2_mesh = next(m for m in j["meshes"] if m["name"].endswith("_LOD2"))
            lod2_mesh["primitives"] = lod2_mesh["primitives"] * 12
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "LOD2 tris"):
                verify_glb(out, "bc7", self.valid_surfaces)

    def test_damaged_sharp_unbeveled_cube_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            j, b, out = self._clone_bell(Path(td))
            s = 0.08
            faces = [
                ([(-s, -s, s), (s, -s, s), (s, s, s), (-s, s, s)], (0, 0, 1)),
                ([(s, -s, -s), (-s, -s, -s), (-s, s, -s), (s, s, -s)], (0, 0, -1)),
                ([(s, -s, s), (s, -s, -s), (s, s, -s), (s, s, s)], (1, 0, 0)),
                ([(-s, -s, -s), (-s, -s, s), (-s, s, s), (-s, s, -s)], (-1, 0, 0)),
                ([(-s, s, s), (s, s, s), (s, s, -s), (-s, s, -s)], (0, 1, 0)),
                ([(-s, -s, -s), (s, -s, -s), (s, -s, s), (-s, -s, s)], (0, -1, 0)),
            ]
            pos_raw, nrm_raw, uv_raw, idx_raw = bytearray(), bytearray(), bytearray(), bytearray()
            for fi, (verts, n) in enumerate(faces):
                for vx, vy, vz in verts:
                    pos_raw.extend(struct.pack("<fff", vx, vy, vz))
                    nrm_raw.extend(struct.pack("<fff", *n))
                    uv_raw.extend(struct.pack("<ff", 0.0, 0.0))
                b0 = fi * 4
                idx_raw.extend(struct.pack("<HHHHHH", b0, b0 + 1, b0 + 2, b0, b0 + 2, b0 + 3))

            def add(raw: bytes, ctype: int, atype: str, count: int) -> int:
                pad = (4 - (len(b) % 4)) % 4
                b.extend(b"\x00" * pad)
                off = len(b)
                b.extend(raw)
                j["buffers"][0]["byteLength"] = len(b)
                bv_i = len(j["bufferViews"])
                j["bufferViews"].append({"buffer": 0, "byteOffset": off, "byteLength": len(raw)})
                acc_i = len(j["accessors"])
                j["accessors"].append({"bufferView": bv_i, "componentType": ctype, "count": count, "type": atype})
                return acc_i

            p_a, n_a, u_a, i_a = add(bytes(pos_raw), 5126, "VEC3", 24), add(bytes(nrm_raw), 5126, "VEC3", 24), add(bytes(uv_raw), 5126, "VEC2", 24), add(bytes(idx_raw), 5123, "SCALAR", 36)
            j["meshes"] = [
                {
                    "name": f"iron_LOD{lod}",
                    "primitives": [{
                        "attributes": {"POSITION": p_a, "NORMAL": n_a, "TEXCOORD_0": u_a, "TEXCOORD_1": u_a},
                        "indices": i_a,
                        "material": 0,
                    }],
                }
                for lod in (0, 1, 2)
            ]
            # Restrict material check consistency across all LODs to material 0
            j["materials"] = [j["materials"][0]]
            write_glb(out, j, bytes(b))
            with self.assertRaisesRegex(AssertionError, "too many sharp edges"):
                verify_glb(out, "bc7", self.valid_surfaces)


if __name__ == "__main__":
    unittest.main()
