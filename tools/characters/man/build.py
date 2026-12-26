"""recipe.toml -> a man. Run through ./build; see README.md for the recipe."""
import argparse
import ctypes
import hashlib
import json
import pickle
import time
import tomllib
from pathlib import Path
from types import SimpleNamespace

import cv2
import numpy as np
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

from . import body as B
from . import drape, eyes, fabric, gltf, moves, hair, ict, skin, wardrobe
from .paths import REPO, checked_name, guard, is_private
from .raster import Camera

T0 = time.time()


def log(*a):
    print(f"[{time.time() - T0:6.1f}s]", *a, flush=True)


def lin(c):
    return skin.to_linear(np.float32(c) / 255).tolist()


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


class Man:
    def __init__(self, path, out, fast=False):
        self.path = Path(path).resolve()
        self.r = tomllib.loads(self.path.read_text())
        self.out = Path(out).resolve()
        self.private = is_private(self.r)
        checked_name(self.r.get("name"))
        guard(self.private, self.path, self.out)
        self.fast = fast
        # levels finer than this are left out, for a smaller file
        self.finest = self.r.get("finest", 0)
        self.inputs = {}
        self.out.mkdir(parents=True, exist_ok=True)
        self.cache = self.out / "cache"
        self.cache.mkdir(exist_ok=True)

    def file(self, p, expect=None):
        """An outside input: its checksum goes in the report, and must match the recipe's if it names one."""
        q = (self.path.parent / p).resolve()
        guard(self.private, q)
        h = sha(q)
        if expect and expect != h:
            raise SystemExit(f"{q.name}: checksum is {h}, the recipe says {expect}")
        self.inputs[str(p)] = h
        return q

    def kept(self, name, key, make):
        """Slow steps are kept until what they depend on changes."""
        code = "".join(sha(Path(__file__).parent / f"{m}.py") for m in key["code"])
        k = hashlib.sha256((code + json.dumps({a: b for a, b in key.items() if a != "code"}, sort_keys=True, default=str)).encode()).hexdigest()
        f = self.cache / f"{name}.pkl"
        if f.exists():
            old, val = pickle.loads(f.read_bytes())
            if old == k:
                return val
        val = make()
        f.write_bytes(pickle.dumps((k, val)))
        return val

    # ---- head ---------------------------------------------------------------------------------
    def head(self):
        h = self.r["head"]
        m = ict.load()
        self.views = None
        if "view" in h:
            files = [self.file(Path(h["photos"]) / q["file"], q.get("sha256")) for q in h["view"]]
            key = dict(code=["ict", "raster", "landmarks", "fit", "refine"], head=h, files=[sha(f) for f in files])
            self.v, self.views, self.cams = self.kept("head", key, lambda: self.fit(h, files))
        else:
            rng = np.random.default_rng(h.get("seed", 0))
            c = rng.normal(0, h.get("variety", 0.8), 100)
            for k, x in h.get("identity", {}).items():
                c[int(k)] = x
            self.v = m["neutral"] + np.tensordot(c, m["ident"], 1)
            for k, x in h.get("expression", {}).items():
                self.v = self.v + x * m["expr"][list(m["names"]).index(k)]
        self.v, self.eye = eyes.place(self.v)
        log("head shaped")

    def fit(self, h, files):
        from . import fit as F
        from . import landmarks as LM
        from . import refine
        views = []
        for q, f in zip(h["view"], files):
            rgb = LM.load_rgb(f)
            e = dict(q.get("ear", {}))
            side = e.pop("side", None)
            pts = [(F.EAR[k][0 if side == "right" else 1], xy, 3.0) for k, xy in e.items()]
            lm = LM.detect(rgb)
            if lm is None:
                raise SystemExit(f"no face found in {f.name}")
            views.append(F.View(f.stem, rgb, lm, np.radians(q["yaw"]), np.radians(q.get("pitch", 0)), q.get("contour", []), pts))
        idc, ex, cams = F.fit(views)
        m = ict.load()
        names = list(m["names"])
        v = m["neutral"] + np.tensordot(idc, m["ident"], 1) + sum(x * m["expr"][names.index(n)] for n, x in ex.items())
        busy = refine.hairiness(v, views, cams)
        n0 = m["neutral"][: ict.SKIN]
        eye = np.min([np.linalg.norm((n0 - [s * 3.1, 3.4, 8.8]) / [2.4, 1.0, 2], axis=1) for s in (1, -1)], 0)
        nose = np.linalg.norm((n0 - [0, 0, 11]) / [2, 2.6, 2.5], axis=1)
        busy *= np.clip(np.minimum(eye, nose) * 2 - 1.2, 0, 1)
        busy = np.maximum(busy, np.clip((n0[:, 1] - 5.2) / 1.5, 0, 1))
        pairs = [tuple(p) for p in h["pairs"]]
        v = refine.refine(v, views, cams, pairs, smooth=(120, 25), no_flow=busy)
        self.busy = busy
        return v, views, [Camera(c.rvec, c.t, c.f, c.size) for c in cams]

    # ---- body ---------------------------------------------------------------------------------
    def body(self):
        b = self.r["body"]
        sh = B.shape(b.get("muscle", 0.5), b.get("weight", 0.5), b.get("age", 0.5), b.get("height", 0.5), b.get("details"))
        sh[:, 1] -= sh[: B.BODY, 1].min()
        own, names, W = B.rig(sh)
        sk = self.r.get("skeleton")
        self.sk = B.skeleton(self.file(sk["file"], sk.get("sha256")) if sk else None, own)
        have = {n for n, _, _ in self.sk}
        c = (self.eye["l"][0] + self.eye["r"][0]) / 2
        to = {n: p for n, _, p in self.sk}
        if "eye_l" in to:
            self.off = (to["eye_l"] + to["eye_r"]) / 2 - c
        else:
            self.off = to["head"] + [0, 3.6, 7.9] - c
        self.off[0] = 0
        for s in "lr":
            if f"eye_{s}" not in have:
                self.sk.append((f"eye_{s}", "head", self.eye[s][0] + self.off))
        self.tn = [t[0] for t in self.sk]
        self.J = {n: p for n, _, p in self.sk}
        bent = B.bend(sh, own, names, W, self.sk)
        W2 = B.twist_weights(bent, W, names, self.sk)
        h = self.v + self.off
        self.b, self.bkeep, skin_v, self.hw = B.join_head(bent, W2, h, self.tn)
        self.bw = W2
        self.h = h
        self.h[: ict.SKIN] = skin_v
        self.btri = ict.triangles(B.base()["f"][self.bkeep])
        m = ict.load()
        f = m["faces"]
        self.htri = ict.triangles(f[f.max(1) < ict.SKIN])
        self.skin_v = np.r_[self.b, self.h[: ict.SKIN]]
        self.skin_t = np.r_[self.btri, self.htri + B.BODY]
        self.skin_w = np.r_[self.bw, self.hw]
        log("body joined")

    def clothes(self):
        c = self.r.get("clothes")
        if not c:
            self.wear = {}
            return
        key = dict(code=["wardrobe", "sew", "tailor", "drape"], c=c, body=hashlib.sha256(self.skin_v.round(3).tobytes()).hexdigest())
        self.wear = self.kept("clothes", key, lambda: wardrobe.dress(self.skin_v, self.skin_t, self.b, self.J, c, log))
        log("dressed")

    def part_layers(self, p, gap=0.14):
        """Folded cloth lies in two layers, and the draping lets one cut through the other here and there. Finds which
        layer lies on which side round about, and moves the points that are on the wrong side."""
        from scipy.sparse import coo_matrix, identity
        tri, n = ict.triangles(p.q), len(p.p)
        e = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
        A = coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr()
        A = ((A + A.T + identity(n)) > 0).astype(np.float32).tocsr()
        ring = (A @ A @ A > 0).tocsr()
        mean = A.multiply(1 / np.asarray(A.sum(1))).tocsr()
        moved = 0
        for _ in range(12):
            nor = p.normals()
            nor = mean @ nor
            nor /= np.maximum(np.linalg.norm(nor, axis=1), 1e-9)[:, None]
            d, i = cKDTree(p.p).query(p.p, k=30)
            near = np.asarray(ring[np.repeat(np.arange(n), 30), i.ravel()]).reshape(n, 30) > 0
            d = np.where(near, 9.0, d)
            k = d.argmin(1)
            other, far = i[np.arange(n), k], d[np.arange(n), k]
            two = far < 0.9
            off = ((p.p - p.p[other]) * nor).sum(1) * two
            side, w = np.clip(off, -0.3, 0.3), two.astype(np.float32)
            for _ in range(14):
                side, w = mean @ side, mean @ w
            side = np.sign(side)
            bad = two & (off * side < gap) & (np.abs(side) > 0)
            if not bad.any():
                break
            step = np.where(bad, (gap - off * side) * side * 0.55, 0)
            p.p = p.p + (0.5 * step + 0.5 * (mean @ step))[:, None] * nor
            moved = max(moved, int(bad.sum()))
        return moved

    def tuck_scarf(self, scarf, shirt, gap=0.75):
        """Where the collar covers the scarf, the scarf lies this much deeper than it was draped: nobody sees it there,
        and as he moves the two bend a little differently, so that it would cut through the collar."""
        from .refine import laplacian
        over = drape.Collider(shirt.p, ict.triangles(shirt.q[~shirt.inner]))
        L = laplacian(ict.triangles(scarf.q), len(scarf.p))
        for _ in range(3):
            _, at, up = over.query(scarf.p, 2.5)
            off = scarf.p - at
            deep = (off * up).sum(1)
            aside = np.linalg.norm(off - up * deep[:, None], axis=1)
            push = np.where((aside < 0.5) & (deep > -gap) & (deep < 0.25), gap + deep, 0) * self.collar_near(shirt, scarf.p)
            for _ in range(2):
                push = np.maximum(push - 0.5 * (L @ push), 0)
            scarf.p = scarf.p - up * push[:, None]

    def collar_near(self, shirt, at):
        """1 for points whose nearest cloth is the turned-down collar, else 0: elsewhere the scarf lies on the shirt."""
        piece, collar = self.collar_of(shirt)
        return collar[cKDTree(shirt.p).query(at)[1]].astype(float)

    def collar_of(self, p):
        from scipy.sparse import coo_matrix
        e = np.concatenate([p.q[:, [i, (i + 1) % 4]] for i in range(4)])
        _, piece = connected_components(coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (len(p.p),) * 2), directed=False)
        return piece, (piece != np.bincount(piece).argmax()) & (p.sleeve == 0)

    def lift_collar(self, p, gap=0.3):
        """The turned-down half of a collar is finer cloth than the shoulder under it, whose flat faces can poke
        through between the points that were kept apart. Lifts it clear of those faces."""
        from scipy.sparse import coo_matrix, identity
        n, e = len(p.p), np.concatenate([p.q[:, [i, (i + 1) % 4]] for i in range(4)] + [p.q[:, [0, 2]]])
        near = coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)).tocsr()
        near = ((near + near.T + identity(n)) > 0).astype(np.float32).tocsr()
        mean = near.multiply(1 / np.asarray(near.sum(1))).tocsr()
        _, piece = connected_components(near, directed=False)
        shirt = piece == np.bincount(piece).argmax()
        collar = ~shirt & (p.sleeve == 0)
        if not collar.any():
            return
        under = drape.Collider(p.p, ict.triangles(p.q[shirt[p.q].all(1)]))
        for _ in range(4):
            _, at, up = under.query(p.p, 3)
            over = ((p.p - at) * up).sum(1)
            facing = (p.normals() * up).sum(1) > 0.3  # not the half that stands inside, against the neck
            lift = np.where(collar & facing & (over > -1.0), np.clip(gap - over, 0, None), 0)
            # the back of the doubled cloth goes along with its front
            front = np.where(collar & facing)[0]
            d, i = cKDTree(p.p[front]).query(p.p)
            lift = np.where(collar & (d < 0.5), np.maximum(lift, lift[front[i]]), lift)
            for _ in range(3):
                lift = np.where(collar, np.maximum(lift, mean @ lift), 0)
            p.p = p.p + lift[:, None] * up

    def shade(self):
        """Sky seen by every point of the dressed man, and which skin the clothes hide for good."""
        import bpy  # noqa: F401  (brings mathutils)
        from mathutils import Vector
        from mathutils.bvhtree import BVHTree
        vs, ts, k = [self.skin_v], [self.skin_t], len(self.skin_v)
        for name, p in sorted(self.wear.items(), key=lambda x: x[0] != "shirt"):  # the scarf goes by the finished collar
            if name == "shirt":  # its layers are kept apart while it is draped
                self.lift_collar(p)
            if name == "kerchief":
                log(f"{name}: {self.part_layers(p)} points lay on the wrong side of another layer")
                if "shirt" in self.wear:
                    self.tuck_scarf(p, self.wear["shirt"])
        for p in self.wear.values():
            vs.append(p.p)
            ts.append(ict.triangles(p.q) + k)
            k += len(p.p)
        V, F = np.concatenate(vs), np.concatenate(ts)
        N = ict.normals(V, F)
        key = dict(code=["skin"], h=hashlib.sha256(V.round(3).tobytes()).hexdigest())
        ao = self.kept("ao", key, lambda: skin.ambient(V, F, N, 40, 14.0))
        self.ao, k = {"skin": ao[: len(self.skin_v)]}, len(self.skin_v)
        from .refine import laplacian
        for n, p in self.wear.items():
            a = ao[k: k + len(p.p)]
            k += len(p.p)
            # where two layers lie together, spots of the inner one come through: they take the outer one's light
            d, i = cKDTree(p.p).query(p.p, k=10)
            a = np.where(d < 0.6, a[i], 0).max(1)
            L = laplacian(ict.triangles(p.q), len(p.p))
            for _ in range(4):  # points caught between two layers would leave a grid of dark spots
                a = a - 0.7 * (L @ a)
            self.ao[n] = np.clip(0.2 + 0.85 * a, 0, 1)
        self.thin = self.kept("thin", key, lambda: self.thinness(N[: len(self.skin_v)]))
        self.hidden = np.zeros(len(self.skin_v), bool)
        if self.wear:
            V2 = np.concatenate([p.p for p in self.wear.values()])
            t, k = [], 0
            for p in self.wear.values():
                t.append(ict.triangles(p.q) + k)
                k += len(p.p)
            cloth = BVHTree.FromPolygons(V2.tolist(), np.concatenate(t).tolist())
            both = BVHTree.FromPolygons(V.tolist(), F.tolist())
            n = np.nan_to_num(N[: len(self.skin_v)]) + 1e-6
            i = np.arange(24)
            ph, u = i * 2.399963, (i + 0.5) / 24
            d = np.stack([np.sqrt(u) * np.cos(ph), np.sqrt(u) * np.sin(ph), np.sqrt(1 - u)], 1)
            covered = np.zeros(len(self.skin_v), bool)
            for j in range(len(self.skin_v)):
                a = np.cross(n[j], [0.31, 0.95, 0.07])
                a /= np.linalg.norm(a)
                w = d @ np.stack([a, np.cross(n[j], a), n[j]])
                o = Vector(self.skin_v[j] + n[j] * 0.05)
                if cloth.ray_cast(o, Vector(n[j]), 14)[0] is None:
                    continue
                covered[j] = True
                self.hidden[j] = sum(both.ray_cast(o, Vector(q), 90)[0] is None for q in w) <= 1
            # what cloth covers and lies well inside every opening can go too, even if light gets in down a wide leg
            # a single point that sees out through a slit doesn't make an opening
            from .refine import laplacian
            L, soft = laplacian(self.skin_t, len(self.skin_v)), covered.astype(float)
            for _ in range(12):
                soft = soft - 0.7 * (L @ soft)
            covered = soft > 0.5
            bare = cKDTree(self.skin_v[~covered & (self.ao["skin"] > 0.25)])
            self.hidden |= (covered | (self.ao["skin"] < 0.25)) & (np.arange(len(self.skin_v)) < B.BODY) & (bare.query(self.skin_v)[0] > self.r["clothes"].get("margin", 6.0))
        log(f"shaded; {self.hidden.mean():.0%} of the skin lies hidden under cloth")

    def thinness(self, n):
        """1 where light would come through (ears, nose wings, webs of the fingers), 0 where he is solid."""
        import bpy  # noqa: F401
        from mathutils import Vector
        from mathutils.bvhtree import BVHTree
        tree = BVHTree.FromPolygons(self.skin_v.tolist(), self.skin_t.tolist())
        out = np.zeros(len(self.skin_v))
        rng = np.random.default_rng(0)
        for i, (p, q) in enumerate(zip(self.skin_v, np.nan_to_num(n) + 1e-6)):
            d = []
            for _ in range(5):
                r = -q + rng.normal(0, 0.35, 3)
                hit = tree.ray_cast(Vector(p + r * 0.02), Vector(r), 4.0)
                d.append(hit[3] if hit[0] is not None else 4.0)
            out[i] = np.exp(-(np.mean(d) / 0.55) ** 1.5)
        return out

    def zones(self, sheet):
        return skin.zones(sheet, self.r.get("brows", {}).get("line"), self.r.get("beard", {}).get("line"))

    def lay_photos(self, s, mm, tiles, v0):
        tri = self.htri
        v = self.v
        n = ict.normals(v, tri)
        ao = np.r_[skin.ambient(v[: ict.SKIN], tri, n[: ict.SKIN]), np.ones(len(v) - ict.SKIN)]
        mask = np.r_[np.maximum(hair.beard_zone(v0, self.r.get("beard", {})), hair.hairline(v0, self.r.get("hair", {}))), np.ones(len(v) - ict.SKIN)]
        imgs = [skin.delight(w, c, v, tri, n, ao, mask)[0] for w, c in zip(self.views, self.cams)]
        photo, vl, vw = [], np.zeros((ict.SKIN, 3)), np.zeros(ict.SKIN)
        for t, sheet in enumerate(tiles):
            L = skin.lay(sheet, self.views, imgs, self.cams, v, n)
            c, w = skin.blend(L, s["order"])
            hole = skin.hair_mask(sheet, c, w, self.zones(sheet), mm, self.r["skin"]["hair_signs"]) if t == 0 else (w < 0.02) | (self.zones(sheet)["scalp"] > 0.2)
            if t:
                hole |= sheet.bake(hair.hairline(v0, self.r.get("hair", {}))) > 0.02
            photo.append((c, w, hole))
            a, b = skin.sample_vertices(sheet, np.log(np.clip(c, 0.004, 2)), (w * ~hole).astype(np.float64))
            vl += a * b[:, None]
            vw += b
        vl /= np.maximum(vw, 1e-9)[:, None]
        return photo, vl, vw

    def paint_back(self, cfg, tiles):
        """Photos an image AI made of our own renders of him, laid back on his head with the cameras of those renders."""
        folder = Path(cfg["folder"])
        views, cams = [], []
        for name in cfg["views"]:
            cam = json.loads(self.file(folder / f"{name}.json").read_text())
            picture = next(p for p in (folder / f"{name}{e}" for e in (".png", ".jpg", ".webp")) if (self.path.parent / p).exists())
            rgb = skin.load_photo(self.file(picture))
            views.append(SimpleNamespace(rgb=rgb))
            cams.append(skin.camera_of(cam, rgb.shape[1]))
        v, tri = self.h, self.htri
        n = ict.normals(v, tri)
        ao = np.r_[skin.ambient(v[: ict.SKIN], tri, n[: ict.SKIN]), np.ones(len(v) - ict.SKIN)]
        away = np.r_[np.zeros(ict.SKIN), np.ones(len(v) - ict.SKIN)]
        flat = [skin.delight(w, c, v, tri, n, ao, away)[0] for w, c in zip(views, cams)]
        # the first view's tone is his; the others may be a little lighter or warmer
        flat = skin.same_tone(flat, cams, v, tri)
        hem = cfg.get("hem")
        if hem:
            # what he wore on the pictures hides his skin from here down, lower in front than behind
            eye, neck = v[[ict.VERTS["sclera_l"][0], ict.VERTS["sclera_r"][0]]].mean(0), self.J["neck_01"]
            low = eye[1] - hem["below_eyes"] - hem["tilt"] * np.clip((v[:, 2] - neck[2]) / 6, -1, 1)
            bare = [np.clip((sheet.bake(v[:, 1] - low)) / 1.0, 0, 1).astype(np.float32) for sheet in tiles]
        else:
            bare = [1.0 for _ in tiles]
        # where a close picture shows him, it wins over one from farther away
        near = [(c.f / cams[0].f) ** 2 for c in cams]
        return [skin.blend([(c, w * k * b) for (c, w), k in zip(skin.lay(sheet, views, flat, cams, v, n), near)], range(len(views))) for sheet, b in zip(tiles, bare)]

    # ---- surface ------------------------------------------------------------------------------
    def skins(self):
        s = self.r["skin"]
        size = s.get("size", 2048)
        mm = size / 250
        rng = np.random.default_rng(s.get("seed", 1))
        m = ict.load()
        v0 = m["neutral"][: ict.SKIN]
        tiles = [skin.Sheet(0, size), skin.Sheet(1, size)]
        bd = B.base()
        # one mesh of all skin, bust and body tied where the bust rests on the body
        if self.views:
            key = dict(code=["skin", "raster"], s=s, hair=self.r.get("hair"), beard=self.r.get("beard"), brows=self.r.get("brows"), v=hashlib.sha256(self.v.tobytes()).hexdigest())
            photo, vl, vw = self.kept("photos", key, lambda: self.lay_photos(s, mm, tiles, v0))
            known = np.clip(vw / np.percentile(vw[vw > 0], 40), 0, 1) * (vw > 0)
            patch = skin.cheek_patch(np.log(np.clip(photo[0][0], 0.004, 2)).astype(np.float32), tiles[0], tiles[0].mask & (photo[0][1] > 0.02) & ~photo[0][2], mm)
            head_log = skin.mesh_fill(np.nan_to_num(vl), known, self.htri, ict.SKIN)
            log("photos laid on the head")
        else:
            head_log = skin.painted(v0, lin(s["tone"]), rng, s.get("red", 1.0))
            patch = None
        # body colour: his neck's tone where they meet, his own paler or browner tone away from it
        rim = (v0[:, 1] < -13.5)
        near = np.median(head_log[rim], 0)
        dist = cKDTree(self.h[: ict.SKIN][rim]).query(self.b)[0]
        k = np.exp(-dist / 6)[:, None]
        dd, ii = cKDTree(self.h[: ict.SKIN][rim]).query(self.b, k=12)
        w = 1 / (dd + 1)
        local = (head_log[rim][ii] * (w / w.sum(1, keepdims=True))[..., None]).sum(1)
        body_log = local * k + near * (1 - k)
        arm = np.max([self.bw[:, self.tn.index(f"{b}_{q}")] for q in "lr" for b in ("lowerarm", "lowerarm_tw", "hand", *B.FINGERS)], 0)
        body_log = body_log + arm[:, None] * np.array(s.get("tan", [0, 0, 0]))
        red = np.zeros(len(self.b))
        for j, r_, g in [(f"{f}_{i:02d}_{q}", 1.0, 0.30) for f in ("index", "middle", "ring", "pinky") for i in (1, 2, 3) for q in "lr"] + [(f"lowerarm_{q}", 4.5, 0.25) for q in "lr"] + [(f"ball_{q}", 5, 0.25) for q in "lr"]:
            red += g * np.exp(-((np.linalg.norm(self.b - self.J[j], axis=1)) / r_ / 1.4) ** 2)
        body_log = body_log + red[:, None] * np.array([-0.06, -0.55, -0.5])
        self.mat = {}
        tint_hair = np.array(s.get("scalp_shade", 0)) if "hair" in self.r else 0.0
        hz = hair.hairline(v0, self.r.get("hair", {})) * tint_hair
        bz = hair.beard_zone(v0, self.r.get("beard", {})) * (s.get("beard_shade", 0) if "beard" in self.r else 0.0)
        # the shade begins a little inside the hairline, and softly, or it shows as a painted edge
        from .refine import laplacian
        L = laplacian(self.htri, ict.SKIN)
        single = "strands" in self.r.get("hair", {})
        for _ in range(40 if single else 14):
            hz, bz = hz - 0.7 * (L @ hz), bz - 0.7 * (L @ bz)
        hz = np.clip(hz * (1.25 if single else 1.7) - (0.3 if single else 0.62) * tint_hair, 0, tint_hair) * np.exp(rng.normal(0, 0.25 if "strands" not in self.r.get("hair", {}) else 0.0, ict.SKIN)).clip(0.5, 1.2)
        # under hair the skin takes some of the hair's own dark, as it does through real roots
        roots = np.zeros((ict.SKIN, 4))
        for z_, k_, deep in ((hz, "hair", 0.38), (bz, "beard", 1.0)):
            if k_ in self.r:
                dark = np.log(np.maximum(np.float64(lin(self.r[k_]["colors"][0])) * deep, 0.004))
                roots[:, :3] += z_[:, None] * dark
                roots[:, 3] += z_
        roots[:, :3] /= np.maximum(roots[:, 3:], 1e-6)
        roots[:, 3] = np.clip(roots[:, 3], 0, 0.95)
        painted_back = self.paint_back(s["photos"], tiles) if "photos" in s else None
        for t, sheet in enumerate(tiles):
            if self.views:
                c = skin.finish(sheet, *photo[t], head_log, patch, mm, seed=t)
            else:
                d = skin.pores((size, size), mm, 5 + t)
                lg = sheet.bake(head_log).astype(np.float32) + d
                if t == 0 and s.get("freckles", 0) > 0:
                    lg = lg + skin.spots(sheet, mm, s["freckles"], rng)
                if painted_back:
                    lg = skin.over(lg, *painted_back[t], sheet, mm)
                c = skin.pad(np.exp(lg), sheet.mask)
            detail = np.log(np.clip(c, 0.004, 2))
            if painted_back:
                h = skin.pits(detail, mm, sheet, s["photos"].get("pore_mm", 0.06), s.get("seed", 1))
            else:
                h = skin.relief(detail, mm, s.get("relief", 1.0))
            rt = skin.pad(sheet.bake(np.c_[roots[:, :3] * roots[:, 3:], roots[:, 3]]).astype(np.float32), sheet.mask)
            c = np.exp(np.log(np.clip(c, 0.004, 2)) * (1 - rt[..., 3:]) + rt[..., :3])
            pos = sheet.bake(v0)
            x, y, z = np.abs(pos[..., 0]), pos[..., 1], pos[..., 2]
            oil = np.exp(-(x / 2.2) ** 2 - ((y - 0.5) / 2.6) ** 2) * (z > 9) + 0.6 * np.exp(-(x / 4) ** 2 - ((y - 6.5) / 2) ** 2) + 0.35 * np.exp(-(x / 1.6) ** 2 - ((y + 6.6) / 1.2) ** 2)
            oil = oil * s.get("oil", 1.0)
            lips = self.zones(sheet)["lips"]
            grown = self.zones(sheet)["scalp"] if "hair" in self.r else 0.0
            # shine breaks up: no two square millimetres are equally oily
            patchy = fabric._fbm((size, size), mm * 10, rng, [0.14, 0.05], [0.7, 0.7])
            rough = 0.62 + 0.07 * np.clip(patchy, -1.5, 1.5) + 0.10 * (1 - s.get("oil", 1.0)) + 0.3 * grown + (0.14 * self.zones(sheet)["beard"] if "beard" in self.r else 0.0) - 0.11 * np.clip(oil, 0, 1) - 0.12 * lips - np.clip(h * 9, -0.10, 0.10) + 0.05 * fabric._fbm((size, size), mm * 10, rng, [0.5, 0.12], [0.8, 0.6])
            ao = sheet.bake(self.ao["skin"][B.BODY:] * (1 - (0.92 if single else 0.75) * np.clip(roots[:, 3], 0, 1))).astype(np.float32)  # hair shades its roots
            orm = skin.pad(np.float32(np.stack([np.clip(ao, 0, 1), np.clip(rough, 0.2, 0.9), sheet.bake(self.thin[B.BODY:]).astype(np.float32)], -1)), sheet.mask)
            self.mat[("skin_face", "skin_neck")[t]] = self.pictures(c, skin.normal_map(np.float32(h), mm), orm, (t == 1, t == 1), metallic=0.0, extras=dict(kind="skin", sheet_mm=size / mm))
        # body sheet
        f, ft, vt = bd["f"][self.bkeep], bd["ft"][self.bkeep], bd["vt"]
        P = np.c_[vt[:, 0] * size, (1 - vt[:, 1]) * size, np.ones(len(vt))]
        from .raster import interp, raster
        tt, tuv = ict.triangles(f), ict.triangles(ft)
        ids, _, bary = raster(P, tuv, (size, size), False)
        mk = ids >= 0
        bmm = size / 1650.0 * 1.0
        area = np.linalg.norm(np.cross(self.b[tt[:, 1]] - self.b[tt[:, 0]], self.b[tt[:, 2]] - self.b[tt[:, 0]]), axis=1).sum()
        e1, e2 = P[tuv[:, 1]] - P[tuv[:, 0]], P[tuv[:, 2]] - P[tuv[:, 0]]
        uva = np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]).sum()
        bmm = np.sqrt(uva / area) / 10
        if patch is not None:
            sc = bmm / mm
            pp = cv2.resize(patch, None, fx=sc, fy=sc, interpolation=cv2.INTER_AREA)
            det = skin.by_example(pp, (size, size), 9)
        else:
            det = skin.pores((size, size), bmm, 9)
        vein = np.clip(fabric._fbm((size, size), bmm * 10, rng, [6, 2], [0.7, 0.5]), -2, 2)[..., None] * np.float32([0.02, 0.045, 0.045])
        lg = interp(ids, bary, tt, body_log).astype(np.float32) + 0.8 * det + vein
        foot = interp(ids, bary, tt, np.exp(-np.maximum(self.b[:, 1], 0) / 2.5)[:, None])[..., 0]
        lg = lg - np.float32(s.get("dirty_feet", 0)) * np.float32(foot * (0.6 + 0.4 * vein[..., 0] / 0.02))[..., None] * np.float32([0.8, 0.9, 1.0])
        c = skin.pad(np.exp(lg), mk)
        h = skin.relief(np.float32(det), bmm, 0.9)
        ao = interp(ids, bary, tt, self.ao["skin"][: B.BODY]).astype(np.float32)
        orm = skin.pad(np.float32(np.stack([np.clip(ao, 0, 1), np.full_like(ao, 0.58), interp(ids, bary, tt, self.thin[: B.BODY]).astype(np.float32)], -1)), mk)
        self.mat["skin_body"] = self.pictures(c, skin.normal_map(np.float32(h), bmm), orm, metallic=0.0, extras=dict(kind="skin", sheet_mm=float(size / bmm)))
        cfg = dict(self.r["eyes"])
        photo = None
        if "photo" in cfg:
            # box: left, top, right, bottom of the iris in the picture, as shares of its size
            pic = skin.to_linear(skin.load_photo(self.file(cfg.pop("photo"))) / 255.0)
            x0, y0, x1, y1 = (int(round(a * pic.shape[1])) for a in cfg.pop("box"))
            photo = cv2.resize(pic[y0:y1, x0:x1], (512, 512), interpolation=cv2.INTER_AREA) * cfg.pop("shade", 1.0)
            photo = cv2.GaussianBlur(photo, (0, 0), 1.0)
        ec = {k: lin(x) for k, x in cfg.items()}
        for q in "rl":
            e = eyes.sheet(q, ec, 1024 if photo is not None else 512, photo=photo)
            self.mat[f"eye_{q}"] = dict(color=self.u8(e), roughness=0.08, extras=dict(kind="eye", iris=eyes.iris_uv(q)))
        self.mat["mouth"] = dict(factor=[1, 1, 1, 1], roughness=0.25, extras=dict(kind="mouth"))
        log("skin and eyes painted")

    @staticmethod
    def u8(c, srgb=True):
        return (np.clip(skin.to_srgb(c) if srgb else c, 0, 1) * 255 + 0.5).astype(np.uint8)

    def pictures(self, color, normal, orm, half=(False, False), **k):
        """half: store colour, relief at half size, where the eye never gets close enough to tell."""
        small = lambda a, s: cv2.resize(a, None, fx=1 / s, fy=1 / s, interpolation=cv2.INTER_AREA)
        color, normal = small(color, 2) if half[0] else color, small(normal, 2) if half[1] else normal
        return dict(double=True, color=self.u8(color), normal=self.u8(normal, False), orm=self.u8(small(orm, 2), False), jpeg=self.r.get("jpeg", False), **k)

    # ---- hair ---------------------------------------------------------------------------------
    def hairs(self):
        H = hair.Head(self.v)
        self.cards = {}

        def style(k):
            s = dict(self.r[k])
            for c in ("colors", "chin_colors"):
                if c in s:
                    s[c] = [lin(x) for x in s[c]]
            return s
        for i, (k, f) in enumerate((("hair", hair.scalp), ("beard", hair.beard), ("brows", hair.brows), ("lashes", hair.lashes))):
            if k in self.r:
                rng = lambda: np.random.default_rng(self.r[k].get("seed", i + 1))
                own = self.r[k].get("strands")
                H.style = None
                H.hairs = own if own and "count" not in own else None
                self.cards[k] = f(H, style(k), rng())
                if own and "count" in own:
                    H.hairs = own
                    self.cards[k]["threads"] = f(H, style(k) | dict(cards=own["count"]), rng())["threads"]
        p = hair.strand_picture()
        if "atlas" in self.r.get("hair", {}):
            # the same eight columns, baked from real strands by tools/hair-atlas
            q = cv2.cvtColor(cv2.imread(str(self.file(self.r["hair"]["atlas"])), cv2.IMREAD_UNCHANGED), cv2.COLOR_BGRA2RGBA) / np.float32(255)
            p = np.dstack([skin.to_linear(q[..., :3]) * 1.4, q[..., 3]])  # as bright as our own picture
        img = np.dstack([self.u8(np.clip(p[..., :3] * 1.3, 0, 1)), self.u8(p[..., 3:], False)])
        # colour bleeds past each hair, so soft edges don't darken
        a = p[..., 3] > 0.02
        img[..., :3] = self.u8(skin.pad(np.float32(np.clip(p[..., :3] * 1.3, 0, 1)), a))
        if any(c.get("threads") for c in self.cards.values()):
            self.mat["strands"] = dict(roughness=0.7, double=True, extras=dict(kind="strands"))
        self.mat["hair"] = dict(color=img, roughness=0.45, mask=0.4, double=True, extras=dict(kind="hair"))
        log("hair grown")

    # ---- parts --------------------------------------------------------------------------------
    def assemble(self):
        m = ict.load()
        self.parts = []
        used = {}

        def weights4(W):
            i = np.argsort(-W, 1)[:, :4]
            w = np.take_along_axis(W, i, 1)
            w[w < 0.01] = 0
            w /= np.maximum(w.sum(1, keepdims=True), 1e-9)
            return np.where(w > 0, i, 0), w

        def add(name, mat, pos, nor, corners, uvs, tri_of, W, **k):
            """corners: (n,) vertex of each corner; uvs (n, 2). Welds equal corners."""
            key = np.c_[corners, np.round(uvs * 65536).astype(np.int64)]
            _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
            c = corners[first]
            j, w = weights4(W[c])
            p = dict(name=name, material=mat, pos=pos[c], normal=nor[c], uv=np.float32(uvs[first]), tri=inv.reshape(-1)[tri_of], joints=j, weights=w, src=c)
            for a, b in k.items():
                if b is not None:
                    p[a] = {n: x[c] for n, x in b.items()} if a == "shapes" else b[c]
            self.parts.append(p)

        names = list(m["names"])
        shapes = {}
        for n, mix in self.r.get("shapes", DEFAULT_SHAPES).items():
            shapes[n] = sum(np.float32(x) * m["expr"][names.index(e)] for e, x in mix.items())
        nh = ict.normals(self.h, ict.triangles(m["faces"]))
        n_skin = ict.normals(self.h[: ict.SKIN], self.htri)
        nh[: ict.SKIN] = n_skin
        hide = self.hidden[B.BODY:]
        f, fu = m["faces"], m["fuv"]
        W = np.zeros((len(self.h), len(self.tn)))
        W[: ict.SKIN] = self.hw
        W[ict.SKIN:, self.tn.index("head")] = 1

        def ict_part(name, mat, keep, tile=0, W=W, color=None):
            q, u = ict.triangles(f[keep]), ict.triangles(fu[keep])
            uv = m["uv"][u.reshape(-1)] - [tile, 0]
            uv[:, 1] = 1 - uv[:, 1]
            add(name, mat, self.h, nh, q.reshape(-1), uv, np.arange(q.size).reshape(-1, 3), W, shapes=shapes, color=color)
        sk = f.max(1) < ict.SKIN
        covered = sk & hide[np.where(f >= 0, f, f[:, :1])[:, :4] % ict.SKIN].all(1)
        back = m["mats"] == "M_BackHead"
        ict_part("face", "skin_face", sk & ~back & ~covered)
        ict_part("neck", "skin_neck", sk & back & ~covered, 1)
        look_v = np.concatenate([np.arange(*ict.VERTS[f"sclera_{s}"]) for s in "rl"])
        lids = self.lid_shade(look_v, nh)
        shade = np.ones((len(self.h), 3), np.float32)
        shade[look_v] = lids[:, None] ** np.float32([0.8, 1.0, 1.05])
        for s, M in (("r", "M_ScleraRight"), ("l", "M_ScleraLeft")):
            We = np.zeros_like(W)
            We[:, self.tn.index(f"eye_{s}")] = 1
            ict_part(f"eye_{s}", f"eye_{s}", m["mats"] == M, 0, We, color=shade)
        wet = np.zeros(len(f), bool)
        for q in ("tear_l", "tear_r"):
            a, b = ict.VERTS[q]
            wet |= (f.min(1) >= a) & (f.max(1) < b)
        ict_part("tears", "tears", wet)
        self.mat["tears"] = dict(factor=[1, 1, 1, 0.06], roughness=0.05, blend=True, extras=dict(kind="tears"))
        col = np.tile(np.float32(lin([200, 96, 88])), (len(self.h), 1))
        a, b = ict.VERTS["teeth"]
        col[a:b] = lin([214, 200, 172])
        for q, c in (("mouth", [150, 60, 54]), ("socket_l", [138, 84, 76]), ("socket_r", [138, 84, 76])):
            a, b = ict.VERTS[q]
            col[a:b] = lin(c)
        inner = np.zeros(len(f), bool)
        for q in ("mouth", "socket_l", "socket_r", "gums", "teeth"):
            a, b = ict.VERTS[q]
            inner |= (f.max(1) >= a) & (f.max(1) < b)
        ict_part("mouth", "mouth", inner, 0, color=col)
        # body
        bd = B.base()
        keep = self.bkeep & ~self.hidden[: B.BODY][np.where(bd["f"] >= 0, bd["f"], bd["f"][:, :1])].all(1)
        q, u = ict.triangles(bd["f"][keep]), ict.triangles(bd["ft"][keep])
        uv = bd["vt"][u.reshape(-1)].copy()
        uv[:, 1] = 1 - uv[:, 1]
        nb = ict.normals(self.b, ict.triangles(bd["f"]))
        add("body", "skin_body", self.b, nb, q.reshape(-1), uv, np.arange(q.size).reshape(-1, 3), self.bw)
        # hair follows the skin it grows on
        tree = cKDTree(self.v[: ict.SKIN])
        for k, c in self.cards.items():
            root = c["pos"][c["first"]]
            i = tree.query(root)[1]
            Wc = self.hw[i]
            j, w = weights4(Wc)
            sh = None
            if k != "hair":
                sh = {n: d[: ict.SKIN][i] for n, d in shapes.items()}
            self.parts.append(dict(name=k, material="hair", pos=c["pos"] + self.off, normal=c["normal"], uv=c["uv"], tri=c["tri"], color=c["color"], own=c["own"],
                                   joints=j, weights=w, shapes=sh, strip=c["root"]))
            if c.get("threads"):
                # close up he has single hairs, farther off the cards they came from
                if "keep" not in self.r[k]["strands"]:
                    self.parts[-1]["levels"] = range(4 if k in ("hair", "brows") else 2, len(LEVELS))
                h = c["threads"]
                j, w = weights4(self.hw[tree.query(h["pos"][h["first"]])[1]])
                self.parts.append(dict(name=f"{k}_strands", material="strands", pos=h["pos"] + self.off, normal=h["normal"], way=h["way"], uv=h["uv"], tri=h["tri"],
                                       color=h["color"], own=h["own"], joints=j, weights=w, first=h["first"],
                                       shapes={s: d[: ict.SKIN][tree.query(h["pos"][h["first"]])[1]] for s, d in shapes.items()} if k in ("lashes", "brows") else None, levels=(0, 1, 2, 3) if k in ("hair", "brows") else (0, 1)))
        # clothes
        from .refine import laplacian
        cfg = self.r.get("clothes", {})
        t = cKDTree(self.skin_v)
        for i, (k, p) in enumerate(self.wear.items()):
            dd, ii = t.query(p.p, k=10)
            w = 1 / (dd + 0.4) ** 2
            Wc = (self.skin_w[ii] * (w / w.sum(1, keepdims=True))[..., None]).sum(1)
            known = np.isfinite(p.sleeve)
            if known.any():
                # In the rest pose loose cloth at the waist lies nearest the elbow. The pattern knows better.
                arm = np.array([n.rsplit("_", 1)[0] in ("upperarm", "upperarm_tw", "lowerarm", "lowerarm_tw") for n in self.tn])
                part = np.array([n[-2:] in ("_l", "_r") and not n.startswith(("clavicle", "thigh")) for n in self.tn]) & ~arm
                Wc[:, part] = 0
                trunk = Wc * ~arm
                limb = Wc * (arm | np.array([n.startswith("clavicle") for n in self.tn]))
                far = limb.sum(1) < 0.05  # nothing of the arm near: hold on to the shoulder
                side = np.where(p.p[:, 0] > 0, self.tn.index("upperarm_tw_l"), self.tn.index("upperarm_tw_r"))
                limb[far] = 0
                limb[far, side[far]] = 1
                none = trunk.sum(1) < 0.05
                trunk[none, self.tn.index("spine_03")] = 1
                a = np.where(known, p.sleeve, 0)[:, None]
                Wc = trunk / trunk.sum(1, keepdims=True) * (1 - a) + limb / limb.sum(1, keepdims=True) * a
            if k == "buttons":
                for a in np.unique(p.part):
                    vi = np.unique(p.q[p.part == a])
                    Wc[vi] = Wc[vi].mean(0)
            else:
                L = laplacian(ict.triangles(p.q), len(p.p))
                dbl = cKDTree(p.p).query(p.p, k=6)[1]  # both sides of a doubled edge move as one
                for _ in range(cfg.get("smooth_weights", 25)):
                    Wc = np.clip(Wc - 0.6 * (L @ Wc), 0, None)
                    Wc = 0.5 * Wc + 0.5 * Wc[dbl].mean(1)
                Wc /= Wc.sum(1, keepdims=True)
            fc = dict(cfg[k]["fabric"] if k in cfg else cfg["trousers"]["buttons"])
            if "photo" in fc:
                fc["photo"] = self.file(fc["photo"])
            uv, s = fabric.sheets(p, fc, fc.get("size", 1024), self.ao[k], p.p[:, 1], 40 + i)
            self.mat[k] = self.pictures(s["color"], s["normal"], s["orm"], (False, fc.get("size", 1024) >= 2048 and k == "trousers"), extras=dict(kind="cloth", sheen=fc.get("sheen", 0), sheet_cm=round(float(s["sheet_cm"]), 2), threads_per_cm=fc.get("threads", 14), thin=fc.get("thin", 0.0)))
            q = lambda of: np.concatenate([np.stack([np.where(of)[0] * 4 + a for a in tt], 1) for tt in ((0, 1, 2), (0, 2, 3))])
            back = getattr(p, "inner", np.zeros(len(p.q), bool))
            add(k, k, p.p, p.normals(), p.q.reshape(-1), uv.reshape(-1, 2), q(~back), Wc)
            if back.any():
                # the back of doubled edges is only seen from its own side, or it shows where it cuts through the front
                self.mat[f"{k}_back"] = dict(self.mat[k], double=False)
                add(f"{k}_back", f"{k}_back", p.p, p.normals(), p.q.reshape(-1), uv.reshape(-1, 2), q(back), Wc)
        # A shape costs memory for every point of a part, so each part keeps only those that move it (cm).
        least = {"face": 0.03, "neck": 0.05, "mouth": 0.1, "lashes": 0.1, "brows": 0.1, "beard": 0.35, "lashes_strands": 0.1, "brows_strands": 0.1}
        for p in self.parts:
            moved = {n: d for n, d in (p.pop("shapes", None) or {}).items() if np.abs(d).max() > least.get(p["name"], 1e9)}
            if moved:
                p["shapes"] = moved
        log("parts:", {p["name"]: len(p["tri"]) for p in self.parts})

    def lid_shade(self, ids, nh):
        """How much light reaches each point of the eyeballs past lids and brow."""
        from mathutils import Vector
        from mathutils.bvhtree import BVHTree
        tree = BVHTree.FromPolygons(self.h[: ict.SKIN].tolist(), self.htri.tolist())
        i = np.arange(64)
        ph, u = i * 2.399963, (i + 0.5) / 64
        d = np.stack([np.sqrt(u) * np.cos(ph), np.sqrt(u) * np.sin(ph), np.sqrt(1 - u)], 1)
        out = np.ones(len(ids))
        for k, j in enumerate(ids):
            n = nh[j]
            if n[2] < 0.1:
                continue
            a = np.cross(n, [0.31, 0.95, 0.07])
            a /= np.linalg.norm(a)
            w = d @ np.stack([a, np.cross(n, a), n])
            o = Vector(self.h[j] + n * 0.03)
            out[k] = sum(tree.ray_cast(o, Vector(q), 5.0)[0] is None for q in w) / 64
        light = np.clip(0.18 + 1.12 * out ** 1.25, 0.18, 1)
        # Right under the upper lid and its lashes lies a soft dark edge, finer than the rays above can tell.
        v = self.h[: ict.SKIN]
        for s in "rl":
            rim = v[eyes.lid_ring(s)[:20]]
            line = np.concatenate([a + (b - a) * np.linspace(0, 1, 8)[:, None] for a, b in zip(rim, rim[1:])])
            d_ = cKDTree(line).query(self.h[ids])[0]
            light = light * (1 - 0.62 * np.exp(-(d_ / 0.13) ** 1.2))
        return light

    # ---- detail levels ------------------------------------------------------------------------
    def level(self, n):
        """0 full; 1 about a third; 2 about a tenth, for men far away."""
        import meshoptimizer as mo
        from meshoptimizer._loader import lib
        size, ptr, flt = ctypes.c_size_t, ctypes.POINTER, ctypes.c_float
        fn = lib.meshopt_simplifyWithAttributes  # the package leaves these undeclared, which breaks 64-bit sizes
        fn.restype = size
        fn.argtypes = [ptr(ctypes.c_uint), ptr(ctypes.c_uint), size, ptr(flt), size, size, ptr(flt), size, ptr(flt), size,
                       ptr(ctypes.c_ubyte), size, flt, ctypes.c_uint, ptr(flt)]
        out = []
        share, keep_share, g, hairs, thicker = SHARES[n]
        for p in self.parts:
            if n not in p.get("levels", range(len(LEVELS))):
                continue
            q = dict(p)
            if "way" in p:
                if n:
                    # fewer single hairs, each thicker
                    first = p["first"][p["tri"][:, 0]]
                    ids = np.unique(first)
                    if p["name"] == "brows_strands":
                        # so few that thinning them like the rest shows
                        hairs, thicker = (0.44, 1.46) if n < 3 else (0.24, 2.68)
                    some, wide = (hairs * 0.55, thicker * HEAD_WIDER[n]) if p["name"] == "hair_strands" else (hairs, thicker)
                    ids = np.random.default_rng(7).permutation(ids)[: int(len(ids) * some)]
                    q["tri"] = p["tri"][np.isin(first, ids)]
                    q["uv"] = p["uv"] * np.float32([1, wide])
            elif n and "strip" in p:
                if n == len(LEVELS) - 1 and p["name"] == "lashes":
                    continue
                s = p["strip"]
                ids = np.unique(s)
                ids = np.random.default_rng(7).permutation(ids)[: max(int(len(ids) * keep_share), 1)]
                on = np.isin(s, ids)
                # fewer cards, each wider, so he doesn't go bald in the distance
                a = np.where(on)[0].reshape(-1, 2)
                pos = p["pos"].copy()
                mid = (pos[a[:, 0]] + pos[a[:, 1]]) / 2
                pos[a[:, 0]], pos[a[:, 1]] = mid + (pos[a[:, 0]] - mid) * g, mid + (pos[a[:, 1]] - mid) * g
                q["pos"] = pos
                q["tri"] = p["tri"][on[p["tri"][:, 0]]]
                q.pop("shapes", None)  # too small to see from here, and costly
            elif n or p["name"] in NEVER_FULL:
                pos = np.ascontiguousarray(p["pos"], np.float32)
                idx = np.ascontiguousarray(p["tri"].reshape(-1), np.uint32)
                att = np.ascontiguousarray(np.c_[p["normal"], p["uv"] * 4], np.float32)
                dst = np.zeros(len(idx), np.uint32)
                k = mo.simplify_with_attributes(dst, idx, pos, att, np.float32([0.5, 0.5, 0.5, 1, 1]), target_index_count=int(len(idx) * share * self.full(p["name"]) / 3) * 3, target_error=0.05 * max(n, 0.2))
                q["tri"] = dst[:k].reshape(-1, 3).astype(np.int64)
                if n >= 2:
                    q.pop("shapes", None)
            use, inv = np.unique(q["tri"], return_inverse=True)
            for a in ("pos", "normal", "uv", "joints", "weights", "color", "own", "way"):
                if a in q:
                    q[a] = q[a][use]
            if q.get("shapes"):
                q["shapes"] = {a: b[use] for a, b in q["shapes"].items()}
            if n >= 2:
                q.pop("shapes", None)
            q["tri"] = inv.reshape(-1, 3)
            out.append(q)
        return out

    def full(self, name):
        """The share of its triangles a part keeps on the finest level. Finer cells are for draping, not for drawing."""
        kept = NEVER_FULL.get(name, 1)
        if name.startswith("shirt"):
            kept *= min(1, self.r["clothes"]["shirt"]["pitch"] / 1.65) ** 1.4
        return kept

    def write(self):
        name = self.r["name"]
        (self.cache / "man.pkl").write_bytes(pickle.dumps(dict(private=self.private, parts=self.parts, sk=self.sk, mat=self.mat, hair=self.r.get("hair", {}), brows=self.r.get("brows", {}), beard=self.r.get("beard", {}))))
        rep = dict(name=name, private=self.private, inputs=self.inputs, levels=[])
        clips = None
        c = self.r.get("clips")
        if c:
            clips = gltf.read_clips(self.file(c["file"], c.get("sha256")), c["names"]) if "file" in c else []
            clips += [moves.clip(self.sk, n) for n in c.get("made", [])]
        parts = []
        for n in range(self.finest, len(LEVELS)):
            level = self.level(n)
            parts += [dict(p, node=f"{p['name']}_LOD{n - self.finest}") for p in level]
            rep["levels"].append(dict(triangles={p["name"]: len(p["tri"]) for p in level}, total_triangles=sum(len(p["tri"]) for p in level),
                                      vertices=sum(len(p["pos"]) for p in level),
                                      shapes_mb=round(sum(len(p["pos"]) * len(p.get("shapes") or []) * 48 for p in level) / 1e6, 1)))
        for old in self.out.glob(f"{name}_lod?.glb"):  # from before all levels shared one file
            old.unlink()
        f = self.out / f"{name}.glb"
        gltf.write(f, parts, self.sk, self.mat, clips, extras=dict(private=self.private))
        tex = sum(x[t].shape[0] * x[t].shape[1] * 4 / 3 for k, x in self.mat.items() if not k.endswith("_back") for t in ("color", "normal", "orm") if t in x)
        rep |= dict(bytes=f.stat().st_size, textures_mb_bc7=round(tex / 1e6, 1))
        # what tools/cooker needs to know. Hair keeps few mipmaps, or neighbouring strands run together
        side = max(x[t].shape[1] for x in self.mat.values() for t in ("color", "normal", "orm") if t in x)
        (self.out / f"{name}.cook.json").write_text(json.dumps(dict(
            source=f.name, forward="-Z", lodScreenHeights=LEVELS[self.finest :], maxTextureSize=side, textures=dict(hair=dict(mipLevels=5))), indent=2) + "\n")
        # lets the engine draw him as he is, uncooked
        lods = "".join(f"        (nodes: {json.dumps([p['node'] for p in parts if p['node'].endswith(f'_LOD{n}')])}, min_screen_height: {h}),\n" for n, h in enumerate(LEVELS[self.finest :]))
        (self.out / f"{name}.model.ron").write_text(f"""#![enable(implicit_some)]
// Written by tools/characters. The raw file: tools/cooker makes a smaller, faster one from {name}.cook.json.
(
    gltf_path: "{f.name}",
    lods: [
{lods}    ],
    colliders: None,
    center_of_mass: None,
    float: None,
    interior_mask: None,
    sockets: [],
)
""")
        log(f"{f.name}: {' / '.join(str(x['total_triangles']) for x in rep['levels'])} triangles, {rep['textures_mb_bc7']} MB of textures (BC7), file {f.stat().st_size / 1e6:.1f} MB")
        (self.out / f"{name}.json").write_text(json.dumps(rep, indent=1) + "\n")

    def run(self):
        self.head()
        self.body()
        self.clothes()
        self.shade()
        self.skins()
        self.hairs()
        self.assemble()
        self.write()


# Share of the picture's height at which each detail level takes over. The engine takes 1 at most, which is a man
# from head to foot about 2 m away: a face that fills the picture can't have a level of its own that way.
LEVELS = [1.0, 0.9, 0.65, 0.25, 0.0]
# One face filling the picture; the nearest man; a few metres away; across the deck; far off.
# Of each: share of the triangles, of the hair cards and how much wider those are, so he doesn't go bald, and the
# same for single hairs.
SHARES = [(1.0, 1.0, 1.0, 1.0, 1.0), (0.75, 0.8, 1.12, 0.44, 1.46), (0.47, 0.62, 1.25, 0.24, 2.1), (0.3, 0.30, 1.8, 0.11, 3.19), (0.08, 0.10, 2.8, 0, 0)]
# Head hair is thinned out more than the rest, and this much wider for it: every level covers the same area.
HEAD_WIDER = (1.0, 1.35, 1.73, 2.47, 1.0)
# Parts that have more triangles than anyone can see even close up, and the share they keep there.
NEVER_FULL = {"mouth": 0.25, "shirt": 0.6, "body": 0.7, "trousers": 0.6, "kerchief": 0.7, "shirt_back": 0.5, "trousers_back": 0.5, "kerchief_back": 0.6}

# What a face can do in the game. Each is a mix of ICT-FaceKit's 53 expressions; a recipe may name its own.
DEFAULT_SHAPES = {
    "blink_l": {"eyeBlink_L": 1}, "blink_r": {"eyeBlink_R": 1}, "jaw_open": {"jawOpen": 1},
    "smile": {"mouthSmile_L": 1, "mouthSmile_R": 1}, "frown": {"mouthFrown_L": 1, "mouthFrown_R": 1},
    "brow_down": {"browDown_L": 1, "browDown_R": 1}, "brow_up": {"browInnerUp_L": 1, "browInnerUp_R": 1, "browOuterUp_L": 1, "browOuterUp_R": 1},
    "squint": {"eyeSquint_L": 1, "eyeSquint_R": 1}, "eyes_wide": {"eyeWide_L": 1, "eyeWide_R": 1},
    "sneer": {"noseSneer_L": 1, "noseSneer_R": 1}, "pucker": {"mouthPucker": 1}, "stretch": {"mouthStretch_L": 1, "mouthStretch_R": 1},
    "teeth": {"mouthUpperUp_L": 1, "mouthUpperUp_R": 1, "mouthLowerDown_L": 1, "mouthLowerDown_R": 1},
}


def main():
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("recipe")
    a.add_argument("--out", help="default: out/characters/<name>, or beside a private recipe")
    x = a.parse_args()
    r = tomllib.loads(Path(x.recipe).read_text())
    name = checked_name(r.get("name"))
    out = x.out or (Path(x.recipe).resolve().parent.parent / "built" / name if is_private(r) else REPO / "out/characters" / name)
    Man(x.recipe, out).run()


if __name__ == "__main__":
    main()
