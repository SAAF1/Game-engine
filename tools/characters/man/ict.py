"""ICT-FaceKit (MIT): the head, eyes, teeth, lashes, 100 identity modes and 53 expressions."""
import json
from functools import lru_cache

import numpy as np

from .paths import CACHE, ICT

# Vertex and face ranges from the ICT-FaceKit README, end exclusive.
VERTS = {
    "face": (0, 9409), "neck": (9409, 11248), "mouth": (11248, 13294),
    "socket_l": (13294, 13678), "socket_r": (13678, 14062), "gums": (14062, 17039),
    "teeth": (17039, 21451), "sclera_l": (21451, 22221), "iris_l": (22221, 23021),
    "sclera_r": (23021, 23791), "iris_r": (23791, 24591), "tear_l": (24591, 24795),
    "tear_r": (24795, 24999), "blend_l": (24999, 25023), "blend_r": (25023, 25047),
    "occl_l": (25047, 25199), "occl_r": (25199, 25351), "lash_l": (25351, 26035),
    "lash_r": (26035, 26719),
}
SKIN = 11248  # face and neck
EXPRESSIONS = None


def _read_obj(path, full=False):
    v, vt, faces, fuv, mats = [], [], [], [], []
    mat = ""
    with open(path) as fh:
        for line in fh:
            if line.startswith("v "):
                v.append(line.split()[1:4])
            elif not full:
                if line.startswith("vt ") or line.startswith("f "):
                    break
            elif line.startswith("vt "):
                vt.append(line.split()[1:3])
            elif line.startswith("usemtl"):
                mat = line.split()[1]
            elif line.startswith("f "):
                parts = [p.split("/") for p in line.split()[1:]]
                faces.append([int(p[0]) - 1 for p in parts])
                fuv.append([int(p[1]) - 1 for p in parts])
                mats.append(mat)
    return np.array(v, np.float64), np.array(vt, np.float64), faces, fuv, mats


@lru_cache(1)
def load():
    """dict(neutral, ident[100,N,3], expr[53,N,3], names, faces, fuv, uv, mats). Cached on disk."""
    cache = CACHE / "ict.npz"
    if not cache.exists():
        cache.parent.mkdir(parents=True, exist_ok=True)
        names = json.loads((ICT / "FaceXModel/vertex_indices.json").read_text())["expressions"]
        v, uv, faces, fuv, mats = _read_obj(ICT / "FaceXModel/generic_neutral_mesh.obj", True)
        ident = np.stack([_read_obj(ICT / f"FaceXModel/identity{i:03d}.obj")[0] - v for i in range(100)])
        expr = np.stack([_read_obj(ICT / f"FaceXModel/{n}.obj")[0] - v for n in names])
        pad = lambda fs: np.array([f + [-1] * (4 - len(f)) for f in fs], np.int32)
        np.savez(cache, neutral=v, ident=ident.astype(np.float32), expr=expr.astype(np.float32),
                 names=np.array(names), faces=pad(faces), fuv=pad(fuv), uv=uv, mats=np.array(mats))
    return dict(np.load(cache))


def triangles(faces):
    """Quads (-1 padded) to triangles."""
    a = faces[:, [0, 1, 2]]
    b = faces[faces[:, 3] >= 0][:, [0, 2, 3]]
    return np.concatenate([a, b])


def normals(v, tri):
    n = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    out = np.zeros_like(v)
    for k in range(3):
        np.add.at(out, tri[:, k], n)
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)
