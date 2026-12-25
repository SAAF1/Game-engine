// Works out where every vertex ends up, in any animated pose. Written apart from the cooking code so
// that it can check it: it reads the source and the cooked file the same way and compares them.

const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

function multiply(a, b) {
  const out = new Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  }
  return out;
}

function compose([x, y, z], [i, j, k, w], [sx, sy, sz]) {
  return [
    (1 - 2 * (j * j + k * k)) * sx, 2 * (i * j + k * w) * sx, 2 * (i * k - j * w) * sx, 0,
    2 * (i * j - k * w) * sy, (1 - 2 * (i * i + k * k)) * sy, 2 * (j * k + i * w) * sy, 0,
    2 * (i * k + j * w) * sz, 2 * (j * k - i * w) * sz, (1 - 2 * (i * i + j * j)) * sz, 0,
    x, y, z, 1,
  ];
}

/** All values of an accessor as plain numbers, with normalized integers already divided out. */
function numbers(accessor) {
  if (!accessor) return null;
  const size = accessor.getElementSize(), out = new Float64Array(accessor.getCount() * size), element = [];
  for (let i = 0; i < accessor.getCount(); i++) out.set(accessor.getElement(i, element), i * size);
  return out;
}

function normalize(q) {
  const size = Math.hypot(...q) || 1;
  return q.map((v) => v / size);
}

function slerp(a, b, t) {
  let dot = a.reduce((sum, v, i) => sum + v * b[i], 0);
  const sign = dot < 0 ? -1 : 1;
  dot = Math.min(1, dot * sign);
  if (dot > 0.9999995) return normalize(a.map((v, i) => v + (b[i] * sign - v) * t));
  const angle = Math.acos(dot), over = Math.sin(angle);
  const wa = Math.sin((1 - t) * angle) / over, wb = (Math.sin(t * angle) / over) * sign;
  return a.map((v, i) => v * wa + b[i] * wb);
}

function sample({ times, values, mode, path }, time, size) {
  const at = (key, part = 0) => {
    const start = mode === 'CUBICSPLINE' ? (key * 3 + part) * size : key * size;
    return Array.from(values.subarray(start, start + size));
  };
  const middle = mode === 'CUBICSPLINE' ? 1 : 0, last = times.length - 1;
  const finish = (v) => (path === 'rotation' ? normalize(v) : v);
  if (time <= times[0]) return finish(at(0, middle));
  if (time >= times[last]) return finish(at(last, middle));
  let key = 0;
  while (times[key + 1] <= time) key++;
  const length = times[key + 1] - times[key], t = (time - times[key]) / length;
  if (mode === 'STEP') return finish(at(key));
  if (mode === 'CUBICSPLINE') {
    const [p0, m0, p1, m1] = [at(key, 1), at(key, 2), at(key + 1, 1), at(key + 1, 0)], t2 = t * t, t3 = t2 * t;
    return finish(p0.map((p, i) => (2 * t3 - 3 * t2 + 1) * p + (t3 - 2 * t2 + t) * length * m0[i]
      + (3 * t2 - 2 * t3) * p1[i] + (t3 - t2) * length * m1[i]));
  }
  if (path === 'rotation') return slerp(normalize(at(key)), normalize(at(key + 1)), t);
  return at(key).map((v, i) => v + (at(key + 1)[i] - v) * t);
}

/** A model unpacked for posing. `rootTurn` is a rotation put above everything. */
export class Poser {
  constructor(document, rootTurn) {
    const root = document.getRoot();
    this.base = rootTurn ? compose([0, 0, 0], rootTurn, [1, 1, 1]) : IDENTITY;
    this.nodes = root.listNodes();
    this.index = new Map(this.nodes.map((n, i) => [n, i]));
    this.parents = this.nodes.map((n) => this.index.get(n.getParentNode()) ?? -1);
    this.skins = new Map(root.listSkins().map((skin) => [skin, {
      joints: skin.listJoints().map((j) => this.index.get(j)),
      inverse: numbers(skin.getInverseBindMatrices()),
    }]));
    const meshes = new Map(root.listMeshes().map((mesh) => [mesh, mesh.listPrimitives().map((p) => ({
      position: numbers(p.getAttribute('POSITION')),
      joints: numbers(p.getAttribute('JOINTS_0')),
      weights: numbers(p.getAttribute('WEIGHTS_0')),
      targets: p.listTargets().map((t) => numbers(t.getAttribute('POSITION'))),
    }))]));
    this.parts = this.nodes.flatMap((node, i) => (meshes.get(node.getMesh()) ?? []).map((data, primitive) => ({
      ...data, node: i, primitive, name: node.getName(), skin: this.skins.get(node.getSkin()),
    })));
    this.clips = root.listAnimations().map((clip) => {
      const channels = clip.listChannels().filter((c) => c.getTargetNode()).map((c) => ({
        node: this.index.get(c.getTargetNode()), path: c.getTargetPath(), mode: c.getSampler().getInterpolation(),
        times: numbers(c.getSampler().getInput()), values: numbers(c.getSampler().getOutput()),
      }));
      return { name: clip.getName(), channels, length: channels.reduce((m, c) => Math.max(m, c.times.at(-1)), 0) };
    });
  }

  /** `clip`: which animation, at `time`. `target`: one face shape fully on, instead of the default weights. */
  pose({ clip, time = 0, target } = {}) {
    const local = this.nodes.map((n) => ({
      translation: n.getTranslation(), rotation: n.getRotation(), scale: n.getScale(),
      weights: n.getWeights().length ? n.getWeights() : n.getMesh()?.getWeights() ?? [],
    }));
    for (const channel of clip === undefined ? [] : this.clips[clip].channels) {
      const size = { translation: 3, rotation: 4, scale: 3 }[channel.path]
        ?? this.nodes[channel.node].getMesh().listPrimitives()[0].listTargets().length;
      local[channel.node][channel.path] = sample(channel, time, size);
    }
    const world = new Array(this.nodes.length);
    const place = (i) => world[i] ??= multiply(
      this.parents[i] < 0 ? this.base : place(this.parents[i]),
      compose(local[i].translation, local[i].rotation, local[i].scale),
    );
    this.nodes.forEach((_, i) => place(i));
    const palettes = new Map();
    const palette = (skin) => {
      if (!palettes.has(skin)) {
        palettes.set(skin, skin.joints.map((j, k) => multiply(world[j], skin.inverse?.subarray(k * 16, k * 16 + 16) ?? IDENTITY)));
      }
      return palettes.get(skin);
    };

    return this.parts.map((part) => {
      const { position, joints, weights, targets, skin } = part, out = new Float64Array(position.length);
      const shapes = targets.map((data, t) => ({ data, w: target === undefined ? local[part.node].weights[t] ?? 0 : +(t === target) }))
        .filter((s) => s.w !== 0 && s.data);
      const matrices = skin && palette(skin), p = [0, 0, 0];
      for (let v = 0; v < position.length; v += 3) {
        for (let c = 0; c < 3; c++) {
          p[c] = position[v + c];
          for (const { data, w } of shapes) p[c] += data[v + c] * w;
        }
        const add = (m, w) => {
          for (let r = 0; r < 3; r++) out[v + r] += w * (m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
        };
        if (!skin) { add(world[part.node], 1); continue; }
        const first = (v / 3) * 4;
        const total = weights[first] + weights[first + 1] + weights[first + 2] + weights[first + 3] || 1;
        for (let k = 0; k < 4; k++) if (weights[first + k]) add(matrices[joints[first + k]], weights[first + k] / total);
      }
      return out;
    });
  }

  get targetCount() { return Math.max(0, ...this.parts.map((p) => p.targets.length)); }

  /** Rest, every face shape alone, and `steps` moments of every clip. */
  *moments(steps = 5) {
    yield { label: 'rest' };
    for (let target = 0; target < this.targetCount; target++) yield { label: `face shape ${target}`, target };
    for (const [clip, { name, length }] of this.clips.entries()) {
      // Off the ends and off round numbers, so that times fall between keys.
      for (let i = 0; i < steps; i++) {
        const time = (length * (i + 0.37)) / steps;
        yield { label: `${name} at ${time.toFixed(3)} s`, clip, time };
      }
    }
  }
}

/** The largest distance between the same vertex in two files, over many poses. */
export function comparePoses(source, cooked, steps) {
  const worst = { millimetres: 0, where: 'nowhere' };
  let poses = 0;
  for (const moment of source.moments(steps)) {
    poses++;
    const [a, b] = [source.pose(moment), cooked.pose(moment)];
    a.forEach((points, part) => {
      const { name } = source.parts[part], other = b[part];
      if (other?.length !== points.length) throw new Error(`"${name}" has a different number of vertices`);
      for (let v = 0; v < points.length; v += 3) {
        const mm = 1000 * Math.hypot(points[v] - other[v], points[v + 1] - other[v + 1], points[v + 2] - other[v + 2]);
        if (!(mm <= worst.millimetres)) Object.assign(worst, { millimetres: mm, where: `${name}, ${moment.label}` });
      }
    });
  }
  return { ...worst, poses };
}

/** The vertex that a face shape moves most, and how far. */
function mostMoved(deltas) {
  let best = 0, far = 0;
  for (let v = 0; v < deltas.length; v += 3) {
    const d = Math.hypot(deltas[v], deltas[v + 1], deltas[v + 2]);
    if (d > far) [best, far] = [v / 3, d];
  }
  return { vertex: best, millimetres: far * 1000 };
}

/** For every joint that moves this part, the vertex it holds most. */
function mostHeld({ joints, weights }) {
  const best = new Map();
  weights?.forEach((w, i) => { if (w > (best.get(joints[i])?.w ?? 0)) best.set(joints[i], { w, vertex: Math.floor(i / 4) }); });
  return [...best.values()].map((b) => b.vertex);
}

/**
 * Where some of the source's vertices are in every pose, for `load-check` to compare with Bevy.
 * Chosen so that losing any joint or face shape shows, plus a few spread over each part.
 */
export function expectedPoses(source, { skins, textures, allowed }, spread = 8) {
  const round = (v) => Math.round(v * 1e6) / 1e6;
  const parts = source.parts.filter((p) => p.primitive === 0).map((part) => {
    const count = part.position.length / 3, some = Array.from({ length: Math.min(spread, count) }, (_, i) => Math.floor((i * count) / Math.min(spread, count)));
    const moved = part.targets.map((deltas, i) => {
      const { vertex, millimetres } = mostMoved(deltas ?? []);
      if (millimetres > 0 && millimetres <= allowed) {
        throw new Error(`face shape ${i} of "${part.name}" moves nothing more than ${millimetres.toFixed(2)} mm, so a check with ${allowed} mm allowed wouldn't notice losing it`);
      }
      return vertex;
    });
    return { part, count, some, moved, held: mostHeld(part) };
  });
  const moments = [...source.moments()].map((moment) => {
    const posed = source.pose(moment), wanted = {};
    for (const { part, count, some, moved, held } of parts) {
      if (moment.target !== undefined && !(moment.target < part.targets.length)) continue;
      const points = posed[source.parts.indexOf(part)], chosen = moment.target === undefined ? [...some, ...held] : [...some, moved[moment.target]];
      wanted[part.name] = {
        joints: part.skin?.joints.length ?? 0, face_shapes: part.targets.length, vertices: count,
        points: [...new Set(chosen)].map((v) => [v, Array.from(points.subarray(v * 3, v * 3 + 3), round)]),
      };
    }
    return {
      label: moment.label, clip: moment.clip === undefined ? null : source.clips[moment.clip].name,
      time: moment.time ?? 0, face_shape: moment.target ?? null, parts: wanted,
    };
  });
  return `${JSON.stringify({ skins, animations: source.clips.map((c) => c.name), textures, allowed, moments })}\n`;
}
