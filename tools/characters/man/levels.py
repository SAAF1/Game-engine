"""What the steps share that add detail levels to a man who is built already: `add_small`, `add_speck`, `add_middle`."""
import ctypes
import io
import json
import re
import struct

import numpy as np
from PIL import Image

TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)


def simplify(tri, pos, normal, uv, count, keep_edges=False):
    from meshoptimizer._loader import lib
    size, ptr, real, whole = ctypes.c_size_t, ctypes.POINTER, ctypes.c_float, ctypes.c_uint
    fn = lib.meshopt_simplifyWithAttributes  # the package leaves these undeclared, which breaks 64-bit sizes
    fn.restype = size
    fn.argtypes = [ptr(whole), ptr(whole), size, ptr(real), size, size, ptr(real), size, ptr(real), size, ptr(ctypes.c_ubyte), size, real, whole, ptr(real)]
    index = np.ascontiguousarray(tri.reshape(-1), np.uint32)
    pos = np.ascontiguousarray(pos, np.float32)
    att = np.ascontiguousarray(np.c_[normal, uv * 4], np.float32)
    weight = np.float32([0.1, 0.1, 0.1, 0.2, 0.2])
    out, off = np.zeros(len(index), np.uint32), real()
    p = lambda a, kind: a.ctypes.data_as(ptr(kind))
    n = fn(p(out, whole), p(index, whole), len(index), p(pos, real), len(pos), 12, p(att, real), 20, p(weight, real), 5, None, count * 3, 0.5, 8 + keep_edges, ctypes.byref(off))  # 8: drops loose bits
    return out[:n].reshape(-1, 3), off.value


class Model:
    """A glTF file in one piece, to read from and add to."""

    def __init__(self, data):
        n = struct.unpack("<I", data[12:16])[0]
        self.g, self.blob = json.loads(data[20 : 20 + n]), bytearray(data[28 + n :])

    def read(self, i):
        a = self.g["accessors"][i]
        v = self.g["bufferViews"][a["bufferView"]]
        kind, wide = TYPES[a["componentType"]], WIDE[a["type"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = v.get("byteStride", wide * np.dtype(kind).itemsize)
        raw = np.frombuffer(self.blob, np.uint8, step * (a["count"] - 1) + wide * np.dtype(kind).itemsize, start)
        rows = np.lib.stride_tricks.as_strided(raw, (a["count"], wide * np.dtype(kind).itemsize), (step, 1))
        return np.ascontiguousarray(rows).view(kind).reshape(a["count"], wide).copy()

    def store(self, values, like, target):
        self.blob.extend(b"\0" * (-len(self.blob) % 4))
        a = {k: like[k] for k in ("componentType", "type", "normalized") if k in like}
        a |= dict(bufferView=len(self.g["bufferViews"]), count=len(values))
        if a["type"] == "VEC3" and a["componentType"] == 5126:
            a |= dict(min=values.min(0).tolist(), max=values.max(0).tolist())
        self.g["bufferViews"].append(dict(buffer=0, byteOffset=len(self.blob), byteLength=values.nbytes, target=target))
        self.blob.extend(np.ascontiguousarray(values).tobytes())
        self.g["accessors"].append(a)
        return len(self.g["accessors"]) - 1

    def picture(self, i):
        v = self.g["bufferViews"][self.g["images"][self.g["textures"][i]["source"]]["bufferView"]]
        start = v.get("byteOffset", 0)
        return Image.open(io.BytesIO(self.blob[start : start + v["byteLength"]])).convert("RGB")

    def add_part(self, name, primitive, beside):
        """A node like `beside`, in the same place, that shows `primitive`."""
        g = self.g
        g["meshes"].append(dict(name=name.split("_LOD")[0], primitives=[primitive]))
        g["nodes"].append(dict({k: v for k, v in g["nodes"][beside].items() if k != "mesh"}, name=name, mesh=len(g["meshes"]) - 1))
        parents = {c: node for node in g["nodes"] for c in node.get("children", [])}
        (parents[beside]["children"] if beside in parents else g["scenes"][0]["nodes"]).append(len(g["nodes"]) - 1)

    def bytes(self):
        self.blob.extend(b"\0" * (-len(self.blob) % 4))
        self.g["buffers"][0]["byteLength"] = len(self.blob)
        text = json.dumps(self.g, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        head = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(self.blob))
        return head + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(self.blob), b"BIN\0") + bytes(self.blob)


def as_share(uv):
    """Texture coordinates that are stored as whole numbers go from 0 to 1."""
    return uv if uv.dtype == np.float32 else uv / np.iinfo(uv.dtype).max


def add_to_manifest(text, names, height):
    """Adds a level, and draws the one before it only from `height` up."""
    text, n = re.subn(r"min_screen_height: 0\.0\),\n", f"min_screen_height: {height}),\n        (nodes: {json.dumps(names)}, min_screen_height: 0.0),\n", text)
    assert n == 1
    return text



def write(add, levels, argv):
    """Runs a step on two files: <in.glb> <out.glb> <in.model.ron> <out.model.ron>. `levels`: the changed manifest."""
    source, target, manifest, new_manifest = argv
    data, names = add(open(source, "rb").read())
    text = levels(open(manifest).read(), names)
    with open(target, "wb") as file:
        file.write(data)
    with open(new_manifest, "w") as file:
        file.write(text)
