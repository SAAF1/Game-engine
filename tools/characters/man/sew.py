"""Everything that makes draped sheets into made clothes: doubled hems, bands, flaps, rolls, collar, kerchief, buttons.

A Piece is a quad mesh with coordinates in centimetres of cloth (threads run along them) on numbered islands."""
import numpy as np
from scipy.spatial import cKDTree

from . import drape as D


class Piece:
    def __init__(self, p, quads, uv, name="", part=0):
        self.p, self.q = np.asarray(p, float), np.asarray(quads, np.int64)
        self.uv = np.asarray(uv, float)  # (faces, 4, 2), centimetres
        self.part = np.full(len(self.q), part)  # island of each face
        self.name = name

    def normals(self):
        a, b, c, d = (self.p[self.q[:, i]] for i in range(4))
        n = np.cross(c - a, d - b)
        out = np.zeros_like(self.p)
        for i in range(4):
            np.add.at(out, self.q[:, i], n)
        return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)

    def add(self, o, new_island=True):
        k = len(self.p)
        self.p = np.concatenate([self.p, o.p])
        self.q = np.concatenate([self.q, o.q + k])
        self.uv = np.concatenate([self.uv, o.uv])
        base = self.part.max() + 1 if new_island and len(self.part) else 0
        self.part = np.concatenate([self.part, o.part + base])
        return self


def _unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def rim_edges(q):
    """Directed edges with only one face."""
    e = np.concatenate([np.stack([q[:, i], q[:, (i + 1) % 4], np.arange(len(q)), np.full(len(q), i)], 1) for i in range(4)])
    k = np.sort(e[:, :2], 1)
    _, inv, cnt = np.unique(k, axis=0, return_inverse=True, return_counts=True)
    return e[cnt[inv.ravel()] == 1]


def thicken(piece, thick=0.2, reach=3.0, only=None):
    """Turn the cloth's edge back inside: a second layer up to `reach` cm from every open edge, and a round lip.
    only: vertex mask of edges to treat."""
    q, p, n = piece.q, piece.p, piece.normals()
    e = rim_edges(q)
    if only is not None:
        e = e[only[e[:, 0]] & only[e[:, 1]]]
    if not len(e):
        return piece
    rim = np.unique(e[:, :2])
    d = cKDTree(p[rim]).query(p)[0]
    back = d[q].min(1) < reach
    used = np.unique(np.r_[q[back].ravel(), rim])
    m = np.full(len(p), -1)
    m[used] = np.arange(len(used)) + len(p)
    fade = np.clip(1.15 - d[used] / reach, 0.25, 1)
    inner = p[used] - n[used] * (thick * fade)[:, None]
    # lip: pushed out past the edge, half way through the thickness
    f = p[q[e[:, 2]]].mean(1)
    out = np.zeros_like(p)
    away = _unit((p[e[:, 0]] + p[e[:, 1]]) / 2 - f)
    np.add.at(out, e[:, 0], away)
    np.add.at(out, e[:, 1], away)
    lipm = np.full(len(p), -1)
    lipm[rim] = np.arange(len(rim)) + len(p) + len(used)
    lip = p[rim] + _unit(out[rim]) * thick * 0.5 - n[rim] * thick * 0.5
    fq = [q, m[q[back]][:, ::-1]]
    fuv = [piece.uv, piece.uv[back][:, ::-1]]
    a, b = e[:, 0], e[:, 1]
    ua, ub = piece.uv[e[:, 2], e[:, 3]], piece.uv[e[:, 2], (e[:, 3] + 1) % 4]
    fq += [np.stack([b, a, lipm[a], lipm[b]], 1), np.stack([lipm[b], lipm[a], m[a], m[b]], 1)]
    fuv += [np.stack([ub, ua, ua, ub], 1)] * 2
    out = Piece(np.concatenate([p, inner, lip]), np.concatenate(fq), np.concatenate(fuv), piece.name)
    out.part = np.concatenate([piece.part, piece.part[back], piece.part[e[:, 2]], piece.part[e[:, 2]]])
    return out


def patch(piece, faces, lift=0.25, thick=0.22, inflate=0.06):
    """A second piece of cloth on top of some faces: band, flap, patch. Its edges stand up from what is below."""
    q = piece.q[faces]
    used, inv = np.unique(q, return_inverse=True)
    n = piece.normals()[used]
    s = Piece(piece.p[used] + n * lift, inv.reshape(q.shape), piece.uv[faces])
    e = rim_edges(s.q)
    d = cKDTree(s.p[np.unique(e[:, :2])]).query(s.p)[0]
    s.p += n * (inflate * np.clip(d / 1.0, 0, 1))[:, None]
    return thicken(s, thick, 1.2)


def grid_piece(p, su, sv, closed=False):
    """(nu, nv, 3) points -> Piece; su, sv: cloth coordinates along both ways. Normal is du x dv."""
    nu, nv = p.shape[:2]
    i = np.arange(nu * nv).reshape(nu, nv)
    if closed:
        i = np.concatenate([i, i[:1]])
        su = np.r_[su, su[-1] + (su[1] - su[0])]
    a, b, c, d = i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]
    U, V = np.meshgrid(su, sv, indexing="ij")
    w = np.stack([U, V], -1)
    q = np.stack([a, b, c, d], -1).reshape(-1, 4)
    uv = np.stack([w[:-1, :-1], w[1:, :-1], w[1:, 1:], w[:-1, 1:]], 2).reshape(-1, 4, 2)
    return Piece(p.reshape(-1, 3), q, uv)


def smooth_loop(p, times=3, closed=True):
    for _ in range(times):
        if closed:
            p = 0.5 * p + 0.25 * (np.roll(p, 1, 0) + np.roll(p, -1, 0))
        else:
            p = np.concatenate([p[:1], 0.5 * p[1:-1] + 0.25 * (p[2:] + p[:-2]), p[-1:]])
    return p


def _wave(u, seed, n=5, lo=1, hi=6):
    """Smooth closed noise along 0..1, about -1..1."""
    r = np.random.default_rng(seed)
    return sum(r.normal() * np.sin(2 * np.pi * (r.integers(lo, hi + 1) * u) + r.uniform(0, 6.28)) for _ in range(n)) / np.sqrt(n)


def rolled_cuff(ring, inward, height=5.5, bulk=1.5, turns=3, seed=0):
    """A sleeve rolled up on itself. ring: closed loop at the sleeve's end; inward: unit, up the arm."""
    c = ring.mean(0)
    r0 = ring - c
    r0 = r0 - inward * (r0 @ inward)[:, None]
    n = len(ring) * 2
    k = np.linspace(0, len(ring), n, endpoint=False)
    R = np.stack([np.interp(k, np.arange(len(ring) + 1), np.r_[r0[:, i], r0[0, i]]) for i in range(3)], 1)
    ax = np.stack([np.interp(k, np.arange(len(ring) + 1), np.r_[(ring - c) @ inward, (ring - c)[0] @ inward])], 1)
    R, ax = smooth_loop(R, 6), smooth_loop(ax, 8)
    rad = np.linalg.norm(R, axis=1, keepdims=True)
    out = R / rad
    u = np.linspace(0, 1, n, endpoint=False)
    # profile: along the arm (a) and outwards (r): inside, round the lower lip, up over the turns, tuck in
    prof = [(1.2, -0.25), (0.35, -0.2), (-0.15, 0.1), (-0.3, 0.55 * bulk), (0.0, 0.95 * bulk)]
    for t in range(turns):
        a0, a1 = height * t / turns, height * (t + 1) / turns
        b = bulk * (1.0 - 0.13 * t)
        prof += [(a0 + 0.25 * (a1 - a0), b), (a0 + 0.6 * (a1 - a0), b * 1.03), (a1 - 0.22, b * 0.95), (a1 - 0.04, b * 0.80)]
    prof += [(height + 0.05, 0.5 * bulk), (height - 0.15, 0.1), (height - 0.9, -0.15)]
    prof = np.array(prof)
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(prof, axis=0), axis=1))]
    sv = np.linspace(0, L[-1], 34)
    prof = np.stack([np.interp(sv, L, prof[:, i]) for i in range(2)], 1)
    P = np.zeros((n, len(prof), 3))
    for j, (a, r) in enumerate(prof):
        w = j / len(prof)
        uneven = 0.28 * _wave(u, seed + 1, 4, 1, 3) * np.clip(a / height, 0, 1)
        fold = 0.16 * _wave(u + 0.10 * w, seed + 5, 6, 5, 14) + 0.08 * _wave(u - 0.16 * w, seed + 9, 6, 12, 26)
        ff = np.clip(r / (0.5 * bulk), 0, 1)
        P[:, j] = c + R + inward * (ax[:, 0] + a + uneven)[:, None] + out * (r + 0.25 + (fold + 0.25 * _wave(u, seed + 3, 3, 1, 3)) * ff)[:, None]
    circ = np.linalg.norm(np.diff(np.r_[ring, ring[:1]], axis=0), axis=1).sum()
    s = grid_piece(P, np.linspace(0, circ, n, endpoint=False), sv, True)
    if ((s.normals().reshape(n, len(prof), 3)[:, 12]) * out).sum() < 0:
        s.q, s.uv = s.q[:, ::-1], s.uv[:, ::-1]
    return s


def collar(edge, collider, stand=3.0, fall=6.5, steps=70, pitch=0.8):
    """A folded band sewn to the neck edge: stands up, turns over, falls outwards. edge: open path from his
    right front corner round the back to his left. Draped, then doubled."""
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(edge, axis=0), axis=1))]
    n = max(int(s[-1] / pitch), 20)
    e = np.stack([np.interp(np.linspace(0, s[-1], n), s, edge[:, i]) for i in range(3)], 1)
    e = smooth_loop(e, 4, False)
    c = e.mean(0)
    out = e - c
    out[:, 1] = 0
    out = _unit(out)
    nv = int(round((stand + fall) / pitch)) + 1
    sv = np.arange(nv) * pitch
    P = np.zeros((n, nv, 3))
    u = np.linspace(-1, 1, n)
    for j, v in enumerate(sv):
        t = min(v, stand)
        f = max(v - stand, 0)
        P[:, j] = e + np.array([0, 1.0, 0]) * (t - f * 0.72) + out * (0.15 * t + min(f, 1) * 0.9 + 0.62 * f)
    # collar points spread a little at the front
    pc = grid_piece(P, np.linspace(0, s[-1] * 1.0, n), sv)
    w = np.zeros((len(pc.q), 4, 2))
    w[:] = pc.uv
    ed, l, so = D.cloth_springs(pc.q, w, bend=0.05)
    ids = np.concatenate([np.arange(n) * nv, np.arange(n) * nv + 1])
    p = D.drape(pc.p, ed, l, so, collider, pins=(ids, pc.p[ids], pc.p[ids]), steps=steps, gap=0.35, thick=0.55, friction=0.4)
    pc.p = p
    pc.q, pc.uv = pc.q[:, ::-1], pc.uv[:, ::-1]
    return pc


def tube(path, width, depth, up, ridges=4, twist=1.2, seed=0, around=26, closed=False, taper=None):
    """A rolled cloth along a path: flat oval with lengthwise folds that wander. up: outward normal per point."""
    n = len(path)
    t = _unit(np.gradient(path, axis=0))
    o = _unit(up - t * (up * t).sum(1, keepdims=True))
    s = np.cross(t, o)
    u = np.linspace(0, 1, n)
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    th = np.linspace(0, 2 * np.pi, around, endpoint=False)
    k = np.ones(n) if taper is None else taper
    P = np.zeros((n, around, 3))
    for j, a in enumerate(th):
        ph = a + twist * L / 12
        f = 1 + 0.13 * np.sin(ridges * ph + 2 * _wave(u, seed, 3, 1, 3)) + 0.06 * np.sin((ridges * 2 + 1) * ph + 3 * _wave(u, seed + 1, 3, 1, 4))
        P[:, j] = path + (s * np.cos(a) * width / 2 * (k * f)[:, None] + o * np.sin(a) * depth / 2 * (k * f)[:, None])
    p = grid_piece(P.transpose(1, 0, 2), th * width / 2, L, True)
    q = p.p.reshape(around, n, 3)
    if ((q - path[None]) * p.normals().reshape(around, n, 3)).sum() < 0:
        p.q, p.uv = p.q[:, ::-1], p.uv[:, ::-1]
    return p


def kerchief(collider, back, front, end_len=21.0, seed=2, width=3.6, depth=1.7):
    """Rolled neck cloth: back: point at the nape, front: where the knot sits. Knot and two loose ends."""
    a = np.linspace(-np.pi, np.pi, 90)  # 0 at the nape
    c = (back + front) / 2
    side = 7.6
    h = 0.5 + 0.5 * np.cos(a)
    x = np.sin(a) * side * (0.35 + 0.65 * np.sin(np.abs(a) / 2 + 0.25) ** 0.6) * np.where(np.abs(a) > 2.2, 1 - 0.75 * ((np.abs(a) - 2.2) / 0.94) ** 1.0, 1)
    z = back[2] + (front[2] - back[2]) * (1 - h)
    y = back[1] + (front[1] - back[1]) * np.clip((np.abs(a) / np.pi), 0, 1) ** 2.4
    p = np.stack([x, y, z], 1)
    for _ in range(25):  # lie on the neck and shirt
        near, pt, nn = collider.query(p, 12)
        d = ((p - pt) * nn).sum(1)
        p = p + nn * (np.clip(depth * 0.42 - d, -0.7, 1.5) * 0.6)[:, None] * (near == 0)[:, None]
        p[1:-1] = 0.5 * p[1:-1] + 0.25 * (p[2:] + p[:-2])
    _, _, nn = collider.query(p, 12)
    k = np.clip(np.pi - np.abs(a), 0, 0.5) / 0.5
    band = tube(p, width, depth, nn, 4, 1.0, seed, taper=0.62 + 0.38 * k)
    knot = (p[0] + p[-1]) / 2 + np.array([0, -0.2, 0.7])
    # knot: a loop that goes once round the crossing
    b = np.linspace(-0.62 * np.pi, 0.62 * np.pi, 26)
    lp = np.stack([np.sin(b) * 1.55, 0.35 * np.sin(b * 1.3), np.cos(b) * 1.25], 1) + knot
    loop = tube(lp, 3.0, 1.0, lp - knot + [0, 0, -0.4], 3, 0.6, seed + 4, taper=0.8 + 0.2 * np.cos(b * 1.2))
    out = band.add(loop)
    for sg, ln, tw in ((-1, end_len, 0.35), (1, end_len * 0.86, -0.3)):
        nu, nv = 15, int(ln / 0.8)
        u = np.linspace(-1, 1, nu)
        P = np.zeros((nu, nv, 3))
        for j in range(nv):
            t = j / (nv - 1)
            wd = 1.1 + 4.6 * t ** 0.8
            pleat = 0.55 * np.sin(u * 7 + sg) * (1 - 0.55 * t)
            P[:, j] = knot + np.c_[sg * (0.5 + 2.4 * t) + u * wd * 0.55, np.full(nu, -0.9 - ln * t * 0.97) - 0.8 * np.abs(u - sg * 0.3) * t, 0.5 + pleat + 1.0 * np.sin(t * 3)]
        su = np.linspace(-5.0, 5.0, nu)
        e = grid_piece(P, su, np.linspace(0, ln, nv))
        ed, l, so = D.cloth_springs(e.q, e.uv, bend=1.5)
        ids = np.arange(nu) * nv
        ids = np.r_[ids, ids + 1]
        e.p = D.drape(e.p, ed, l, so, collider, pins=(ids, e.p[ids], e.p[ids]), steps=100, gap=0.5, thick=0.4, friction=0.5)
        if e.normals()[:, 2].mean() < 0:
            e.q, e.uv = e.q[:, ::-1], e.uv[:, ::-1]
        out.add(thicken(e, 0.12, 1.5))
    return out


def button(at, normal, r=0.95, thick=0.28):
    n = normal / np.linalg.norm(normal)
    u = _unit(np.cross(n, [0.1, 1, 0.2]))
    v = np.cross(n, u)
    prof = [(1.0, -0.1), (1.02, 0.5), (0.94, 0.95), (0.80, 1.0), (0.72, 0.72), (0.40, 0.66), (0.02, 0.66)]
    th = np.linspace(0, 2 * np.pi, 20, endpoint=False)
    P = np.stack([at + (np.cos(th)[:, None] * u + np.sin(th)[:, None] * v) * r * a + n * thick * b for a, b in prof], 1)
    p = grid_piece(P, th * r, np.linspace(0, r, len(prof)), True)
    if (p.normals().reshape(20, len(prof), 3)[:, 3] @ n).mean() < 0:
        p.q, p.uv = p.q[:, ::-1], p.uv[:, ::-1]
    return p
