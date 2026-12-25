"""A small software rasteriser: which triangle, and where in it, is behind each pixel."""
import numpy as np
from numba import njit


@njit(cache=True)
def _raster(p, tri, w, h, cull):
    ids = np.full((h, w), -1, np.int32)
    depth = np.full((h, w), np.inf)
    bary = np.zeros((h, w, 3))
    for t in range(len(tri)):
        a, b, c = p[tri[t, 0]], p[tri[t, 1]], p[tri[t, 2]]
        if a[2] <= 0 or b[2] <= 0 or c[2] <= 0:
            continue
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if area == 0 or (cull and area > 0):
            continue
        x0 = max(int(np.floor(min(a[0], b[0], c[0]))), 0)
        x1 = min(int(np.ceil(max(a[0], b[0], c[0]))) + 1, w)
        y0 = max(int(np.floor(min(a[1], b[1], c[1]))), 0)
        y1 = min(int(np.ceil(max(a[1], b[1], c[1]))) + 1, h)
        for y in range(y0, y1):
            for x in range(x0, x1):
                px, py = x + 0.5, y + 0.5
                u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area
                v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area
                s = 1 - u - v
                if u < 0 or v < 0 or s < 0:
                    continue
                iz = u / a[2] + v / b[2] + s / c[2]
                z = 1 / iz
                if z < depth[y, x]:
                    depth[y, x] = z
                    ids[y, x] = t
                    bary[y, x, 0] = u / a[2] * z
                    bary[y, x, 1] = v / b[2] * z
                    bary[y, x, 2] = s / c[2] * z
    return ids, depth, bary


def raster(points, tri, size, cull=True):
    """points: x, y in pixels (y down) and distance. size: (w, h). Front faces wind anticlockwise."""
    return _raster(np.ascontiguousarray(points, np.float64), np.ascontiguousarray(tri, np.int64),
                   size[0], size[1], cull)


def interp(ids, bary, tri, attr, fill=0.0):
    """Interpolate a per-vertex attribute over a raster."""
    attr = np.asarray(attr)
    out = np.full(ids.shape + attr.shape[1:], fill, np.float64)
    m = ids >= 0
    t = tri[ids[m]]
    b = bary[m].reshape((-1, 3) + (1,) * (attr.ndim - 1))
    out[m] = (attr[t] * b).sum(1)
    return out


class Camera:
    """Pinhole camera. Model space is y up, z towards the viewer, centimetres."""

    def __init__(self, rvec, t, f, size):
        self.rvec, self.t, self.f, self.size = np.asarray(rvec, float), np.asarray(t, float), float(f), size

    @property
    def R(self):
        return rodrigues(self.rvec)

    def project(self, v):
        """Pixels (y down) and distance."""
        c = v @ self.R.T + self.t
        d = -c[:, 2]
        return np.stack([self.size[0] / 2 + self.f * c[:, 0] / d,
                         self.size[1] / 2 - self.f * c[:, 1] / d, d], 1)

    @property
    def centre(self):
        return -self.R.T @ self.t


def rodrigues(r):
    a = np.linalg.norm(r)
    if a < 1e-12:
        return np.eye(3)
    k = r / a
    K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K
