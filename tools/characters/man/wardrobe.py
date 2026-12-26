"""Dress a man: shirt, trousers, neckerchief. Sizes in centimetres come from the recipe; there are none here."""
import numpy as np

from . import drape as D
from . import ict, sew, tailor


def _section(b, y, wide):
    q = b[(np.abs(b[:, 1] - y) < 3) & (np.abs(b[:, 0]) < wide)]
    return (q[:, 2].min() + q[:, 2].max()) / 2, np.abs(q[:, 0]).max(), np.ptp(q[:, 2]) / 2


def _solid(*pieces):
    v, f, k = [], [], 0
    for p, q in pieces:
        v.append(p)
        f.append((ict.triangles(q) if q.shape[1] == 4 else q) + k)
        k += len(p)
    return D.Collider(np.concatenate(v), np.concatenate(f))


def dress(body, body_tri, torso, joints, cut, log=print):
    """body: skin points (with head), torso: body points without the head. Returns {name: Piece}."""
    J = joints
    ct, cs, ck = cut["trousers"], cut["shirt"], cut.get("kerchief")
    skin = (body, body_tri)
    col = _solid(skin)

    # trousers, held at the hip bones
    tr = tailor.trousers(**{k: ct[k] for k in ("waist", "hip", "thigh", "hem", "rise", "inseam", "pitch")}, splay=abs(J["thigh_l"][0]))
    p = tailor.dress_trousers(tr, J, _section(torso, J["pelvis"][1] + 2, 24))
    e, l, s = D.cloth_springs(tr.quads, tr.corner, bend=ct.get("bend", 1.2))
    top = np.where(tr.flat[:, 1] == 0)[0]
    _, pt, nn = col.query(p[top], 30)
    ring = pt + nn * 0.6
    ring[:, 1] = p[top, 1]
    p = D.drape(p, e, l, s, col, pins=(top, p[top], ring), steps=110, gap=0.3)
    base = sew.Piece(p, tr.quads, tr.corner)
    base.part = tr.uv_layer.copy()
    fx, fy = tr.corner[..., 0].mean(1), tr.corner[..., 1].mean(1)
    front = tr.uv_layer == 0
    flap = sew.patch(base, front & (np.abs(fx) < 11.5) & (fy > 4.2) & (fy < 23), 0.22, 0.3)
    band = sew.patch(base, fy < 5.2, 0.45, 0.35)
    buttons = None
    for x, y in ((-10.2, 6.4), (10.2, 6.4), (-2.2, 2.4), (2.2, 2.4)):
        k = np.argmin((fx - x) ** 2 + (fy - y) ** 2 + 1e3 * ~front)
        at, n = p[tr.quads[k]].mean(0), base.normals()[tr.quads[k]].mean(0)
        b = sew.button(at + n * (0.55 if y > 5 else 0.8), n)
        buttons = b if buttons is None else buttons.add(b)
    legs = sew.thicken(base, 0.3, 3.0)
    legs.add(flap).add(band)
    waist = p[top][:, 1].mean()

    # shirt, tucked in, blousing over the band
    sh = tailor.shirt(**{k: cs[k] for k in ("width", "length", "sleeve_width", "sleeve_length", "neck", "slit", "pitch")})
    q = tailor.dress_shirt(sh, J, _section(torso, J["upperarm_l"][1] - 15, 20))
    e, l, s = D.cloth_springs(sh.quads, sh.corner, bend=cs.get("bend", 1.6))
    nk = J["neck_01"]
    under = [skin, (legs.p, legs.q)]
    tie = (nk + [0, 1.5, -8.0], nk + [0, -(ck["drop"] if ck else 10.0), 10.5])
    path = sew.kerchief_path(col, *tie)
    if ck:  # round the bare neck first, so the shirt closes over it
        roll = sew.kerchief_band(path, col)
        mid = np.abs(np.linspace(-np.pi, np.pi, len(path))) < 2.1
        behind = np.tile(mid[:-1], len(roll.q) // (len(path) - 1))
        under.append((roll.p, roll.q[behind]))
    col2 = _solid(*under)
    ids = np.where(np.abs(sh.flat[:, 1] - sh.L * sh.h) < 1e-6)[0]
    hem = q[ids].copy()
    goal = hem.copy()
    goal[:, 1] = waist + 0.2
    _, pt, nn = col.query(goal, 30)
    goal = pt + nn * 0.95
    goal[:, 1] = waist + 0.3
    r = D.drape(q, e, l, s, col2, pins=(ids, hem, goal), steps=cs.get("steps", 260), gap=0.35, thick=min(0.5, 0.45 * cs["pitch"]),
                passes=int(np.ceil(3 * max(1.65 / cs["pitch"], 1) ** 2)), layers=D.Sides(sh.quads, len(q), cs["pitch"]))
    r = sew.relax(r, sh.quads, col2, 0.3, keep=ids)
    stretch = np.linalg.norm(r[e[:, 0]] - r[e[:, 1]], axis=1) / l
    log(f"shirt: worst stretch {stretch[s < 1e-3].max():.2f}")
    shirt = sew.Piece(r, sh.quads, sh.corner)
    shirt.part = sh.uv_layer.copy()
    across, down = np.abs(sh.flat[:, 0]) - sh.W * sh.h, sh.flat[:, 1] - sh.K * sh.h
    shirt.sleeve = np.clip((across + 8) / 13, 0, 1) * np.where(across <= 0.01, 1 - np.clip(down / 9, 0, 1), 1)
    key = sh.key
    col3 = _solid(skin, (r, sh.quads))
    out = {}
    around = [skin, (r, sh.quads)]
    if ck:
        path = sew.kerchief_path(col3, *tie, start=path)
        ker = sew.kerchief(path, col3, ck["ends"])
        out["kerchief"] = ker
        around.append((ker.p, ker.q))
    col4 = _solid(*around)
    neck = sew.thicken(sew.collar(path, col4, cs["fall"], over=1.4 if ck else 0.45), 0.22, 30)
    neck.sleeve[:] = 0
    x, y = sh.flat[:, 0], sh.flat[:, 1]
    ends = np.abs(x) >= (sh.W + sh.A) * sh.h - 0.01
    whole = sew.thicken(shirt, 0.2, 2.6, only=~(ends | (y >= sh.L * sh.h - 0.01)))
    # the end tucked in behind the fold at the waist: nobody sees it, and it would poke through in front
    column = np.unique(np.c_[np.round(x / sh.h), sh.layer], axis=0, return_inverse=True)[1].ravel()
    lowest = np.full(column.max() + 1, -1)
    for i in np.argsort(-r[:, 1]):
        lowest[column[i]] = i
    tucked = y > y[lowest[column]] + cs.get("tuck", 1.5)
    tucked &= (np.abs(x) <= sh.W * sh.h + 0.01) & (y > 0.6 * sh.L * sh.h)
    inside = np.r_[tucked, np.zeros(len(whole.p) - len(r), bool)]
    whole.keep(~inside[whole.q].any(1))
    whole.add(neck)
    for side, sg in (("l", 1), ("r", -1)):
        i, K = sg * (sh.W + sh.A), sh.K
        loop = ([key[(i, 0, 2, 0)]] + [key[(i, j, 0, 0)] for j in range(1, K)] + [key[(i, K, 2, 0)]]
                + [key[(i, j, 1, 0)] for j in range(K - 1, 0, -1)])
        ax = J[f"upperarm_{side}"] - J[f"lowerarm_{side}"]
        cuff = sew.rolled_cuff(r[loop], ax / np.linalg.norm(ax), seed=10 + sg)
        cuff.sleeve[:] = 1
        whole.add(cuff)
    out |= {"shirt": whole, "trousers": legs, "buttons": buttons}
    return out
