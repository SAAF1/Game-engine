"""Plain z-buffer pictures of pieces."""
import numpy as np, ways
from PIL import Image, ImageDraw, ImageFont
COL = dict(oak=(176, 125, 78), pine=(222, 184, 128), spruce=(214, 178, 126), larch=(196, 140, 88), ash=(210, 180, 140), elm=(160, 120, 84), steel=(140, 152, 165), aluminium=(190, 198, 206), brick=(178, 92, 70), stone=(170, 166, 156), concrete=(176, 178, 176), iron=(84, 88, 94), slate=(92, 98, 112), bronze=(190, 150, 70))
F = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]]
def shot(P, W=700, Hh=430, yaw=35, pitch=20, show=lambda q: True, red=(), box=None, shift=lambda q: 0):
    rng = np.random.default_rng(4); shade = rng.uniform(.82, 1.12, len(P)); im = np.full((Hh, W, 3), 238.); zb = np.full((Hh, W), 1e9); a, b = np.radians([yaw, pitch])
    R = np.array([[np.cos(a), 0, -np.sin(a)], [np.sin(a) * np.sin(b), np.cos(b), np.cos(a) * np.sin(b)], [-np.sin(a) * np.cos(b), np.sin(b), -np.cos(a) * np.cos(b)]])
    sel = [i for i, q in enumerate(P) if show(q)]
    if not sel: return Image.fromarray(im.astype(np.uint8))
    Q = [(P[i]['H'] + shift(P[i])) @ R.T for i in sel]; allp = np.concatenate([q.reshape(-1, 3) for q in Q]) if box is None else np.array(box) @ R.T; lo, hi = allp.min(0), allp.max(0); k = min((W - 24) / (hi[0] - lo[0]), (Hh - 24) / (hi[1] - lo[1])); m = (lo + hi) / 2; light = ways.unit(np.array([-.45, .75, .5]))
    for i, q in zip(sel, Q):
        base = np.array((225, 40, 40) if i in red else COL.get(P[i]['of'], (150, 150, 150)), float) * shade[i]
        for h in q:
            c = h.mean(0)
            for f in F:
                p = h[f]; n = np.cross(p[2] - p[0], p[3] - p[1]); l = np.linalg.norm(n)
                if l < 1e-10: continue
                n /= l; n = n if n @ (p.mean(0) - c) > 0 else -n
                if n[2] < -1e-3 and False: continue
                if n[2] <= 0: continue
                s = np.c_[(p[:, 0] - m[0]) * k + W / 2, Hh / 2 - (p[:, 1] - m[1]) * k, -p[:, 2]]; col = base * (.45 + .6 * max(0, n @ light))
                for t in ((0, 1, 2), (0, 2, 3)):
                    A_, B, C = s[list(t)]; x0, x1 = int(max(0, np.floor(min(A_[0], B[0], C[0])))), int(min(W - 1, np.ceil(max(A_[0], B[0], C[0])))); y0, y1 = int(max(0, np.floor(min(A_[1], B[1], C[1])))), int(min(Hh - 1, np.ceil(max(A_[1], B[1], C[1]))))
                    if x1 < x0 or y1 < y0: continue
                    X, Y = np.meshgrid(np.arange(x0, x1 + 1) + .5, np.arange(y0, y1 + 1) + .5); den = (B[1] - C[1]) * (A_[0] - C[0]) + (C[0] - B[0]) * (A_[1] - C[1])
                    if abs(den) < 1e-9: continue
                    u = ((B[1] - C[1]) * (X - C[0]) + (C[0] - B[0]) * (Y - C[1])) / den; v = ((C[1] - A_[1]) * (X - C[0]) + (A_[0] - C[0]) * (Y - C[1])) / den; w = 1 - u - v; z = u * A_[2] + v * B[2] + w * C[2]
                    ok = (u >= -.001) & (v >= -.001) & (w >= -.001) & (z < zb[y0:y1 + 1, x0:x1 + 1]); zb[y0:y1 + 1, x0:x1 + 1][ok] = z[ok]; im[y0:y1 + 1, x0:x1 + 1][ok] = col
    # dark lines where depth jumps, so that pieces read apart
    g = np.maximum(abs(np.diff(zb, axis=0, prepend=zb[:1])), abs(np.diff(zb, axis=1, prepend=zb[:, :1]))); im[(g > .012 * (hi - lo).max()) & (zb < 1e8)] *= .6
    return Image.fromarray(np.clip(im, 0, 255).astype(np.uint8))
def label(im, text, size=15):
    out = Image.new('RGB', (im.width, im.height + 24), (255, 255, 255)); out.paste(im, (0, 24)); f = ImageFont.load_default(size); ImageDraw.Draw(out).text((6, 3), text, fill=(20, 20, 20), font=f); return out
def sheet(ims, cols):
    rows = [ims[i:i + cols] for i in range(0, len(ims), cols)]; W = max(sum(i.width for i in r) for r in rows); H = sum(max(i.height for i in r) for r in rows); out = Image.new('RGB', (W, H), 'white'); y = 0
    for r in rows:
        x = 0
        for i in r: out.paste(i, (x, y)); x += i.width
        y += max(i.height for i in r)
    return out
