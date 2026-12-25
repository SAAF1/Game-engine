"""Fit the ICT head to several photos of one man: cameras, identity, a little expression."""
import cv2
import numpy as np

from . import ict, landmarks
from .raster import Camera, raster, rodrigues

# Ear points on the ICT head: (his right side, his left side). Detectors have none, so a recipe
# names them by hand in the profile photos.
EAR = {"top": (7571, 6844), "back": (7633, 6906), "lobe": (7849, 7122), "lobe_front": (7886, 7159),
       "helix_front": (7993, 7266), "tragus": (7796, 7069)}
# Expressions a calm face may still need. The rest would only hide a bad identity.
CALM = ["eyeWide_L", "eyeWide_R", "eyeBlink_L", "eyeBlink_R", "eyeSquint_L", "eyeSquint_R", "browDown_L",
        "browDown_R", "browInnerUp_L", "browInnerUp_R", "browOuterUp_L", "browOuterUp_R", "mouthPress_L",
        "mouthPress_R", "mouthFrown_L", "mouthFrown_R", "mouthRollLower", "mouthRollUpper", "mouthSmile_L",
        "mouthSmile_R", "mouthClose", "jawOpen"]


def background_mask(rgb):
    """True where the man is, for a studio photo on a plain backdrop."""
    lab = cv2.cvtColor(rgb, cv2.COLOR_RGB2LAB).astype(np.float32)
    h, w = lab.shape[:2]
    yy, xx = np.mgrid[0:h, 0:w] / max(h, w)
    A = np.stack([np.ones_like(xx), xx, yy, xx * xx, yy * yy, xx * yy], -1)
    edge = np.zeros((h, w), bool)
    edge[: h // 40] = True
    edge[: h // 2, : w // 40] = edge[: h // 2, -(w // 40):] = True
    diff = 0
    for c in range(3):
        coef = np.linalg.lstsq(A[edge], lab[..., c][edge], rcond=None)[0]
        diff = diff + (lab[..., c] - A @ coef) ** 2 * (1 if c else 0.3)
    m = (np.sqrt(diff) > 7).astype(np.uint8)
    m = cv2.morphologyEx(m, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
    m = cv2.morphologyEx(m, cv2.MORPH_CLOSE, np.ones((7, 7), np.uint8))
    n, lab_, st, _ = cv2.connectedComponentsWithStats(m)
    return lab_ == 1 + st[1:, 4].argmax()


def contour(mask):
    cs, _ = cv2.findContours(mask.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    c = max(cs, key=len)[:, 0].astype(float)
    k = 6
    t = np.roll(c, -k, 0) - np.roll(c, k, 0)
    t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
    return c + 0.5, np.stack([t[:, 1], -t[:, 0]], 1)


class View:
    def __init__(self, name, rgb, lm, yaw, pitch, contour_boxes=(), points=None):
        self.name, self.rgb, self.lm = name, rgb, lm
        self.size = (rgb.shape[1], rgb.shape[0])
        self.r = np.array([pitch, yaw, 0.0])
        self.t = np.array([0, -1.0, -110.0])
        self.points = points or {}
        self.mask = background_mask(rgb)
        c, n = contour(self.mask)
        keep = np.zeros(len(c), bool)
        for x0, y0, x1, y1 in contour_boxes:
            keep |= (c[:, 0] >= x0) & (c[:, 0] < x1) & (c[:, 1] >= y0) & (c[:, 1] < y1)
        self.contour, self.normal = c[keep][::3], n[keep][::3]


def fit(views, f0=None, iters=30, reg_id=0.6, reg_ex=6.0, verbose=True, inset=None):
    m = ict.load()
    names = list(m["names"])
    ex = [names.index(n) for n in CALM]
    basis = np.concatenate([m["ident"], m["expr"][ex]]).astype(np.float64)
    nid, nex = 100, len(ex)
    cor = landmarks.correspondence()
    good = cor["spread"] < 0.45
    tri = ict.triangles(m["faces"])
    tri_skin = tri[tri.max(1) < ict.SKIN]
    coef = np.zeros(nid + nex)
    h = views[0].size[1]
    f = f0 or h * 2.6
    v0 = m["neutral"]

    def points(corners, weights):
        """Linear map of the coefficients for a set of surface points: base, modes."""
        return (v0[corners] * weights[..., None]).sum(1), (basis[:, corners] * weights[None, ..., None]).sum(2)

    lm_base, lm_modes = points(cor["corners"][good], cor["weights"][good])
    for v in views:
        # first guess of distance
        v.t = np.array([0.0, -1.0, -f / (np.ptp(v.lm[:, 1]) / 13.0)])
    for it in range(iters):
        stage = it / (iters - 1)
        verts = v0 + np.tensordot(coef, basis, 1)
        nrm = ict.normals(verts, tri_skin)
        ln = (nrm[cor["corners"][good]] * cor["weights"][good][..., None]).sum(1)
        npar = nid + nex + 1 + 6 * len(views)
        H, g = np.zeros((npar, npar)), np.zeros(npar)
        stats = []
        for k, view in enumerate(views):
            cam = Camera(view.r, view.t, f, view.size)
            px_cm = f / -view.t[2]
            sets = []  # base, modes, target, weight, normal or None
            X = lm_base + np.tensordot(coef, lm_modes, 1)
            to_cam = cam.centre - X
            to_cam /= np.linalg.norm(to_cam, axis=1, keepdims=True)
            facing = np.clip(((ln * to_cam).sum(1) - 0.15) / 0.35, 0, 1)
            if it < 5:
                facing = np.maximum(facing, 0.05)
            w = facing / (1 + (cor["spread"][good] / 0.2) ** 2) * np.where(cor["spread"][good] < 0.02, 4, 1)
            sets.append((lm_base, lm_modes, view.lm[good], w * 1.0, None))
            if view.points:
                idx = np.array([p[0] for p in view.points])
                tgt = np.array([p[1] for p in view.points], float)
                pw = np.array([p[2] for p in view.points], float)
                sets.append((v0[idx], basis[:, idx], tgt, pw, None))
            if it >= 8 and len(view.contour):
                ids, _, bary = raster(cam.project(verts), tri_skin, view.size, False)
                body = ids >= 0
                cc, cn = contour(body)
                ci = np.clip((cc - 0.5).astype(int), 0, None)
                d2 = ((view.contour[:, None] - cc[None]) ** 2).sum(-1) + 200 * (1 - view.normal @ cn.T)
                j = d2.argmin(1)
                ok = d2[np.arange(len(j)), j] < (3.0 * px_cm * (1.3 - stage)) ** 2
                pi = ci[j[ok]]
                t_ = tri_skin[ids[pi[:, 1], pi[:, 0]]]
                b_, m_ = points(t_, bary[pi[:, 1], pi[:, 0]])
                sets.append((b_, m_, view.contour[ok], np.full(ok.sum(), 0.5), view.normal[ok]))
            for si, (b_, m_, tgt, w, nn) in enumerate(sets):
                X = b_ + np.tensordot(coef, m_, 1)
                R = cam.R
                c = X @ R.T + view.t
                d = -c[:, 2]
                p = np.stack([view.size[0] / 2 + f * c[:, 0] / d, view.size[1] / 2 - f * c[:, 1] / d], 1)
                res = p - tgt
                # d pixel / d camera point
                J = np.zeros((len(X), 2, 3))
                J[:, 0, 0] = f / d
                J[:, 0, 2] = f * c[:, 0] / d ** 2
                J[:, 1, 1] = -f / d
                J[:, 1, 2] = -f * c[:, 1] / d ** 2
                Jm = np.einsum("nij,jk,mnk->nim", J, R, m_, optimize=True)
                Jp = np.zeros((len(X), 2, 6))
                rc = X @ R.T
                for a in range(3):
                    e = np.zeros(3)
                    e[a] = 1
                    Jp[:, :, a] = np.einsum("nij,nj->ni", J, np.cross(e, rc))
                Jp[:, :, 3:] = J
                Jf = np.stack([c[:, 0] / d, -c[:, 1] / d], 1)[..., None]
                A = np.zeros((len(X), 2, npar))
                A[:, :, : nid + nex] = Jm
                A[:, :, nid + nex: nid + nex + 1] = Jf
                A[:, :, nid + nex + 1 + 6 * k: nid + nex + 7 + 6 * k] = Jp
                if nn is not None:
                    A = np.einsum("nip,ni->np", A, nn)[:, None]
                    res = (res * nn).sum(1, keepdims=True)
                err = np.linalg.norm(res, axis=1) / px_cm  # in cm
                ww = w / (1 + (err / 0.25) ** 2) / px_cm ** 2 * 400  # robust; unit 0.05 cm
                A = A.reshape(-1, npar)
                ww = np.repeat(ww, res.shape[1])
                H += (A * ww[:, None]).T @ A
                g += (A * ww[:, None]).T @ res.reshape(-1)
                stats.append(f"{view.name}/{si} {10 * np.average(err, weights=w + 1e-9):.1f}")
        soft = 1 + 20 * (1 - stage) ** 2
        lam = np.concatenate([np.full(nid, reg_id * soft), np.full(nex, reg_ex * soft)]) * 10
        H[np.arange(nid + nex), np.arange(nid + nex)] += lam
        g[: nid + nex] += lam * coef
        H[nid + nex, nid + nex] += 1e3 * 400 / f if it > 10 else 1e12
        H[np.arange(npar), np.arange(npar)] += 1e-6 * np.diag(H) + 1e-9
        step = -np.linalg.solve(H, g)
        coef += step[: nid + nex]
        f += step[nid + nex]
        for k, view in enumerate(views):
            s = step[nid + nex + 1 + 6 * k: nid + nex + 7 + 6 * k]
            view.r = cv2.Rodrigues(rodrigues(s[:3]) @ rodrigues(view.r))[0][:, 0]
            view.t = view.t + s[3:]
    if verbose:
        print("mean error, mm:", ", ".join(stats))
        print("focal/height", round(f / h, 2), "distances", [round(-v.t[2]) for v in views],
              "|id|", round(float(np.sqrt((coef[:nid] ** 2).mean())), 2), "max", round(abs(coef[:nid]).max(), 2))
        print("expression", {n: round(float(c), 2) for n, c in zip(CALM, coef[nid:]) if abs(c) > 0.05})
    return coef[:nid], dict(zip(CALM, coef[nid:])), [Camera(v.r, v.t, f, v.size) for v in views]
