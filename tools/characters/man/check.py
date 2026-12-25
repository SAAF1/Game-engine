"""Numbers behind the promises: python -m man.check <built dir> [--clips file --names walk,run].

Always: five plain test poses. With --clips, a game's own movements too.
Both: how far cloth and skin stretch, and how much skin comes through the cloth, in every moment looked at.
Colour: how much light and shadow is left in the skin's colour."""
import argparse
import json
from pathlib import Path

import numpy as np

from . import ict, poses
from .drape import Collider
from .preview import load, pose, skinned


def edges(tri):
    e = np.sort(np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]]), 1)
    return np.unique(e, axis=0)


def report(d, moments):
    """moments: [(time, joints)]. Worst moment per part: share of edges stretched over 1.6 times, longest, and skin through cloth."""
    parts = {p["name"]: p for p in d["parts"]}
    out = {}
    skin = parts["body"]
    cloth = [parts[k] for k in ("shirt", "trousers") if k in parts]
    E = {k: edges(parts[k]["tri"]) for k in ("face", "neck", "body", "shirt", "trousers", "kerchief") if k in parts}
    L0 = {k: np.maximum(np.linalg.norm(parts[k]["pos"][e[:, 0]] - parts[k]["pos"][e[:, 1]], axis=1), 0.15) for k, e in E.items()}
    under = None
    if cloth and len(skin["tri"]):
        cp = np.concatenate([c["pos"] for c in cloth])
        k = np.cumsum([0] + [len(c["pos"]) for c in cloth])
        ct = np.concatenate([c["tri"] + a for c, a in zip(cloth, k)])
        col = Collider(cp, ct)
        near, pt, nn = col.query(skin["pos"], 4.0)
        under = (near == 0) & (((skin["pos"] - pt) * nn).sum(1) < -0.05)
    for t, M in moments:
        for k, e in E.items():
            p = skinned(parts[k], d["sk"], M)[0]
            r = np.linalg.norm(p[e[:, 0]] - p[e[:, 1]], axis=1) / L0[k]
            o = out.setdefault(k, dict(over_1_6=0.0, longest=0.0, at=0.0))
            o["over_1_6"] = max(o["over_1_6"], float((r > 1.6).mean()))
            if r.max() > o["longest"]:
                o["longest"], o["at"] = float(r.max()), float(t)
        if under is not None:
            cp = np.concatenate([skinned(c, d["sk"], M)[0] for c in cloth])
            s = skinned(skin, d["sk"], M)[0][under]
            near, pt, nn = Collider(cp, ct).query(s, 4.0)
            h = ((s - pt) * nn).sum(1)
            o = out.setdefault("skin_through_cloth", dict(share=0.0, deepest_cm=0.0))
            bad = (near == 0) & (h > 0.1) & (h < 3)
            o["share"] = max(o["share"], float(bad.sum() / len(skin["pos"])))
            if bad.any():
                o["deepest_cm"] = max(o["deepest_cm"], float(np.percentile(h[bad], 95)))
    return out


def clip_report(d, clip, frames=12):
    end = max(t[-1] for _, _, t, _ in clip["channels"])
    return report(d, [(t, pose(d["sk"], clip, t)) for t in np.linspace(0, end, frames, endpoint=False)])


def light_left(d):
    """Fit soft light to the skin's colour: how much lightness still follows which way the skin faces.
    0 = none. Beard and scalp are left out."""
    from . import hair, skin
    p = next(q for q in d["parts"] if q["name"] == "face")
    m = d["mat"]["skin_face"]
    n = m["color"].shape[0]
    import cv2
    c = cv2.GaussianBlur(skin.to_linear(m["color"] / 255.0).astype(np.float32), (0, 0), n / 400)
    x, y = np.clip((p["uv"] * n).astype(int), 0, n - 1).T
    log = np.log(np.maximum(c[y, x] @ [0.3, 0.5, 0.2], 1e-3))
    v0 = ict.load()["neutral"][p["src"]]
    bare = hair.bare_skin(v0, d["hair"], d["brows"], d["beard"])
    X = skin._sh(p["normal"])[bare]
    y_ = log[bare]
    k = np.ones(len(y_))
    for _ in range(8):  # moles and red patches don't count as light
        w = np.linalg.lstsq(X * k[:, None], y_ * k, rcond=None)[0]
        k = 1 / np.sqrt(1 + ((y_ - X @ w) / 0.15) ** 2)
    fit = X @ w
    return dict(lightness_explained_by_direction=round(float(1 - np.var(y_ - fit) / np.var(y_)), 3), spread_of_that_light=round(float(np.exp(np.std(fit)) - 1), 3),
                top_to_bottom=round(float(np.exp(2 * w[2]) - 1), 3), left_to_right=round(float(np.exp(2 * w[1]) - 1), 3))


def main():
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("built")
    a.add_argument("--clips")
    a.add_argument("--names", default="walk,run,climb,sponge,sit")
    x = a.parse_args()
    d = load(x.built)
    out = dict(light=light_left(d), poses={n: report(d, [(0.0, poses.pose(d["sk"], n))]) for n in poses.POSES})
    if x.clips:
        from .gltf import read_clips
        out["clips"] = {c["name"]: clip_report(d, c) for c in read_clips(x.clips, x.names.split(","))}
    (Path(x.built) / "check.json").write_text(json.dumps(out, indent=1))
    print("light left in the skin colour:", out["light"])
    for k, c in {**out["poses"], **out.get("clips", {})}.items():
        print(f"{k:9s}", "  ".join(f"{p} {v['over_1_6']:.2%}/{v['longest']:.1f}x" if "longest" in v else f"skin through cloth {v['share']:.1%} ({v['deepest_cm']:.1f} cm)" for p, v in c.items()))


if __name__ == "__main__":
    main()
