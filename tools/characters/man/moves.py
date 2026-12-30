"""Plain movements for any man, made by rule: standing at ease and walking on the spot. For men without a
game's clips, and to look at men with. Bones are aimed in the workshop's frame (x his left, y up, z ahead)."""
import numpy as np

from .body import FINGERS, _turn
from .raster import rodrigues

FPS = 30
G = np.array([[0, 0, -1.0], [0, 1, 0], [1, 0, 0]])  # game axes -> workshop axes


def _deg(x=0.0, y=0.0, z=0.0):
    x, y, z = np.radians([x, y, z])
    return rodrigues(np.array([0, y, 0])) @ rodrigues(np.array([x, 0, 0])) @ rodrigues(np.array([0, 0, z]))


def _unit(v):
    return v / np.linalg.norm(v)


class Body:
    """One moment: world rotation and place of every joint, set from the pelvis outwards."""

    def __init__(self, sk):
        self.sk = sk
        self.rest = {n: np.asarray(p, float) for n, _, p in sk}
        self.up = {n: p for n, p, _ in sk}
        self.R, self.at = {}, {}

    def put(self, n, R=None, at=None):
        """R: turn in the world; by default the joint goes along with its parent."""
        p = self.up[n]
        self.R[n] = R if R is not None else (self.R[p] if p else np.eye(3))
        self.at[n] = at if at is not None else self.at[p] + self.R[p] @ (self.rest[n] - self.rest[p])

    def aim(self, n, end, way, turn=None):
        """Point the bone from n to `end` along `way`, on top of an earlier turn."""
        turn = np.eye(3) if turn is None else turn
        self.put(n, _turn(turn @ (self.rest[end] - self.rest[n]), np.asarray(way, float)) @ turn)

    def leg(self, s, ankle, foot):
        """Bend the knee, forwards, so that the ankle gets where it should be."""
        thigh, calf, ft, ball = (f"{b}_{s}" for b in ("thigh", "calf", "foot", "ball"))
        self.put(thigh)
        hip = self.at[thigh]
        a, b = np.linalg.norm(self.rest[calf] - self.rest[thigh]), np.linalg.norm(self.rest[ft] - self.rest[calf])
        way = ankle - hip
        d = min(np.linalg.norm(way), (a + b) * 0.9995)
        way = way / np.linalg.norm(way)
        ahead = foot @ [0, 0, 1.0]
        ahead = ahead - way * (ahead @ way)
        ahead /= np.linalg.norm(ahead)
        c = (a * a + d * d - b * b) / (2 * a * d)
        knee = hip + way * a * c + ahead * a * np.sqrt(max(1 - c * c, 0))
        yaw = _deg(y=np.degrees(np.arctan2(foot[0, 2], foot[2, 2])))
        self.aim(thigh, calf, knee - hip, yaw)
        self.aim(calf, ft, hip + way * d - knee, yaw)
        self.put(ft, foot)
        self.put(ball, foot if foot[1, 2] > -0.05 else yaw)  # toes stay on the planks as the heel comes up

    def arm(self, s, upper, lower, curl):
        """upper, lower: which way the two halves of the arm point. curl: degrees at each finger joint."""
        sg = 1 if s == "l" else -1
        flip = np.array([sg, 1, 1])
        self.put(f"clavicle_{s}", self.R["spine_03"] @ _deg(z=-3 * sg))
        self.aim(f"upperarm_{s}", f"lowerarm_{s}", np.asarray(upper) * flip)
        self.aim(f"lowerarm_{s}", f"hand_{s}", np.asarray(lower) * flip, self.R[f"upperarm_{s}"])
        # the forearm rolls until the palm faces the thigh; its twist joint takes half
        rest = lambda a, b: _unit(self.rest[f"{b}_{s}"] - self.rest[f"{a}_{s}"])
        across, along = _unit(self.rest[f"index_01_{s}"] - self.rest[f"pinky_01_{s}"]), rest("hand", "middle_01")
        palm = -sg * np.cross(across, along)
        R, axis = self.R[f"lowerarm_{s}"], _unit(np.asarray(lower) * flip)
        off = lambda v: _unit(v - axis * (v @ axis))
        a, b = off(R @ palm), off(np.array([-sg, 0, -0.35]))
        roll = np.arctan2(np.cross(a, b) @ axis, a @ b)
        self.put(f"lowerarm_tw_{s}", rodrigues(axis * roll * 0.5) @ R)
        self.put(f"hand_{s}", rodrigues(axis * roll) @ R)
        self.fingers(s, curl)

    def hold(self, s, wrist, elbow, along, palm, curl, grip=False):
        """The hand goes to a place. elbow: which way it points out. along, palm: which way the hand and its palm face."""
        sg = 1 if s == "l" else -1
        up, low, hand = f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}"
        self.put(f"clavicle_{s}")
        # a raised arm takes the shoulder with it
        lift = np.clip((wrist[1] - self.at["neck_01"][1] + 25) / 40, 0, 1)
        self.put(f"clavicle_{s}", self.R["spine_03"] @ _deg(z=sg * (-3 + 14 * lift)))
        self.put(up)
        a, b = np.linalg.norm(self.rest[low] - self.rest[up]), np.linalg.norm(self.rest[hand] - self.rest[low])
        way = np.asarray(wrist, float) - self.at[up]
        d = min(np.linalg.norm(way), (a + b) * 0.995)
        way = _unit(way)
        out = _unit(np.asarray(elbow, float) - way * (np.asarray(elbow, float) @ way))
        c = (a * a + d * d - b * b) / (2 * a * d)
        joint = way * a * c + out * a * np.sqrt(max(1 - c * c, 0))
        self.aim(up, low, joint)
        self.aim(low, hand, way * d - joint, self.R[up])
        rest = lambda q, r: _unit(self.rest[f"{r}_{s}"] - self.rest[f"{q}_{s}"])
        across, own = _unit(self.rest[f"index_01_{s}"] - self.rest[f"pinky_01_{s}"]), rest("hand", "middle_01")
        face = -sg * np.cross(across, own)
        frame = lambda x, y: np.stack([_unit(x), _unit(y - _unit(x) * (y @ _unit(x))), np.cross(_unit(x), _unit(y - _unit(x) * (y @ _unit(x))))], 1)
        R = frame(np.asarray(along, float), np.asarray(palm, float)) @ frame(own, face).T
        # half of the hand's roll happens in the forearm
        axis, F = _unit(way * d - joint), self.R[low]
        off = lambda v: _unit(v - axis * (v @ axis))
        p, q = off(F @ across), off(R @ across)
        roll = np.arctan2(np.cross(p, q) @ axis, p @ q)
        self.put(f"lowerarm_tw_{s}", rodrigues(axis * roll * 0.5) @ F)
        self.put(hand, R)
        self.fingers(s, curl, grip)

    def fingers(self, s, curl, grip=False):
        """curl: degrees at each joint. grip: the thumb closes over the fingers instead of lying beside them."""
        sg = 1 if s == "l" else -1
        rest = lambda a, b: _unit(self.rest[f"{b}_{s}"] - self.rest[f"{a}_{s}"])
        across = _unit(self.rest[f"index_01_{s}"] - self.rest[f"pinky_01_{s}"])
        for f in FINGERS:
            n, (name, joint) = f"{f}_{s}", f.split("_")
            k, close = np.radians(curl), np.eye(3)
            if name == "thumb":
                k *= 0.4
                if grip:
                    own = rest("thumb_01", "thumb_02") if joint == "01" else rest("thumb_02", "thumb_03")
                    face, along = -sg * np.cross(across, rest("hand", "middle_01")), rest("hand", "middle_01")
                    goal = _unit(0.2 * own + 0.8 * face + 0.5 * along) if joint == "01" else _unit(own + 0.5 * face - 0.7 * across)
                    k, close = 0.0, _turn(own, goal)
            else:
                k *= {"index": 0.8, "middle": 1.0, "ring": 1.1, "pinky": 1.2}[name]
                if joint == "01":  # built with spread fingers; at rest they lie together
                    own = rest(f, f"{name}_02")
                    close = _turn(own, 0.25 * own + 0.75 * rest("middle_01", "middle_02"))
            self.put(n, self.R[self.up[n]] @ rodrigues(-sg * across * k) @ close)

    def rows(self):
        """Every joint's own turn and, for the pelvis, its place."""
        for n, p, _ in self.sk:
            if n not in self.R:
                follow = {"upperarm_tw": "upperarm"}.get(n[:-2])
                self.put(n, self.R[f"{follow}{n[-2:]}"] if follow else None)
        return {n: (self.R[p].T @ self.R[n] if p else self.R[n]) for n, p, _ in self.sk}, self.at["pelvis"]


def _trunk(b, at, pelvis, lean, bend, head):
    """at: shift of the pelvis. pelvis, head: turns in the world. lean, bend: degrees ahead and sideways, over the back."""
    b.put("pelvis", pelvis, b.rest["pelvis"] + at)
    for i, n in enumerate(("spine_01", "spine_02", "spine_03")):
        k = (i + 1) / 3
        b.put(n, _deg(lean * k, 0, bend * k) @ (pelvis if i == 0 else np.eye(3)))
    b.put("neck_01", 0.5 * (b.R["spine_03"] + head))
    u, _, vt = np.linalg.svd(b.R["neck_01"])
    b.R["neck_01"] = u @ vt
    b.put("head", head)


def _flat(b, s, x, z, out):
    """Sole on the ground: place of the ankle and turn of the foot."""
    sg = 1 if s == "l" else -1
    return np.array([sg * x, b.rest[f"foot_{s}"][1], z]), _deg(y=sg * out)


def stand(sk, seconds=8.0):
    """At ease: weight on the left leg, right knee loose, breathing, looking a little about."""
    out = []
    for t in np.arange(0, seconds, 1 / FPS) / seconds * 2 * np.pi:
        b = Body(sk)
        breath, sway = np.sin(2 * t), np.sin(t)
        _trunk(b, np.array([3.2 + 0.5 * sway, -1.6 + 0.12 * breath, 0.6 * np.cos(t)]), _deg(y=-4, z=2.6), 1.5 - 0.5 * breath, -1.2 + 0.4 * sway,
               _deg(2.5, 9 + 4 * np.sin(t + 1), -1.5))
        for s, x, z, o in (("l", 12.5, -1.0, 9), ("r", 14.5, 7.0, 20)):
            b.leg(s, *_flat(b, s, x, z, o))
        w = 0.01 * breath
        b.arm("l", (0.17 + w, -1, -0.05), (0.03, -1, 0.26), 17)
        b.arm("r", (0.20 + w, -1, -0.09), (0.02, -1, 0.34), 20)
        out.append(b.rows())
    return out


def _step_at(sk, s, at, step, stance=0.62):
    """Ankle and turn of one foot at a point of its own cycle: heel first, flat, over the ball, then forward."""
    rest = {n: np.asarray(p, float) for n, _, p in sk}
    sg = 1 if s == "l" else -1
    ankle, ball = rest[f"foot_{s}"], rest[f"ball_{s}"]
    front = step * stance / 2 - 2.0
    if at < stance:
        z, lift = front - step * at, 0.0
        pitch = np.interp(at, [0, 0.07, 0.36, stance], [-17, 0, 0, 38])
    else:
        k = (at - stance) / (1 - stance)
        z, lift = front - step * stance * (1 - k * k * (3 - 2 * k)), 5.5 * np.sin(np.pi * k) ** 1.2
        pitch = np.interp(k, [0, 0.35, 0.8, 1], [38, 24, -12, -17])
    # it turns about the heel in front of him and about the ball behind him
    R, yaw = _deg(pitch, sg * 7), _deg(y=sg * 7)
    pivot = np.array([0, -ankle[1], -4.0 if pitch < 0 else ball[2] - ankle[2]])
    return np.array([sg * 8.5, ankle[1] + lift, z]) + yaw @ pivot - R @ pivot, R


def _reach(sk, ankle, s):
    """How far the pelvis must sink for this leg to reach."""
    rest = {n: np.asarray(p, float) for n, _, p in sk}
    hip = rest[f"thigh_{s}"]
    leg = 0.99 * (np.linalg.norm(rest[f"calf_{s}"] - hip) + np.linalg.norm(rest[f"foot_{s}"] - rest[f"calf_{s}"]))
    return hip[1] - ankle[1] - np.sqrt(max(leg ** 2 - (ankle[2] - hip[2]) ** 2 - (ankle[0] - hip[0]) ** 2, 0))


def walk(sk, speed=115.0, cycle=1.1):
    """On the spot: the ground passes under him at `speed`, in centimetres a second."""
    out = []
    step = speed * cycle
    times = np.arange(0, 1, 1 / (cycle * FPS))
    # he sinks just as far as his legs need to reach the ground
    sink = [max(_reach(sk, _step_at(sk, s, at, step)[0], s) for s, at in (("l", u), ("r", (u + 0.5) % 1))) for u in times]
    k = np.arange(-4, 5)
    sink = [max(sink[(i + j) % len(sink)] - 0.12 * j * j for j in k) for i in range(len(sink))]
    for u, low in zip(times, sink):
        b = Body(sk)
        feet = {s: _step_at(sk, s, at, step) for s, at in (("l", u), ("r", (u + 0.5) % 1))}
        w = 2 * np.pi * u
        _trunk(b, np.array([1.8 * np.sin(w), -low, 0]), _deg(3, -6 * np.cos(w), -2.2 * np.sin(w)), 4, 1.0 * np.sin(w),
               _deg(2, 0, 0))
        b.R["spine_03"] = _deg(y=6 * np.cos(w)) @ b.R["spine_03"]
        for s in "lr":
            b.leg(s, *feet[s])
        for s, sg in (("l", -1), ("r", 1)):  # each arm goes with the other leg
            k = sg * np.cos(w)
            b.arm(s, (0.17, -1, 0.02 + 0.36 * k), (0.05, -1, 0.34 + 0.52 * k), 24)
        out.append(b.rows())
    return out


def _reach_for(b, s, wrist, elbow):
    """Which way the halves of an arm point, for `arm`, to get the wrist to a place. `elbow`: which way it goes out."""
    b.put(f"clavicle_{s}", b.R["spine_03"] @ _deg(z=-3 if s == "l" else 3))
    b.put(f"upperarm_{s}")
    shoulder, flip = b.at[f"upperarm_{s}"], np.array([1 if s == "l" else -1, 1, 1])
    rest = [b.rest[f"{n}_{s}"] for n in ("upperarm", "lowerarm", "hand")]
    a, c = np.linalg.norm(rest[1] - rest[0]), np.linalg.norm(rest[2] - rest[1])
    way = wrist - shoulder
    d = min(np.linalg.norm(way), (a + c) * 0.999)
    way = _unit(way)
    out = _unit(np.asarray(elbow, float) * flip - way * (np.asarray(elbow, float) * flip @ way))
    k = (a * a + d * d - c * c) / (2 * a * d)
    upper = way * k + out * np.sqrt(max(1 - k * k, 0))
    return upper * flip, _unit(way * d - upper * a) * flip


def beside_rail(sk, seconds=8.0, high=108.0, away=46.0):
    """Left hand flat on a rail beside him, `high` over the ground and `away` from his middle. He looks out over it."""
    out = []
    for t in np.arange(0, seconds, 1 / FPS) / seconds * 2 * np.pi:
        b = Body(sk)
        breath, sway = np.sin(2 * t), np.sin(t)
        _trunk(b, np.array([4.6 + 0.4 * sway, -1.9 + 0.1 * breath, 0.5 * np.cos(t)]), _deg(y=6, z=2.4), 4.0 - 0.5 * breath, 2.0 + 0.3 * sway,
               _deg(3, 24 + 5 * np.sin(t + 1), -2))
        for s, x, z, o in (("l", 12.0, -2.0, 12), ("r", 13.5, 10.0, 24)):
            b.leg(s, *_flat(b, s, x, z, o))
        # the wrist stays where it is while he breathes; it is above the palm
        b.arm("l", *_reach_for(b, "l", np.array([away - 7.0, high + 4.0, 9.0]), (0.4, -0.3, -1.0)), 10)
        hand = {n: b.rest[f"{n}_l"] for n in ("hand", "middle_01", "index_01", "pinky_01")}
        along, across = _unit(hand["middle_01"] - hand["hand"]), hand["index_01"] - hand["pinky_01"]
        palm = -np.cross(_unit(across - along * (across @ along)), along)
        to, down = _unit(np.array([0.85, 0, 0.55])), np.array([0, -1.0, 0])
        b.put("hand_l", np.stack([to, down, np.cross(to, down)], 1) @ np.stack([along, palm, np.cross(along, palm)], 1).T)
        for f in FINGERS:
            name, joint = f.split("_")
            bend = _unit(np.cross(along, palm)) * np.radians({"01": 3.0, "02": 4.0, "03": 4.0}[joint] * (0.5 if name == "thumb" else 1))
            b.put(f"{f}_l", b.R[b.up[f"{f}_l"]] @ rodrigues(bend))
        w = 0.01 * breath
        b.arm("r", (0.20 + w, -1, -0.09), (0.02, -1, 0.34), 20)
        out.append(b.rows())
    return out


def rail(sk, seconds=10.0, high=98.0, ahead=34.0):
    """Both hands on a rail in front of him: he leans on it, one knee loose, and looks out along the horizon.
    high, ahead: the top of the rail, in centimetres above his feet and before his ankles."""
    out = []
    for t in np.arange(0, seconds, 1 / FPS) / seconds * 2 * np.pi:
        b = Body(sk)
        breath, sway = np.sin(3 * t), np.sin(t)
        _trunk(b, np.array([-2.6 + 0.7 * sway, -2.2 + 0.1 * breath, 3.0 + 0.4 * np.cos(t)]), _deg(4, 5, -2.4), 11 - 0.6 * breath, 1.6 - 0.4 * sway,
               _deg(4 + 1.5 * np.sin(t + 2), -16 + 9 * np.sin(t + 0.6), 1.5))
        for s, x, z, o in (("r", 12.0, -2.0, 10), ("l", 15.0, -13.0, 22)):
            b.leg(s, *_flat(b, s, x, z, o))
        b.hold("l", (27, high + 5.5, ahead - 5), (1, -0.5, -0.5), (-0.30, -0.25, 1), (0, -1, -0.15), 24)
        b.hold("r", (-24, high + 5.5, ahead - 6), (-1, -0.4, -0.6), (0.25, -0.30, 1), (0, -1, -0.15), 28)
        out.append(b.rows())
    return out


def rope(sk, seconds=10.0, beside=36.0, ahead=16.0):
    """One hand holds an upright rope on his right, at the height of his eyes; the other hangs. Weight on the leg by the rope."""
    eyes = {n: np.asarray(p, float) for n, _, p in sk}["head"][1] + 4
    out = []
    for t in np.arange(0, seconds, 1 / FPS) / seconds * 2 * np.pi:
        b = Body(sk)
        breath, sway = np.sin(3 * t), np.sin(t)
        _trunk(b, np.array([-5.0 + 0.8 * sway, -1.8 + 0.12 * breath, 0.5 * np.cos(t)]), _deg(0, 6, -3.2), 1.0 - 0.5 * breath, 2.2 - 0.5 * sway,
               _deg(-1, 14 + 7 * np.sin(t + 1), 2))
        for s, x, z, o in (("r", 11.5, 0.0, 12), ("l", 16.5, 6.0, 20)):
            b.leg(s, *_flat(b, s, x, z, o))
        # the rope runs up through the fist: palm inwards, fingers round it
        b.hold("r", (-beside - 4.5, eyes - 6, ahead - 6), (-0.8, -1, -0.3), (0.25, 0.35, 1), (1, 0, -0.25), 68, grip=True)
        b.arm("l", (0.19 + 0.01 * breath, -1, -0.04), (0.03, -1, 0.28), 19)
        out.append(b.rows())
    return out


MOVES = {"stand": stand, "walk": walk, "rail": rail, "rope": rope, "beside_rail": beside_rail}
SLOW = ("stand", "rail", "rope", "beside_rail")


def _quat(R):
    """x, y, z, w."""
    k = np.array([[R[0, 0] - R[1, 1] - R[2, 2], 0, 0, 0], [R[0, 1] + R[1, 0], R[1, 1] - R[0, 0] - R[2, 2], 0, 0],
                  [R[0, 2] + R[2, 0], R[1, 2] + R[2, 1], R[2, 2] - R[0, 0] - R[1, 1], 0],
                  [R[2, 1] - R[1, 2], R[0, 2] - R[2, 0], R[1, 0] - R[0, 1], R[0, 0] + R[1, 1] + R[2, 2]]]) / 3
    v = np.linalg.eigh(k)[1][:, -1]
    return v if v[3] >= 0 else -v


def clip(sk, name):
    """As gltf.read_clips gives them: turns about the game's axes, metres."""
    from .body import workshop_to_game
    frames = MOVES[name](sk)
    frames = frames + frames[:1]  # it loops
    t = np.arange(len(frames), dtype=np.float32) / FPS
    if name in SLOW:  # a sixth of a second between keys is plenty, and keeps the file small
        keep = np.unique(np.r_[np.arange(0, len(frames), 5), len(frames) - 1])
        frames, t = [frames[i] for i in keep], t[keep]
    ch = [("pelvis", "translation", t, np.float32([workshop_to_game(p) for _, p in frames]))]
    for n, _, _ in sk:
        q = np.array([_quat(G.T @ f[n] @ G) for f, _ in frames])
        for i in range(1, len(q)):
            if q[i] @ q[i - 1] < 0:
                q[i] = -q[i]
        if np.abs(q - q[0]).max() < 1e-5:
            if np.abs(q[0] - [0, 0, 0, 1]).max() > 1e-5:  # holds still
                ch.append((n, "rotation", t[[0, -1]], q[[0, -1]].astype(np.float32)))
        else:
            ch.append((n, "rotation", t, q.astype(np.float32)))
    return dict(name=name, channels=ch, extras=dict(loop=True))
