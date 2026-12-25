"""A small cloth solver (XPBD): cloth keeps the lengths it was cut to, falls, and rests on the body and itself."""
import numpy as np
from numba import njit
from scipy.spatial import cKDTree


@njit(cache=True)
def _solve(p, q, w, edges, rest, soft, iters):
    for _ in range(iters):
        for k in range(len(edges)):
            a, b = edges[k, 0], edges[k, 1]
            wa, wb = w[a], w[b]
            s = wa + wb
            if s == 0:
                continue
            d0, d1, d2 = p[a, 0] - p[b, 0], p[a, 1] - p[b, 1], p[a, 2] - p[b, 2]
            l = np.sqrt(d0 * d0 + d1 * d1 + d2 * d2) + 1e-9
            c = l - rest[k]
            al = soft[k]
            if al < 0:  # only pushes apart
                if c > 0:
                    continue
                al = -al
            g = -c / (s + al) / l
            p[a, 0] += wa * g * d0
            p[a, 1] += wa * g * d1
            p[a, 2] += wa * g * d2
            p[b, 0] -= wb * g * d0
            p[b, 1] -= wb * g * d1
            p[b, 2] -= wb * g * d2


@njit(cache=True)
def _planes(p, q, w, near, nn, pt, gap, friction):
    """Keep every point outside the planes of its nearest body points, with friction."""
    for i in range(len(p)):
        if w[i] == 0 or near[i] < 0:
            continue
        d = (p[i, 0] - pt[i, 0]) * nn[i, 0] + (p[i, 1] - pt[i, 1]) * nn[i, 1] + (p[i, 2] - pt[i, 2]) * nn[i, 2]
        if d < gap[i]:
            m = gap[i] - d
            for c in range(3):
                p[i, c] += nn[i, c] * m
            v0, v1, v2 = p[i, 0] - q[i, 0], p[i, 1] - q[i, 1], p[i, 2] - q[i, 2]
            vn = v0 * nn[i, 0] + v1 * nn[i, 1] + v2 * nn[i, 2]
            t0, t1, t2 = v0 - vn * nn[i, 0], v1 - vn * nn[i, 1], v2 - vn * nn[i, 2]
            l = np.sqrt(t0 * t0 + t1 * t1 + t2 * t2) + 1e-12
            f = min(1.0, friction * m / l)
            p[i, 0] -= t0 * f
            p[i, 1] -= t1 * f
            p[i, 2] -= t2 * f


class Collider:
    def __init__(self, v, tri):
        """Body as many small discs: triangle corners, edge middles and centres."""
        a, b, c = v[tri[:, 0]], v[tri[:, 1]], v[tri[:, 2]]
        n = np.cross(b - a, c - a)
        area = np.linalg.norm(n, axis=1, keepdims=True)
        n = n / np.maximum(area, 1e-9)
        vn = np.zeros_like(v)
        for k in range(3):
            np.add.at(vn, tri[:, k], n * area)
        vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-9)
        used = np.unique(tri)
        na, nb, nc = vn[tri[:, 0]], vn[tri[:, 1]], vn[tri[:, 2]]
        self.p = np.concatenate([v[used], (a + b) / 2, (b + c) / 2, (c + a) / 2, (a + b + c) / 3])
        m = np.concatenate([vn[used], na + nb, nb + nc, nc + na, na + nb + nc])
        self.n = m / np.maximum(np.linalg.norm(m, axis=1, keepdims=True), 1e-9)
        self.tree = cKDTree(self.p)

    def query(self, x, reach=6.0):
        d, i = self.tree.query(x, k=4, distance_upper_bound=reach, workers=-1)
        ok = np.isfinite(d[:, 3])
        i = np.where(np.isfinite(d), i, 0)
        w = np.where(np.isfinite(d), 1 / (d + 0.05) ** 2, 0)
        w = (w / np.maximum(w.sum(1, keepdims=True), 1e-9))[..., None]
        n = (self.n[i] * w).sum(1)
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        return np.where(ok, 0, -1), (self.p[i] * w).sum(1), n


def cloth_springs(quads, flat, stretch=2e-4, shear=2e-2, bend=0.6):
    """Springs of a quad mesh. flat: rest position of every corner of every quad (m, 4, 2 or 3)."""
    e, l, s = [], [], []

    def add(a, b, la, soft):
        e.append(np.stack([a, b], 1)), l.append(la), s.append(np.full(len(a), soft))
    d = lambda i, j: np.linalg.norm(flat[:, i] - flat[:, j], axis=1)
    for i, j in ((0, 1), (1, 2), (2, 3), (3, 0)):
        add(quads[:, i], quads[:, j], d(i, j), stretch)
    add(quads[:, 0], quads[:, 2], d(0, 2), shear)
    add(quads[:, 1], quads[:, 3], d(1, 3), shear)
    # bending: across each shared edge, to the opposite side of the neighbour
    side = {}
    for q, f in zip(quads, flat):
        for k in range(4):
            a, b, c, o = q[k], q[(k + 1) % 4], q[(k + 2) % 4], q[(k + 3) % 4]
            side.setdefault((min(a, b), max(a, b)), []).append(
                ((o, np.linalg.norm(f[(k + 3) % 4] - f[k])), (c, np.linalg.norm(f[(k + 2) % 4] - f[(k + 1) % 4])), a < b))
    A, B, R = [], [], []
    for v in side.values():
        if len(v) == 2:
            (o1, c1, s1), (o2, c2, s2) = v
            if s1 == s2:
                o2, c2 = c2, o2
            # opposite winding: o1 sits over a, matching the other face's c over the same corner
            for (x, lx), (y, ly) in ((o1, c2), (c1, o2)):
                A.append(x), B.append(y), R.append(lx + ly)
    add(np.array(A), np.array(B), np.array(R), bend)
    e, l, s = np.concatenate(e), np.concatenate(l), np.concatenate(s)
    key = np.sort(e, 1)
    _, i = np.unique(key[:, 0].astype(np.int64) * 10 ** 7 + key[:, 1], return_index=True)
    i = np.random.default_rng(0).permutation(i)
    ok = e[i, 0] != e[i, 1]
    return e[i][ok].astype(np.int64), l[i][ok], s[i][ok]


def drape(p, edges, rest, soft, collider, pins=None, steps=160, sub=6, gap=0.25, gravity=981.0, thick=0.35, self_every=2,
          damping=0.985, friction=0.6, dt=1 / 60, moving=None, wind=None, seed=0, exclude=None):
    """p: start. pins: {index: position or f(t)} as (ids, start, end). collider: Collider or f(t) -> Collider."""
    p = p.astype(np.float64).copy()
    v = np.zeros_like(p)
    w = np.ones(len(p))
    if pins:
        ids, a, b = pins
        w[ids] = 0
    gap = np.broadcast_to(np.float64(gap), (len(p),)).copy()
    h = dt / sub
    near = None
    grid = {}
    e_set = edges[:, 0] * 10 ** 7 + edges[:, 1]
    e_set = np.unique(np.concatenate([e_set, edges[:, 1] * 10 ** 7 + edges[:, 0]]))
    extra = np.zeros((0, 2), np.int64)
    first = collider(0) if callable(collider) else collider
    for _ in range(6):  # start outside the body
        near, pt, nn = first.query(p, 14.0)
        d = ((p - pt) * nn).sum(1)
        p += nn * (np.clip(gap + 0.2 - d, 0, 9) * (near == 0) * w)[:, None]
    for s in range(steps):
        t = (s + 1) / steps
        col = collider(t) if callable(collider) else collider
        near, pt, nn = col.query(p)
        if thick and s % self_every == 0:
            pairs = cKDTree(p).query_pairs(thick, output_type="ndarray").astype(np.int64)
            if len(pairs):
                k = pairs[:, 0] * 10 ** 7 + pairs[:, 1]
                extra = pairs[~np.isin(k, e_set)]
        E = np.concatenate([edges, extra])
        R = np.concatenate([rest, np.full(len(extra), thick)])
        S = np.concatenate([soft, np.full(len(extra), -0.05)])
        for k in range(sub):
            q = p.copy()
            v[:, 1] -= gravity * h
            if wind is not None:
                v += wind(p, t) * h
            v *= damping ** (1.0 if s < steps * 0.8 else 2.0)
            sp = np.linalg.norm(v, axis=1, keepdims=True)
            v *= np.minimum(1, 160 / np.maximum(sp, 1e-9))
            p = p + v * h * w[:, None]
            if pins:
                g = np.clip((s + (k + 1) / sub) / (steps * 0.45), 0, 1)
                g = g * g * (3 - 2 * g)
                p[ids] = a * (1 - g) + b * g
            _solve(p, q, w, E, R, S, 3)
            _planes(p, q, w, near, nn, pt, gap + 0.9 * max(0.0, 1 - 2.2 * t), friction if t > 0.55 else 0.0)
            v = (p - q) / h
    return p
