"""Bend the fitted head to what the photos show and the 100 identity modes can't express.

Depth comes from following skin texture from one photo to the next; outlines and landmarks hold the
rest in place; everything else stays smooth."""
import cv2
import numpy as np
import scipy.sparse as sp
import scipy.sparse.linalg as spl
from scipy.spatial import cKDTree

from . import ict, landmarks
from .fit import contour
from .raster import interp, raster


def laplacian(tri, n):
    i = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    A = sp.coo_matrix((np.ones(len(i)), (i[:, 0], i[:, 1])), (n, n)).tocsr()
    A = ((A + A.T) > 0).astype(float)
    deg = np.asarray(A.sum(1))[:, 0]
    return sp.eye(n) - sp.diags(1 / np.maximum(deg, 1)) @ A


def _jac(cam, X):
    c = X @ cam.R.T + cam.t
    d = -c[:, 2]
    J = np.zeros((len(X), 2, 3))
    J[:, 0, 0], J[:, 0, 2] = cam.f / d, cam.f * c[:, 0] / d ** 2
    J[:, 1, 1], J[:, 1, 2] = -cam.f / d, -cam.f * c[:, 1] / d ** 2
    return J @ cam.R


def _visible(cam, v, n, tri, X=None):
    ids, depth, bary = raster(cam.project(v), tri, cam.size)
    p = cam.project(v)
    x, y = np.clip(p[:, 0].astype(int), 1, cam.size[0] - 2), np.clip(p[:, 1].astype(int), 1, cam.size[1] - 2)
    inside = (p[:, 0] > 2) & (p[:, 0] < cam.size[0] - 2) & (p[:, 1] > 2) & (p[:, 1] < cam.size[1] - 2)
    d = np.minimum.reduce([np.abs(depth[y + a, x + b] - p[:, 2]) for a in (-1, 0, 1) for b in (-1, 0, 1)])
    to = cam.centre - v
    cos = (n * to).sum(1) / np.linalg.norm(to, axis=1)
    return inside & (d < 0.15), cos, ids, bary, p


def _sample(img, x, y):
    return cv2.remap(img, np.float32(x).reshape(-1, 1), np.float32(y).reshape(-1, 1), cv2.INTER_LINEAR)[:, 0]


def flow_depth(v, n, tri, vi, ci, vj, cj):
    """For each vertex: how far to push it along view i's ray so photo i's texture lands in photo j."""
    visi, cosi, *_ = _visible(ci, v, n, tri)
    visj, cosj, ids, bary, pj = _visible(cj, v, n, tri)
    pi = ci.project(v)
    # photo i drawn on the head, seen from j
    uv = interp(ids, bary, tri, pi[:, :2], -10)
    ok = (interp(ids, bary, tri, (visi & (cosi > 0.15)).astype(float)) > 0.99) & (ids >= 0)
    warped = cv2.remap(vi.rgb, np.float32(uv[..., 0] - 0.5), np.float32(uv[..., 1] - 0.5), cv2.INTER_CUBIC)
    prep = lambda im: cv2.createCLAHE(3.0, (12, 12)).apply(cv2.cvtColor(im, cv2.COLOR_RGB2GRAY))
    a = np.where(ok[..., None], warped, vj.rgb)
    A, B = prep(a), prep(vj.rgb)
    dis = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    dis.setFinestScale(1)
    dis.setPatchSize(16)
    dis.setPatchStride(4)
    dis.setVariationalRefinementAlpha(40)
    fw, bw = dis.calc(A, B, None), dis.calc(B, A, None)
    yy, xx = np.mgrid[0:A.shape[0], 0:A.shape[1]].astype(np.float32)
    back = cv2.remap(bw, xx + fw[..., 0], yy + fw[..., 1], cv2.INTER_LINEAR)
    err = np.linalg.norm(fw + back, axis=-1)
    e = cv2.erode(ok.astype(np.uint8), np.ones((9, 9))).astype(np.float32)
    r = _sample(cv2.GaussianBlur(fw, (0, 0), 3), pj[:, 0] - 0.5, pj[:, 1] - 0.5)
    q = _sample(err.astype(np.float32), pj[:, 0] - 0.5, pj[:, 1] - 0.5)
    inside = _sample(e, pj[:, 0] - 0.5, pj[:, 1] - 0.5) > 0.9
    ray = v - ci.centre
    ray /= np.linalg.norm(ray, axis=1, keepdims=True)
    a_ = np.einsum("nij,nj->ni", _jac(cj, v), ray)
    s = (a_ * r).sum(1) / np.maximum((a_ ** 2).sum(1), 1e-9)
    off = np.linalg.norm(r - a_ * s[:, None], axis=1)
    px = cj.f / -cj.t[2]
    w = visi * visj * inside * np.clip((cosi - 0.2) / 0.3, 0, 1) * np.clip((cosj - 0.2) / 0.3, 0, 1)
    w = w / (1 + (off / (0.12 * px)) ** 2) / (1 + (q / 1.5) ** 2) * (np.abs(s) < 1.0)
    return s * (ray * n).sum(1), w


def lip_pairs():
    """Points of the upper and lower lip that touch on the neutral head, and how they lie apart."""
    m = ict.load()
    v = m["neutral"][:ict.SKIN]
    tri = ict.triangles(m["faces"])
    n = ict.normals(v, tri[tri.max(1) < ict.SKIN])
    box = np.where((np.abs(v[:, 0]) < 3) & (np.abs(v[:, 1] + 3.4) < 1.2) & (v[:, 2] > 7.5))[0]
    up, lo = box[n[box, 1] < -0.3], box[n[box, 1] > 0.3]
    d, i = cKDTree(v[up]).query(v[lo])
    ok = d < 0.15
    return up[i[ok]], lo[ok], v[up[i[ok]]] - v[lo[ok]]


def refine(v_all, views, cams, pairs, rounds=4, smooth=(60, 12), verbose=True, no_flow=None):
    """v_all: whole ICT head. Returns the moved head. no_flow: 0..1 per vertex, 1 where hair lies."""
    m = ict.load()
    tri = ict.triangles(m["faces"])
    tri = tri[tri.max(1) < ict.SKIN]
    N = ict.SKIN
    L = laplacian(tri, N)
    LL = L.T @ L
    cor = landmarks.correspondence()
    good = cor["spread"] < 0.4
    base = v_all[:N].copy()
    v = base.copy()
    keep = 1.0 if no_flow is None else 1 - no_flow[:N]
    for it in range(rounds):
        n = ict.normals(v, tri)
        H = sp.csr_matrix((3 * N, 3 * N))
        g = np.zeros(3 * N)
        k = np.arange(N)
        stat = []
        for i, j in pairs:
            t, w = flow_depth(v, n, tri, views[i], cams[i], views[j], cams[j])
            w = w * keep
            stat.append(f"{views[i].name}>{views[j].name} {10 * np.average(np.abs(t), weights=w + 1e-9):.2f}")
            A = sp.coo_matrix((n.reshape(-1), (np.repeat(k, 3), np.arange(3 * N))), (N, 3 * N)).tocsr()
            H = H + A.T @ sp.diags(w) @ A
            g += A.T @ (w * t)
        for view, cam in zip(views, cams):
            px = cam.f / -cam.t[2]
            sets = []
            cr, cw = cor["corners"][good], cor["weights"][good]
            X = (v[cr] * cw[..., None]).sum(1)
            ln = (n[cr] * cw[..., None]).sum(1)
            to = cam.centre - X
            cos = (ln * to).sum(1) / np.linalg.norm(to, axis=1)
            w = np.clip((cos - 0.35) / 0.3, 0, 1) * 1.5 / (1 + (cor["spread"][good] / 0.15) ** 2)
            w = w * np.where(cor["spread"][good] < 0.02, 6, 1)
            sets.append((cr, cw, view.lm[good], w, None))
            if view.points:
                idx = np.array([p[0] for p in view.points])
                sets.append((np.stack([idx] * 3, 1), np.tile([1.0, 0, 0], (len(idx), 1)),
                             np.array([p[1] for p in view.points], float), np.full(len(idx), 3.0), None))
            if len(view.contour):
                ids, _, bary = raster(cam.project(v), tri, cam.size, False)
                cc, cn = contour(ids >= 0)
                ci = np.clip((cc - 0.5).astype(int), 0, None)
                d2 = ((view.contour[:, None] - cc[None]) ** 2).sum(-1) + 200 * (1 - view.normal @ cn.T)
                q = d2.argmin(1)
                ok = d2[np.arange(len(q)), q] < (0.6 * px) ** 2
                pi = ci[q[ok]]
                sets.append((tri[ids[pi[:, 1], pi[:, 0]]], bary[pi[:, 1], pi[:, 0]], view.contour[ok],
                             np.full(ok.sum(), 2.0), view.normal[ok]))
            for cr, cw, tgt, w, nn in sets:
                X = (v[cr] * cw[..., None]).sum(1)
                res = (tgt - cam.project(X)[:, :2]) / px
                J = _jac(cam, X) / px
                w = w / (1 + (np.linalg.norm(res, axis=1) / 0.2) ** 2)
                if nn is not None:
                    J, res = np.einsum("nij,ni->nj", J, nn)[:, None], (res * nn).sum(1, keepdims=True)
                e = J.shape[1]
                row = np.repeat(np.arange(len(X) * e), 9)
                col = np.tile((cr[:, :, None] * 3 + np.arange(3)).reshape(len(X), 1, 9), (1, e, 1)).reshape(-1)
                val = np.einsum("nej,nc->necj", J, cw).reshape(-1)
                A = sp.coo_matrix((val, (row, col)), (len(X) * e, 3 * N)).tocsr()
                W = sp.diags(np.repeat(w, e))
                H = H + A.T @ W @ A
                g += A.T @ (np.repeat(w, e) * res.reshape(-1))
        a, b, gap = lip_pairs()
        row = np.arange(3 * len(a))
        A = (sp.coo_matrix((np.ones(len(row)), (row, (a[:, None] * 3 + np.arange(3)).reshape(-1))), (len(row), 3 * N))
             - sp.coo_matrix((np.ones(len(row)), (row, (b[:, None] * 3 + np.arange(3)).reshape(-1))), (len(row), 3 * N))).tocsr()
        H = H + 200 * A.T @ A
        g += 200 * A.T @ (gap - (v[a] - v[b])).reshape(-1)
        lam = smooth[0] * (smooth[1] / smooth[0]) ** (it / max(rounds - 1, 1))
        S = sp.kron(lam * LL + 0.004 * sp.eye(N), sp.eye(3), "csr")
        g -= S @ (v - base).reshape(-1)
        v = v + spl.spsolve((H + S).tocsc(), g).reshape(-1, 3)
        if verbose:
            print("refine", it, "mm:", ", ".join(stat), "moved", round(10 * np.linalg.norm(v - base, axis=1).mean(), 2))
    return carry(v_all, v)


def carry(v_all, skin):
    """Move everything inside the head with the skin around it. Eyeballs only shift, so they stay round."""
    out = v_all.copy()
    d = skin - v_all[:len(skin)]
    out[:len(skin)] = skin
    tree = cKDTree(v_all[:len(skin)])
    rest = np.arange(len(skin), len(v_all))
    dist, idx = tree.query(v_all[rest], k=24)
    w = 1 / (dist + 0.05) ** 2
    out[rest] += (d[idx] * (w / w.sum(1, keepdims=True))[..., None]).sum(1)
    for side in "lr":
        a = np.r_[slice(*ict.VERTS[f"sclera_{side}"]), slice(*ict.VERTS[f"iris_{side}"])]
        front = v_all[a][:, 2] > np.percentile(v_all[a][:, 2], 70)
        _, idx = tree.query(v_all[a][front], k=8)
        out[a] = v_all[a] + d[idx].mean((0, 1))
    return out


def hairiness(v_all, views, cams):
    """0 on bare skin, 1 where hair or beard covers it, for each skin vertex, judged from the photos:
    hair is less red than skin and much busier."""
    m = ict.load()
    tri = ict.triangles(m["faces"])
    tri = tri[tri.max(1) < ict.SKIN]
    v = v_all[:ict.SKIN]
    n = ict.normals(v, tri)
    num, den = np.zeros(len(v)), np.full(len(v), 1e-6)
    for view, cam in zip(views, cams):
        vis, cos, _, _, p = _visible(cam, v, n, tri)
        px = cam.f / -cam.t[2]
        g = cv2.cvtColor(view.rgb, cv2.COLOR_RGB2GRAY).astype(np.float32)
        busy = np.sqrt(cv2.GaussianBlur((g - cv2.GaussianBlur(g, (0, 0), px * 0.12)) ** 2, (0, 0), px * 0.35))
        x, y = p[:, 0] - 0.5, p[:, 1] - 0.5
        w = vis * np.clip(cos, 0, 1) ** 2
        num += w * _sample(busy, x, y)
        den += w
    busy = num / den
    face = v[:, 1] > v[:ict.VERTS["face"][1], 1].min() + 8
    lo, hi = np.percentile(busy[(den > 0.3) & face], [35, 80])
    h = np.clip((busy - lo * 1.3) / max(hi * 0.8 - lo * 1.3, 1e-6), 0, 1)
    h[den < 0.05] = 1
    A = sp.eye(len(v)) - 0.8 * laplacian(tri, len(v))
    for _ in range(4):
        h = A @ h
    return np.clip(h * 1.2, 0, 1)
