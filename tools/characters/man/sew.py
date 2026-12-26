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
        self.inner = np.zeros(len(self.q), bool)  # faces on the back of a doubled edge
        self.edge = np.full(len(self.p), 99.0)  # distance to the nearest open edge
        self.sleeve = np.full(len(self.p), np.nan)  # 0 trunk to 1 sleeve, where the pattern says so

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
        self.inner = np.concatenate([self.inner, o.inner])
        self.edge = np.concatenate([self.edge, o.edge])
        self.sleeve = np.concatenate([self.sleeve, o.sleeve])
        return self

    def keep(self, faces):
        """Only these faces, and the points they need."""
        used, q = np.unique(self.q[faces], return_inverse=True)
        self.q = q.reshape(-1, 4)
        self.uv, self.part, self.inner = self.uv[faces], self.part[faces], self.inner[faces]
        self.p, self.edge, self.sleeve = self.p[used], self.edge[used], self.sleeve[used]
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
    out.inner = np.concatenate([piece.inner, np.ones(back.sum(), bool), np.zeros(len(e), bool), np.ones(len(e), bool)])
    out.edge = np.concatenate([np.minimum(piece.edge, d), d[used], np.zeros(len(rim))])
    out.sleeve = np.concatenate([piece.sleeve, piece.sleeve[used], piece.sleeve[rim]])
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


def collar(path, collider, fall, reach=2.15, over=1.0, pitch=0.7, steps=60):
    """A folded collar that turns over the neck cloth. path: closed path round the neck (see kerchief_path).
    reach: how far round it comes, in radians from the nape. over: how much it has to clear."""
    a0 = np.linspace(-np.pi, np.pi, len(path))
    n = int(2 * reach * 8.0 / pitch)
    a = np.linspace(-reach, reach, n)
    c = np.stack([np.interp(a, a0, path[:, i]) for i in range(3)], 1)
    c = smooth_loop(c, 6, False)
    out = np.c_[c[:, 0], np.zeros(n), c[:, 2] - c[:, 2].mean() * 0.5 - path[len(path) // 2, 2] * 0.5]
    out = _unit(out)
    for _ in range(10):
        out[1:-1] = _unit(out[1:-1] + 0.5 * (out[2:] + out[:-2]))
    up = np.array([0, 1.0, 0])
    # section: up inside, over the top, down outside; the points hang longer in front
    prof = [(-0.55 * over, 0.2), (-0.45 * over, 0.95 * over), (0.1 * over, 1.45 * over), (0.8 * over, 1.35 * over), (1.35 * over, 0.7 * over)]
    m = int(round(fall / pitch))
    k = len(prof)
    P = np.zeros((n, k + m, 3))
    sv = [0.0]
    for j in range(k + m):
        if j < k:
            o, h = prof[j]
        else:
            o, h = prof[-1][0] + 0.28 * (j - k + 1) * pitch, prof[-1][1] - 0.93 * (j - k + 1) * pitch
        P[:, j] = c + out * o + up * h
        if j:
            sv.append(sv[-1] + (np.linalg.norm(np.subtract(prof[j], prof[j - 1])) if j < k else pitch))
    pc = grid_piece(P, np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[:, 2], axis=0), axis=1))], np.array(sv))
    rest = P.copy()
    flat = rest.reshape(-1, 3)[pc.q]
    ed, l, so = D.cloth_springs(pc.q, flat, bend=0.12)
    pin = np.concatenate([np.arange(n) * (k + m) + j for j in range(4)])
    p = D.drape(pc.p, ed, l * 1.0, so, collider, pins=(pin, pc.p[pin], pc.p[pin]), steps=steps, gap=0.35, thick=0, friction=0.3)
    pc.p = p
    nn = pc.normals().reshape(n, k + m, 3)[:, k + 1]
    if (nn * out).sum() < 0:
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


def kerchief_path(collider, back, front, depth=1.7, start=None):
    """Closed path round the neck, from the knot round the nape to the knot. start: settled path whose back
    half stays where it is while the front comes to lie on whatever is there now."""
    a = np.linspace(-np.pi, np.pi, 90)  # 0 at the nape
    if start is None:
        w = np.abs(a) / np.pi
        x = np.sin(a) * 7.4 * np.where(w > 0.6, 1 - 0.55 * (w - 0.6) / 0.4, 1) * (1 + 0.25 * np.exp(-((w - 0.62) / 0.2) ** 2))
        z = back[2] + (front[2] - back[2]) * (0.5 - 0.5 * np.cos(a))
        y = back[1] + (front[1] - back[1]) * np.clip((w - 0.25) / 0.75, 0, 1) ** 1.5
        p = np.stack([x, y, z], 1)
        free = np.ones(len(a))
    else:
        p, free = start.copy(), np.clip((np.abs(a) - 1.5) / 0.6, 0, 1)
    for _ in range(40):
        near, pt, nn = collider.query(p, 12)
        d = ((p - pt) * nn).sum(1)
        p = p + nn * (np.clip(depth * 0.45 + 0.15 - d, -0.8, 2.0) * 0.6 * free)[:, None] * (near == 0)[:, None]
        m = 0.5 * p[1:-1] + 0.25 * (p[2:] + p[:-2])
        p[1:-1] += (m - p[1:-1]) * free[1:-1, None]
    return p


def kerchief_band(p, collider, width=3.6, depth=1.7, seed=2):
    a = np.linspace(-np.pi, np.pi, len(p))
    _, _, nn = collider.query(p, 14)
    for _ in range(6):
        nn[1:-1] = nn[1:-1] * 0.5 + 0.25 * (nn[2:] + nn[:-2])
    k = np.clip(np.pi - np.abs(a), 0, 0.5) / 0.5
    return tube(p, width, depth, nn, 4, 1.0, seed, taper=0.62 + 0.38 * k)


def kerchief(p, collider, end_len, seed=2):
    """The whole neck cloth on a settled path: band, knot and two loose ends."""
    band = kerchief_band(p, collider, seed=seed)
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


def relax(p, quads, collider, gap, times=4, keep=None):
    """Take the last small jags out of draped cloth without shrinking its folds."""
    from .refine import laplacian
    tri = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
    L = laplacian(tri, len(p))
    for _ in range(times):
        for f in (0.5, -0.52):
            d = -(L @ p) * f
            if keep is not None:
                d[keep] = 0
            p = p + d
        near, pt, nn = collider.query(p)
        h = ((p - pt) * nn).sum(1)
        p = p + nn * (np.maximum(gap - h, 0) * (near == 0))[:, None]
    return p
