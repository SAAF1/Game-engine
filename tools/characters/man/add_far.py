"""Adds a last detail level to a man who is built already, for shadows and for a crowd further off:
python -m man.add_far <in.glb> <out.glb> <in.model.ron> <out.model.ron>.

About 2,800 triangles in 11 parts, instead of 9,900 in 17. What is smaller than a pixel there is left out."""
import ctypes
import json
import re
import struct
import sys

import numpy as np

LEVEL = "_LOD4"
# Share of the picture's height below which it is drawn: about 180 pixels from head to foot in a picture of 1440 lines.
FROM = 0.15
# Of each part: the level it is made from, and its triangles.
PARTS = dict(face=(2, 260), neck=(2, 40), eye_r=(3, 16), eye_l=(3, 16), body=(2, 330), kerchief=(2, 90), shirt=(3, 600), shirt_back=(2, 80), trousers=(1, 330))
# Of the flat cards of hair: how many of the last level's are kept, and how much wider they get.
CARDS = dict(hair=(0.24, 1.7), beard=(0.2, 2.1))
TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)


def simplify(tri, pos, normal, uv, count):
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
    n = fn(p(out, whole), p(index, whole), len(index), p(pos, real), len(pos), 12, p(att, real), 20, p(weight, real), 5, None, count * 3, 0.5, 8, ctypes.byref(off))  # 8: drops loose bits
    return out[:n].reshape(-1, 3), off.value


def thin_out(tri, pos, share, wider):
    """Keeps some of the cards. Each is a strip of quads whose corners come in pairs across it."""
    island = np.arange(len(pos))
    while True:
        low = island[tri].min(1)
        new = island.copy()
        for k in range(3):
            np.minimum.at(new, tri[:, k], low)
        if (new == island).all():
            break
        island = new
    ids = np.unique(island[tri])
    keep = np.random.default_rng(7).permutation(ids)[: int(len(ids) * share)]
    pos = pos.copy()
    for i in keep:
        a = np.where(island == i)[0]
        assert len(a) % 2 == 0 and (np.diff(a) == 1).all()
        left, right = pos[a[::2]], pos[a[1::2]]
        mid = (left + right) / 2
        pos[a[::2]], pos[a[1::2]] = mid + (left - mid) * wider, mid + (right - mid) * wider
    return tri[np.isin(island[tri[:, 0]], keep)], pos


def add(data):
    n = struct.unpack("<I", data[12:16])[0]
    g, blob = json.loads(data[20 : 20 + n]), bytearray(data[28 + n :])

    def read(i):
        a = g["accessors"][i]
        v = g["bufferViews"][a["bufferView"]]
        kind, wide = TYPES[a["componentType"]], WIDE[a["type"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = v.get("byteStride", wide * np.dtype(kind).itemsize)
        raw = np.frombuffer(blob, np.uint8, step * (a["count"] - 1) + wide * np.dtype(kind).itemsize, start)
        rows = np.lib.stride_tricks.as_strided(raw, (a["count"], wide * np.dtype(kind).itemsize), (step, 1))
        return np.ascontiguousarray(rows).view(kind).reshape(a["count"], wide).copy()

    def store(values, like, target):
        blob.extend(b"\0" * (-len(blob) % 4))
        a = {k: like[k] for k in ("componentType", "type", "normalized") if k in like}
        a |= dict(bufferView=len(g["bufferViews"]), count=len(values))
        if a["type"] == "VEC3" and a["componentType"] == 5126:
            a |= dict(min=values.min(0).tolist(), max=values.max(0).tolist())
        g["bufferViews"].append(dict(buffer=0, byteOffset=len(blob), byteLength=values.nbytes, target=target))
        blob.extend(np.ascontiguousarray(values).tobytes())
        g["accessors"].append(a)
        return len(g["accessors"]) - 1

    nodes = {node.get("name"): i for i, node in enumerate(g["nodes"])}
    assert not any(name and name.endswith(LEVEL) for name in nodes), "he has this level already"
    parents = {c: node for node in g["nodes"] for c in node.get("children", [])}
    roots = g["scenes"][0]["nodes"]
    names, total = [], 0
    for name in [*PARTS, *CARDS]:
        source = nodes[f"{name}_LOD{PARTS[name][0] if name in PARTS else 3}"]
        node = g["nodes"][source]
        part = g["meshes"][node["mesh"]]["primitives"][0]
        like = {k: g["accessors"][i] for k, i in part["attributes"].items()}
        values = {k: read(i) for k, i in part["attributes"].items()}
        tri = read(part["indices"]).reshape(-1, 3).astype(np.int64)
        before = len(tri)
        off = 0
        if name in PARTS:
            uv = values["TEXCOORD_0"]
            if uv.dtype != np.float32:  # stored as whole numbers from 0 to 1
                uv = uv / np.iinfo(uv.dtype).max
            tri, off = simplify(tri, values["POSITION"], values["NORMAL"], uv, PARTS[name][1])
        else:
            tri, values["POSITION"] = thin_out(tri, values["POSITION"], *CARDS[name])
        use, inverse = np.unique(tri, return_inverse=True)
        total += len(tri)
        print(f"{name}: {before} -> {len(tri)} triangles, {len(use)} corners, off by {off:.4f}")
        made = dict(attributes={k: store(v[use], like[k], 34962) for k, v in values.items()}, material=part["material"])
        made["indices"] = store(inverse.reshape(-1, 1).astype(np.uint16), dict(componentType=5123, type="SCALAR"), 34963)
        g["meshes"].append(dict(name=name, primitives=[made]))
        g["nodes"].append(dict({k: v for k, v in node.items() if k != "mesh"}, name=name + LEVEL, mesh=len(g["meshes"]) - 1))
        (parents[source]["children"] if source in parents else roots).append(len(g["nodes"]) - 1)
        names.append(name + LEVEL)
    print(f"{total} triangles")
    blob.extend(b"\0" * (-len(blob) % 4))
    g["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    head = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
    return head + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob), names


def add_to_manifest(text, names):
    text, n = re.subn(r"min_screen_height: 0\.0\),\n", f"min_screen_height: {FROM}),\n        (nodes: {json.dumps(names)}, min_screen_height: 0.0),\n", text)
    assert n == 1
    return text


if __name__ == "__main__":
    source, target, manifest, new_manifest = sys.argv[1:]
    data, names = add(open(source, "rb").read())
    text = add_to_manifest(open(manifest).read(), names)
    with open(target, "wb") as file:
        file.write(data)
    with open(new_manifest, "w") as file:
        file.write(text)
