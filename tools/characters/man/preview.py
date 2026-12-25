"""Look at a built man in Cycles: python -m man.preview <built dir> <out.png> [--clip walk --at 0.4] [--views ...].

Good for quick looks. Bevy is the judge."""
import argparse
import pickle
from pathlib import Path

import numpy as np

from . import look
from .body import game_to_workshop
from .paths import guard


def quat(q):
    x, y, z, w = np.moveaxis(q, -1, 0)
    return np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), 2 * (x * y + z * w), 1 - 2 * (x * x + z * z),
                     2 * (y * z - x * w), 2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], -1).reshape(q.shape[:-1] + (3, 3))


G = np.array([[0, 0, -1.0], [0, 1, 0], [1, 0, 0]])  # game axes -> workshop axes


def pose(sk, clip, t):
    """World matrices (rotation, translation in workshop cm) of every joint of a clip at time t."""
    rest = {n: p for n, _, p in sk}
    rot, tr = {}, {}
    for bone, path, ts, val in clip["channels"]:
        i = np.clip(np.searchsorted(ts, t) - 1, 0, len(ts) - 2)
        k = np.clip((t - ts[i]) / max(ts[i + 1] - ts[i], 1e-6), 0, 1)
        a, b = val[i], val[i + 1]
        if path == "rotation":
            if a @ b < 0:
                b = -b
            q = a * (1 - k) + b * k
            rot[bone] = G @ quat(q / np.linalg.norm(q)) @ G.T
        else:
            tr[bone] = game_to_workshop(a * (1 - k) + b * k)
    out = {}
    for n, p, x in sk:
        loc = tr.get(n, x - (rest[p] if p else 0))
        R = rot.get(n, np.eye(3))
        if p:
            Rp, Tp = out[p]
            out[n] = (Rp @ R, Rp @ loc + Tp)
        else:
            out[n] = (R, loc)
    return out


def skinned(part, sk, M, shapes=None):
    names = [s[0] for s in sk]
    rest = np.array([s[2] for s in sk])
    R, T = np.stack([M[n][0] for n in names]), np.stack([M[n][1] for n in names])
    p = part["pos"].astype(float)
    for n, x in (shapes or {}).items():
        if n in (part.get("shapes") or {}):
            p = p + x * part["shapes"][n]
    j, w = part["joints"], part["weights"]
    q = np.einsum("nkij,nkj->nki", R[j], p[:, None] - rest[j]) + T[j]
    r = np.einsum("nkij,nj->nki", R[j], part["normal"])
    return (q * w[..., None]).sum(1), (r * w[..., None]).sum(1)


def load(dirname, *outputs):
    """A built man, if he may be read from there and pictures of him may go to `outputs`."""
    d = pickle.loads((Path(dirname) / "cache/man.pkl").read_bytes())
    guard(d.get("private", True), dirname, *outputs)
    return d


def build(d, M=None, shapes=None, gray=False, offset=(0, 90, 0), tmp="/tmp"):
    import bpy
    import cv2
    mats = {}

    def image(x, name, data=False):
        f = f"{tmp}/{name}.png"
        cv2.imwrite(f, x[..., ::-1] if x.shape[2] == 3 else x[..., [2, 1, 0, 3]])
        im = bpy.data.images.load(f)
        if data:
            im.colorspace_settings.name = "Non-Color"
        return im
    for k, m in d["mat"].items():
        mat = bpy.data.materials.new(k)
        mat.use_nodes = True
        nt = mat.node_tree
        b = nt.nodes["Principled BSDF"]
        kind = m.get("extras", {}).get("kind")
        b.inputs["Roughness"].default_value = m.get("roughness", 0.5)
        if kind in ("hair", "mouth"):
            a = nt.nodes.new("ShaderNodeAttribute")
            a.attribute_name = "Col"
            src = a.outputs["Color"]
            if kind == "hair":
                t = nt.nodes.new("ShaderNodeTexImage")
                t.image = image(m["color"], k)
                x = nt.nodes.new("ShaderNodeVectorMath")
                x.operation = "MULTIPLY"
                nt.links.new(t.outputs[0], x.inputs[0])
                nt.links.new(src, x.inputs[1])
                src = x.outputs[0]
                nt.links.new(t.outputs[1], b.inputs["Alpha"])
            nt.links.new(src, b.inputs["Base Color"])
        elif kind == "tears":
            b.inputs["Alpha"].default_value = 0.06
        elif not gray:
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = image(m["color"], k)
            nt.links.new(t.outputs[0], b.inputs["Base Color"])
            if "orm" in m:
                o = nt.nodes.new("ShaderNodeTexImage")
                o.image = image(m["orm"], k + "_orm", True)
                s = nt.nodes.new("ShaderNodeSeparateColor")
                nt.links.new(o.outputs[0], s.inputs[0])
                nt.links.new(s.outputs[1], b.inputs["Roughness"])
                n = nt.nodes.new("ShaderNodeTexImage")
                n.image = image(m["normal"], k + "_n", True)
                nm = nt.nodes.new("ShaderNodeNormalMap")
                nt.links.new(n.outputs[0], nm.inputs["Color"])
                nt.links.new(nm.outputs[0], b.inputs["Normal"])
        if kind == "skin":
            b.inputs["Subsurface Weight"].default_value = 0.25
            b.inputs["Subsurface Scale"].default_value = 0.004
            b.inputs["Subsurface Radius"].default_value = (1, 0.35, 0.2)
        if kind == "cloth":
            b.inputs["Sheen Weight"].default_value = m["extras"].get("sheen", 0) * 0.4
        mats[k] = mat
    for p in d["parts"]:
        pos, nor = skinned(p, d["sk"], M, shapes) if M else (p["pos"], p["normal"])
        pos = pos - np.array(offset)
        me = bpy.data.meshes.new(p["name"])
        B = lambda a: np.stack([a[:, 0], -a[:, 2], a[:, 1]], 1)
        me.from_pydata((B(pos) / 100).tolist(), [], p["tri"].tolist())
        uvl = me.uv_layers.new()
        uv = p["uv"][p["tri"].ravel()].copy()
        uv[:, 1] = 1 - uv[:, 1]
        uvl.data.foreach_set("uv", uv.ravel())
        if "color" in p:
            c = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
            c.data.foreach_set("color", np.c_[p["color"], np.ones(len(pos))].ravel())
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.normals_split_custom_set_from_vertices(B(nor / np.maximum(np.linalg.norm(nor, axis=1, keepdims=True), 1e-9)).tolist())
        me.materials.append(mats[p["material"]])
        bpy.context.collection.objects.link(bpy.data.objects.new(p["name"], me))
    bpy.context.scene.cycles.transparent_max_bounces = 24


SHOTS = {"full": (18, (0, 0, -0.02), 5.4, 85), "side": (100, (0, 0, -0.02), 5.4, 85), "rear": (200, (0, 0, -0.02), 5.4, 85),
         "bust": (20, (0, 0, 0.56), 2.1, 85), "face": (12, (0, 0.0, 0.715), 1.15, 90), "profile": (80, (0, 0, 0.70), 1.2, 85), "waist": (-20, (0, 0, 0.12), 1.7, 85)}


def main():
    import bpy
    import cv2
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("built")
    a.add_argument("out")
    a.add_argument("--views", default="full,bust,face")
    a.add_argument("--clip")
    a.add_argument("--clips")
    a.add_argument("--pose", help="one of the test poses in poses.py")
    a.add_argument("--move", help="stand or walk, from moves.py")
    a.add_argument("--at", type=float, default=0.0)
    a.add_argument("--shape", action="append", default=[])
    a.add_argument("--size", default="600x800")
    a.add_argument("--samples", type=int, default=16)
    a.add_argument("--gray", action="store_true")
    x = a.parse_args()
    d = load(x.built, x.out)
    M = None
    if x.clip:
        from .gltf import read_clips
        M = pose(d["sk"], read_clips(x.clips, [x.clip])[0], x.at)
    if x.pose:
        from . import poses
        M = poses.pose(d["sk"], x.pose)
    if x.move:
        from . import moves
        M = pose(d["sk"], moves.clip(d["sk"], x.move), x.at)
    w, h = map(int, x.size.split("x"))
    look.scene(w, h, x.samples)
    build(d, M, {k: float(v) for k, v in (s.split("=") for s in x.shape)}, x.gray, tmp=str(Path(x.out).resolve().parent))
    look.area((-1.8, -2.5, 1.9), (0, 0, 0.3), 1.0, 150, (1, 0.96, 0.9))
    look.area((2.5, -1.6, 0.5), (0, 0, 0.2), 2, 34, (0.85, 0.92, 1))
    look.area((1, 2.5, 1.6), (0, 0, 0.3), 1, 80)
    tiles = []
    for v in x.views.split(","):
        look.camera(*SHOTS[v])
        bpy.context.scene.render.filepath = x.out + ".tmp.png"
        bpy.ops.render.render(write_still=True)
        tiles.append(cv2.imread(x.out + ".tmp.png"))
    cv2.imwrite(x.out, np.hstack(tiles))


if __name__ == "__main__":
    main()
