"""Face landmarks (MediaPipe, Apache 2.0) in photos, and the same points on the ICT head."""
import urllib.request

import cv2
import numpy as np

from . import ict
from .paths import CACHE, MODELS
from .raster import Camera, interp, raster

URL = ("https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/"
       "float16/1/face_landmarker.task")
_detector = None


def detect(rgb):
    """478 x 2 pixels, or None. rgb: uint8."""
    global _detector
    import mediapipe as mp
    from mediapipe.tasks.python import BaseOptions, vision
    if _detector is None:
        path = MODELS / "face_landmarker.task"
        if not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            urllib.request.urlretrieve(URL, path)
        _detector = vision.FaceLandmarker.create_from_options(vision.FaceLandmarkerOptions(
            base_options=BaseOptions(model_asset_path=str(path)), num_faces=1,
            min_face_detection_confidence=0.2, min_face_presence_confidence=0.2))
    r = _detector.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=np.ascontiguousarray(rgb)))
    if not r.face_landmarks:
        return None
    h, w = rgb.shape[:2]
    return np.array([[p.x * w, p.y * h] for p in r.face_landmarks[0]])


def _paint(m, v, cam):
    """A plain painted head, enough for the detector to see a face."""
    tri = ict.triangles(m["faces"])
    keep = tri.max(1) < ict.VERTS["tear_l"][0]
    lash = tri.min(1) >= ict.VERTS["lash_l"][0]
    tri = tri[keep | lash]
    n = ict.normals(v, tri)
    col = np.tile([0.80, 0.60, 0.50], (len(v), 1))
    for k in ("sclera_l", "sclera_r"):
        col[slice(*ict.VERTS[k])] = 0.85
    for k in ("iris_l", "iris_r"):
        a, b = ict.VERTS[k]
        z = v[a:b, 2]
        col[a:b] = np.where((z > z.max() - 0.35)[:, None], [[0.12, 0.10, 0.08]], [[0.85] * 3])
    for k in ("lash_l", "lash_r"):
        col[slice(*ict.VERTS[k])] = 0.08
    ids, _, bary = raster(cam.project(v), tri, cam.size)
    light = np.array([0.2, 0.5, 0.85]) / np.linalg.norm([0.2, 0.5, 0.85])
    nn = interp(ids, bary, tri, n)
    c = interp(ids, bary, tri, col, 0.45) * np.where(ids >= 0, 0.35 + 0.75 * np.clip(nn @ light, 0, 1), 1)[..., None]
    return (np.clip(c, 0, 1) ** (1 / 1.6) * 255).astype(np.uint8), tri, ids, bary


def correspondence():
    """MediaPipe point -> (triangle corners, weights, confidence) on the ICT skin, found by
    running the detector on pictures of many ICT heads. Cached."""
    cache = CACHE / "landmarks_ict.npz"
    if cache.exists():
        return dict(np.load(cache))
    m = ict.load()
    rng = np.random.default_rng(1)
    skin_v = ict.VERTS["face"][1]
    pts = [[] for _ in range(478)]
    size = (640, 640)
    for k in range(60):
        v = m["neutral"] + np.tensordot(rng.normal(0, 0.8 if k else 0, 100), m["ident"], 1)
        yaw, pitch = rng.uniform(-0.7, 0.7), rng.uniform(-0.25, 0.25)
        cam = Camera([pitch, yaw, 0], [0, 1.5, -120], 2400, size)
        img, tri, ids, bary = _paint(m, v, cam)
        lm = detect(img)
        if lm is None:
            continue
        for i, (x, y) in enumerate(lm):
            xi, yi = int(x), int(y)
            if not (0 <= xi < size[0] and 0 <= yi < size[1]) or ids[yi, xi] < 0:
                continue
            t = tri[ids[yi, xi]]
            if t.max() >= skin_v:
                continue
            # Position on the neutral head, so different heads can be averaged.
            pts[i].append(bary[yi, xi] @ m["neutral"][t])
    tri = ict.triangles(m["faces"])
    tri = tri[tri.max(1) < skin_v]
    cen = m["neutral"][tri].mean(1)
    corners, weights, spread = np.zeros((478, 3), int), np.zeros((478, 3)), np.full(478, 9.0)
    for i, p in enumerate(pts):
        if len(p) < 12:
            continue
        p = np.array(p)
        med = np.median(p, 0)
        spread[i] = np.median(np.linalg.norm(p - med, axis=1))
        t = tri[np.argmin(np.linalg.norm(cen - med, axis=1))]
        A = np.vstack([m["neutral"][t].T, [30, 30, 30]])
        w = np.clip(np.linalg.lstsq(A, np.append(med, 30), rcond=None)[0], 0, 1)
        corners[i], weights[i] = t, w / w.sum()
    for mp_ids, ids in lid_margins(m["neutral"]):
        corners[mp_ids], weights[mp_ids], spread[mp_ids] = ids[:, None], [1, 0, 0], 0.01
    np.savez(cache, corners=corners, weights=weights, spread=spread)
    return dict(np.load(cache))


def lid_margins(v):
    """The edge of each lid is a known ring of ICT vertices; the detector's lid points are matched to it
    by how far along the eye they lie. (On bare gray heads the detector finds lids badly.)"""
    upper, lower = np.r_[1507, np.arange(1546, 1527, -1)], np.arange(1507, 1529)
    # outer corner to inner corner, his right eye then his left
    mp = {"r": ([33, 246, 161, 160, 159, 158, 157, 173, 133], [7, 163, 144, 145, 153, 154, 155]),
          "l": ([263, 466, 388, 387, 386, 385, 384, 398, 362], [249, 390, 373, 374, 380, 381, 382])}
    frac_u, frac_l = np.linspace(0, 1, 9), np.linspace(0, 1, 9)[1:-1]
    for side, (mu, ml) in mp.items():
        for ids, points, frac in ((upper, mu, frac_u), (lower, ml, frac_l)):
            if side == "l":
                ids = np.array([np.linalg.norm(v[: ict.SKIN] - v[i] * [-1, 1, 1], axis=1).argmin() for i in ids])
            s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(v[ids], axis=0), axis=1))]
            yield points, ids[[np.abs(s / s[-1] - f).argmin() for f in frac]]


def load_rgb(path):
    return cv2.cvtColor(cv2.imread(str(path)), cv2.COLOR_BGR2RGB)
