"""The body: MakeHuman's base mesh and shape data (CC0), bent onto a game's skeleton, with the ICT head on it.

Frame everywhere in the workshop: centimetres, y up, z where he looks, x to his left."""
import gzip
import json
import struct
from functools import lru_cache

import numpy as np
from scipy.spatial import cKDTree

from . import ict
from .paths import CACHE, MPFB

BODY = 13380  # vertices of the body itself; the rest are helpers
FINGERS = [f"{f}_{i:02d}" for f in ("thumb", "index", "middle", "ring", "pinky") for i in (1, 2, 3)]


@lru_cache(1)
def base():
    cache = CACHE / "body.npz"
    if not cache.exists():
        cache.parent.mkdir(parents=True, exist_ok=True)
        v, vt, f, ft, joints, g = [], [], [], [], {}, ""
        for line in open(MPFB / "3dobjs/base.obj"):
            p = line.split()
            if not p:
                continue
            if p[0] == "v":
                v.append([float(x) for x in p[1:4]])
            elif p[0] == "vt":
                vt.append([float(x) for x in p[1:3]])
            elif p[0] == "g":
                g = p[1]
            elif p[0] == "f":
                c = [q.split("/") for q in p[1:]]
                ids = [int(q[0]) - 1 for q in c]
                if g == "body":
                    f.append(ids + [-1] * (4 - len(ids)))
                    ft.append([int(q[1]) - 1 for q in c] + [-1] * (4 - len(ids)))
                elif g.startswith("joint-"):
                    joints.setdefault(g, set()).update(ids)
        np.savez(cache, v=np.array(v), vt=np.array(vt), f=np.array(f), ft=np.array(ft),
                 joints=json.dumps({k: sorted(x) for k, x in joints.items()}))
    d = dict(np.load(cache))
    d["joints"] = json.loads(str(d["joints"]))
    return d


@lru_cache(None)
def _target(name):
    i, d = [], []
    with gzip.open(MPFB / "targets" / f"{name}.target.gz", "rt") as fh:
        for line in fh:
            p = line.split()
            if len(p) == 4 and p[0] != "#":
                i.append(int(p[0]))
                d.append([float(x) for x in p[1:]])
    return np.array(i, int), np.array(d).reshape(-1, 3)


def shape(muscle=0.6, weight=0.5, age=0.5, height=0.5, details=None):
    """MakeHuman's own sliders, 0..1, for a man; details: {target file name: amount}. Centimetres."""
    v = base()["v"].copy()

    def add(name, w):
        if w > 1e-4:
            i, d = _target(name)
            v[i] += d * w

    def ends(x, low, mid, high):
        return {low: max(0, 1 - 2 * x), mid: 1 - abs(2 * x - 1), high: max(0, 2 * x - 1)}

    ages = {"young": min(1, max(0, 2 - 2 * age)), "old": max(0, 2 * age - 1)}
    for a, wa in ages.items():
        add(f"macrodetails/caucasian-male-{a}", wa)
        for m, wm in ends(muscle, "minmuscle", "averagemuscle", "maxmuscle").items():
            for w, ww in ends(weight, "minweight", "averageweight", "maxweight").items():
                add(f"macrodetails/universal-male-{a}-{m}-{w}", wa * wm * ww)
                for h, wh in (("minheight", max(0, 1 - 2 * height)), ("maxheight", max(0, 2 * height - 1))):
                    add(f"macrodetails/height/male-{a}-{m}-{w}-{h}", wa * wm * ww * wh)
    for name, w in (details or {}).items():
        add(name, w)
    return v * 10


def rig(v):
    """Own joints and weights: {bone: (parent, head position)}, names, weights[BODY, bones]."""
    r = json.loads((MPFB / "rigs/standard/rig.game_engine.json").read_text())
    r = r.get("bones", r)
    j = base()["joints"]
    pos = {}
    for n, b in r.items():
        h = b["head"]
        pos[n] = v[j[h["cube_name"]]].mean(0) if h["strategy"] == "CUBE" else v[h["vertex_indices"]].mean(0)
    names = [n for n in r if n != "Root"]
    w = json.loads((MPFB / "rigs/standard/weights.game_engine.json").read_text())["weights"]
    W = np.zeros((BODY, len(names)))
    for k, n in enumerate(names):
        for i, x in w.get(n, []):
            if i < BODY:
                W[i, k] = x
    W /= np.maximum(W.sum(1, keepdims=True), 1e-9)
    return {n: (r[n]["parent"], pos[n]) for n in names}, names, W


def read_glb(path):
    b = open(path, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]


def game_to_workshop(p):
    """Game files: metres, he faces +x, his left is -z."""
    p = np.asarray(p, float)
    return np.stack([-p[..., 2], p[..., 1], p[..., 0]], -1) * 100


def workshop_to_game(p):
    p = np.asarray(p, float)
    return np.stack([p[..., 2], p[..., 1], -p[..., 0]], -1) / 100


def skeleton(path=None, own=None):
    """Ordered [(name, parent, position)] of the target skeleton: a game's file, or the body's own joints
    with the same extra joints (twists, eyes, props), so public men need nothing private."""
    if path:
        g, _ = read_glb(path)
        joints = g["skins"][0]["joints"]
        par = {c: i for i, n in enumerate(g["nodes"]) for c in n.get("children", [])}

        def world(i):
            t = np.array(g["nodes"][i].get("translation", [0, 0, 0]), float)
            return t + (world(par[i]) if i in par else 0)
        return [(g["nodes"][i]["name"], g["nodes"][par[i]]["name"] if par.get(i) in joints else None,
                 game_to_workshop(world(i))) for i in joints]
    out = []
    order = ["pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head"]
    for s in "lr":
        order += [f"{b}_{s}" for b in ["clavicle", "upperarm", "lowerarm", "hand", *FINGERS]]
    for s in "lr":
        order += [f"{b}_{s}" for b in ("thigh", "calf", "foot", "ball")]
    for n in order:
        p, x = own[n]
        out.append((n, p if p in own else None, x))
    for s in "lr":
        out.append((f"upperarm_tw_{s}", f"clavicle_{s}", own[f"upperarm_{s}"][1]))
        out.append((f"lowerarm_tw_{s}", f"lowerarm_{s}", own[f"lowerarm_{s}"][1]))
        out.append((f"prop_{s}", f"hand_{s}", own[f"middle_01_{s}"][1] * 0.6 + own[f"hand_{s}"][1] * 0.4))
    return out


def _turn(a, b):
    """Smallest rotation from direction a to direction b."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    c = np.cross(a, b)
    d = a @ b
    K = np.array([[0, -c[2], c[1]], [c[2], 0, -c[0]], [-c[1], c[0], 0]])
    return np.eye(3) + K + K @ K / (1 + d)


AXIS = {"spine_01": "spine_02", "spine_02": "spine_03", "neck_01": "head", "clavicle": "upperarm",
        "upperarm": "lowerarm", "lowerarm": "hand", "hand": "middle_01", "thigh": "calf", "calf": "foot", "foot": "ball"}
AXIS |= {f"{f}_{i:02d}": f"{f}_{i + 1:02d}" for f in ("thumb", "index", "middle", "ring", "pinky") for i in (1, 2)}


def bend(v, own, names, W, target):
    """Move the body so its joints sit on the target's: each bone turns and stretches, weights blend."""
    to = {n: p for n, _, p in target}
    M = {}
    for n in names:
        if n not in to:
            continue
        stem, side = (n[:-2], n[-2:]) if n[-2:] in ("_l", "_r") else (n, "")
        a0, b0 = own[n][1], to[n]
        R, S = np.eye(3), np.eye(3)
        c = AXIS.get(stem)
        if c:
            a1, b1 = own[c + side][1], to[c + side]
            R = _turn(a1 - a0, b1 - b0)
            ax = (a1 - a0) / np.linalg.norm(a1 - a0)
            S = np.eye(3) + np.outer(ax, ax) * (np.linalg.norm(b1 - b0) / np.linalg.norm(a1 - a0) - 1)
        elif own[n][0] in M:
            R = M[own[n][0]][0]
        M[n] = (R, S, a0, b0)
    out = np.zeros_like(v[:BODY])
    tot = np.zeros(BODY)
    for k, n in enumerate(names):
        if n in M:
            R, S, a, b = M[n]
            out += W[:, k:k + 1] * ((v[:BODY] - a) @ S @ R.T + b)
            tot += W[:, k]
    return out / np.maximum(tot, 1e-9)[:, None]


def twist_weights(v, W, names, target):
    """Spread weights over the target's joints, sharing upper and lower arm with their twist joints."""
    tn = [t[0] for t in target]
    pos = {n: p for n, _, p in target}
    out = np.zeros((len(v), len(tn)))
    for k, n in enumerate(names):
        if n in tn:
            out[:, tn.index(n)] += W[:, k]
    for s in "lr":
        for bone, end, first in (("lowerarm", "hand", True), ("upperarm", "lowerarm", False)):
            tw = f"{bone}_tw_{s}"
            if tw not in tn:
                continue
            a, b = pos[f"{bone}_{s}"], pos[f"{end}_{s}"]
            t = np.clip(((v - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
            share = t if first else 1 - t
            i, j = tn.index(f"{bone}_{s}"), tn.index(tw)
            out[:, j] += out[:, i] * share
            out[:, i] *= 1 - share
    return out


def join_head(body, W, head, tn):
    """Cut MakeHuman's head off and rest the ICT bust on the body: its lower edge lies on the body's skin.

    Returns body vertices, faces kept, head vertices, head weights."""
    d = base()
    m = ict.load()
    tri_b = ict.triangles(d["f"])
    n_b = ict.normals(body, tri_b)
    sk = head[: ict.SKIN]
    v0 = m["neutral"][: ict.SKIN]
    f = m["faces"]
    f = f[f.max(1) < ict.SKIN]
    # how far each vertex is from the bust's open edge
    e = np.sort(np.concatenate([np.stack([f[:, i], f[:, (i + 1) % 4]], 1) for i in range(4)]), 1)
    e = e[e[:, 0] >= 0]
    u, cnt = np.unique(e, axis=0, return_counts=True)
    rim = np.unique(u[cnt == 1])
    rim = rim[v0[rim, 1] < -12]
    dist = cKDTree(sk[rim]).query(sk)[0]
    near = np.clip(1 - dist / 7.0, 0, 1) * (v0[:, 1] < -9)
    near = near * near * (3 - 2 * near)
    torso = np.where((body[:, 1] > sk[:, 1].min() - 12) & (np.abs(body[:, 0]) < 26))[0]
    dd, i = cKDTree(body[torso]).query(sk, k=6)
    w = 1 / (dd + 0.1) ** 2
    w = (w / w.sum(1, keepdims=True))[..., None]
    q, n = (body[torso][i] * w).sum(1), (n_b[torso][i] * w).sum(1)
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    lift = ((sk - q) * n).sum(1)
    out = sk - n * (lift - 0.02)[:, None] * near[:, None]
    # the body a little inside the bust, gone where it is well covered
    hd, hi = cKDTree(out).query(body)
    hdist = dist[hi]
    nh = ict.normals(out, ict.triangles(f))
    side = ((body - out[hi]) * nh[hi]).sum(1)
    top = out[rim][:, 1].min()
    under = (hd < 3.0) & (hdist > 0.8) & (body[:, 1] > top - 1)
    body2 = body.copy()
    push = np.clip(1 - hd / 2.5, 0, 1) * np.clip((hdist - 0.1) / 1.2, 0, 1) * (body[:, 1] > top - 1)
    body2 -= n_b * (push * np.maximum(side + 0.35, 0))[:, None]
    hidden = (hdist > 1.6) & (body[:, 1] > top) & (hd < 6) | (body[:, 1] > out[v0[:, 1] > -9][:, 1].min())
    keep = ~np.where(d["f"] >= 0, hidden[d["f"]], True).all(1)
    # head weights: rigid above the jaw, the body's own around the neck
    k = tn.index("head")
    hw = np.zeros((len(sk), len(tn)))
    ww = 1 / (dd + 0.3) ** 2
    hw += (W[torso][i] * (ww / ww.sum(1, keepdims=True))[..., None]).sum(1)
    rigid = np.clip((v0[:, 1] - (-10.5 + 0.42 * np.clip(6 - v0[:, 2], 0, 12))) / 4.0, 0, 1)
    rigid = (rigid * rigid * (3 - 2 * rigid))[:, None]
    hw = hw * (1 - rigid)
    hw[:, k] += rigid[:, 0]
    return body2, keep, out, hw / hw.sum(1, keepdims=True)
