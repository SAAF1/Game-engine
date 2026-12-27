"""Writes standard glTF 2.0 (.glb): skinned parts, expression shapes, clips. Metres, y up."""
import io
import json
import struct

import cv2
import numpy as np

from .body import workshop_to_game

FLOAT, U16, U32, U8 = 5126, 5123, 5125, 5121


class Glb:
    def __init__(self):
        self.pictures = {}
        self.g = dict(asset=dict(version="2.0", generator="game-engine character workshop"), buffers=[], bufferViews=[],
                      accessors=[], nodes=[], meshes=[], materials=[], textures=[], images=[], skins=[], animations=[],
                      samplers=[dict(magFilter=9729, minFilter=9987, wrapS=10497, wrapT=10497)], scenes=[dict(nodes=[0])], scene=0)
        self.b = io.BytesIO()

    def view(self, data, target=None):
        while self.b.tell() % 4:
            self.b.write(b"\0")
        v = dict(buffer=0, byteOffset=self.b.tell(), byteLength=len(data))
        if target:
            v["target"] = target
        self.b.write(data)
        self.g["bufferViews"].append(v)
        return len(self.g["bufferViews"]) - 1

    def acc(self, a, kind, ctype=FLOAT, target=34962, norm=False, bounds=False):
        a = np.ascontiguousarray(a, {FLOAT: "<f4", U16: "<u2", U32: "<u4", U8: "u1"}[ctype])
        d = dict(bufferView=self.view(a.tobytes(), target), componentType=ctype, count=len(a), type=kind)
        if norm:
            d["normalized"] = True
        if bounds:
            d["min"], d["max"] = np.atleast_1d(a.min(0)).tolist(), np.atleast_1d(a.max(0)).tolist()
        self.g["accessors"].append(d)
        return len(self.g["accessors"]) - 1

    def uv(self, a):
        if a.min() < 0 or a.max() > 1:
            return self.acc(a, "VEC2")
        return self.acc(a * 65535 + 0.5, "VEC2", U16, norm=True)

    def sparse(self, a):
        """Shape offsets: only the points that move are stored."""
        i = np.where(np.abs(a).max(1) > 2e-6)[0]
        if len(i) == 0:
            i = np.array([0])
        d = dict(componentType=FLOAT, count=len(a), type="VEC3", min=np.minimum(a.min(0), 0).tolist(), max=np.maximum(a.max(0), 0).tolist())
        small = len(a) <= 65536
        d["sparse"] = dict(count=len(i), indices=dict(bufferView=self.view(i.astype("<u2" if small else "<u4").tobytes()), componentType=U16 if small else U32),
                           values=dict(bufferView=self.view(a[i].astype("<f4").tobytes())))
        self.g["accessors"].append(d)
        return len(self.g["accessors"]) - 1

    def picture(self, img, jpeg=False):
        """img: uint8 rgb(a), top row first."""
        a = img[..., ::-1] if img.shape[2] == 3 else img[..., [2, 1, 0, 3]]
        ok, data = cv2.imencode(".jpg", a, [cv2.IMWRITE_JPEG_QUALITY, 90]) if jpeg else cv2.imencode(".png", a, [cv2.IMWRITE_PNG_COMPRESSION, 4])
        data = data.tobytes()
        if data not in self.pictures:  # two materials may share one
            self.g["images"].append(dict(bufferView=self.view(data), mimeType="image/jpeg" if jpeg else "image/png"))
            self.g["textures"].append(dict(sampler=0, source=len(self.g["images"]) - 1))
            self.pictures[data] = len(self.g["textures"]) - 1
        return self.pictures[data]

    def save(self, path):
        while self.b.tell() % 4:
            self.b.write(b"\0")
        data = self.b.getvalue()
        self.g["buffers"] = [dict(byteLength=len(data))]
        g = {k: v for k, v in self.g.items() if v != []}
        j = json.dumps(g, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        with open(path, "wb") as fh:
            fh.write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(data)))
            fh.write(struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(data), b"BIN\0") + data)


def bytes4(w):
    """Four weights as bytes that still add up to one."""
    b = np.floor(w * 255 + 0.5).astype(int)
    b[np.arange(len(b)), b.argmax(1)] += 255 - b.sum(1)
    return b


def write(path, parts, skeleton, materials, clips=None, root="sailor", extras=None):
    """parts: list of dict(name, node?, material, pos, normal, uv, tri, joints, weights, color?, shapes?).
    skeleton: [(name, parent, position)] in workshop centimetres, no rotation at rest."""
    w = Glb()
    g = w.g
    names = [s[0] for s in skeleton]
    pos = {n: workshop_to_game(p) for n, _, p in skeleton}
    # he is built facing +X, as the games' clips are; the engine wants -Z ahead
    g["nodes"].append(dict(name=root, rotation=[0, 0.70710678, 0, 0.70710678], children=[]))
    if extras:
        g["nodes"][0]["extras"] = extras
    at = {n: i + 1 for i, n in enumerate(names)}
    for n, p, _ in skeleton:
        t = pos[n] - (pos[p] if p else 0)
        g["nodes"].append(dict(name=n, translation=[float(x) for x in t]))
    for n, p, _ in skeleton:
        node = g["nodes"][at[p] if p else 0]
        node.setdefault("children", []).append(at[n])
    ibm = np.tile(np.eye(4), (len(names), 1, 1))
    ibm[:, 3, :3] = [-pos[n] for n in names]  # column major
    g["skins"].append(dict(joints=[at[n] for n in names], skeleton=1, inverseBindMatrices=w.acc(ibm.reshape(-1, 16), "MAT4", target=None)))
    index = {}
    for name, m in materials.items():
        pbr = dict(metallicFactor=m.get("metallic", 1.0 if "orm" in m else 0.0), roughnessFactor=m.get("roughness", 1.0))
        d = dict(name=name, pbrMetallicRoughness=pbr)
        if "color" in m:
            pbr["baseColorTexture"] = dict(index=w.picture(m["color"], m.get("jpeg", False)))
        if "factor" in m:
            pbr["baseColorFactor"] = m["factor"]
        if "orm" in m:
            t = w.picture(m["orm"], m.get("jpeg", False))
            pbr["metallicRoughnessTexture"] = dict(index=t)
            d["occlusionTexture"] = dict(index=t)
        if "normal" in m:
            d["normalTexture"] = dict(index=w.picture(m["normal"], m.get("jpeg", False)))
        if m.get("mask"):
            d |= dict(alphaMode="MASK", alphaCutoff=m["mask"])
        if m.get("blend"):
            d["alphaMode"] = "BLEND"
        if m.get("double"):
            d["doubleSided"] = True
        if "extras" in m:
            d["extras"] = m["extras"]
        index[name] = len(g["materials"])
        g["materials"].append(d)
    for p in parts:
        lines = None
        if "way" in p and not p.get("shapes"):
            # single hairs go in as lines, each point once: a third of the bytes. The engine makes ribbons of them
            first = p["tri"][:, 1] == p["tri"][:, 0] + 1
            lines = p["tri"][first][:, [0, 2]] // 2
            p = {k: v[::2] if k in ("pos", "normal", "uv", "color", "own", "joints", "weights") else v for k, v in p.items() if k != "way"}
        a = dict(POSITION=w.acc(workshop_to_game(p["pos"]), "VEC3", bounds=True),
                 NORMAL=w.acc(workshop_to_game(p["normal"]) * 100, "VEC3"), TEXCOORD_0=w.uv(p["uv"]),
                 JOINTS_0=w.acc(p["joints"], "VEC4", U8), WEIGHTS_0=w.acc(bytes4(p["weights"]), "VEC4", U8, norm=True))
        if "way" in p:
            # single hairs: which way each runs, and which edge of the ribbon this is
            a["TANGENT"] = w.acc(np.c_[workshop_to_game(p["way"][:, :3]) * 100, p["way"][:, 3]], "VEC4")
        if "color" in p:
            # hair cards carry a number of their own, 0 to 1, in the top tenth of alpha
            alpha = 1 - 0.1 * p["own"] if "own" in p else np.ones(len(p["pos"]))
            a["COLOR_0"] = w.acc(np.c_[np.clip(p["color"], 0, 1), alpha] * 65535 + 0.5, "VEC4", U16, norm=True)
        prim = dict(attributes=a, material=index[p["material"]],
                    indices=w.acc((p["tri"] if lines is None else lines).reshape(-1), "SCALAR", U32 if len(p["pos"]) > 65535 else U16, 34963))
        if lines is not None:
            prim["mode"] = 1
        mesh = dict(name=p["name"], primitives=[prim])
        if p.get("shapes"):
            prim["targets"] = [dict(POSITION=w.sparse(workshop_to_game(d))) for d in p["shapes"].values()]
            mesh["weights"] = [0.0] * len(p["shapes"])
            mesh["extras"] = dict(targetNames=list(p["shapes"]))
        g["meshes"].append(mesh)
        g["nodes"][0]["children"].append(len(g["nodes"]))
        g["nodes"].append(dict(name=p.get("node", p["name"]), mesh=len(g["meshes"]) - 1, skin=0))
    for c in clips or []:
        ch, sm = [], []
        times = {}
        for bone, path_, t, val in c["channels"]:
            if bone not in at:
                continue
            k = t.tobytes()
            if k not in times:
                times[k] = w.acc(t.reshape(-1), "SCALAR", target=None, bounds=True)
            sm.append(dict(input=times[k], output=w.acc(val, "VEC4" if path_ == "rotation" else "VEC3", target=None), interpolation="LINEAR"))
            ch.append(dict(sampler=len(sm) - 1, target=dict(node=at[bone], path=path_)))
        g["animations"].append(dict(name=c["name"], channels=ch, samplers=sm, extras=c.get("extras", {})))
    w.save(path)


def read_clips(path, names):
    """Clips from a glTF file, by bone name."""
    from .body import read_glb
    g, b = read_glb(path)

    def get(i):
        a = g["accessors"][i]
        v = g["bufferViews"][a["bufferView"]]
        n = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(b, "<f4", a["count"] * n, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, n).copy()
    out = []
    for a in g["animations"]:
        if a["name"] in names:
            ch = [(g["nodes"][c["target"]["node"]]["name"], c["target"]["path"], get(a["samplers"][c["sampler"]]["input"])[:, 0],
                   get(a["samplers"][c["sampler"]]["output"])) for c in a["channels"]]
            out.append(dict(name=a["name"], channels=ch, extras=a.get("extras", {})))
    return sorted(out, key=lambda c: names.index(c["name"]))
