#!/usr/bin/env node
// Generates the public test character: a plain mannequin with everything the cooker has to keep.
// 32 joints, 2 animations, 30 face shapes, 3 detail levels and 4 textures, all from the numbers below.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document, Logger } from '@gltf-transform/core';
import { EXTMeshoptCompression } from '@gltf-transform/extensions';
import { quantize, reorder } from '@gltf-transform/functions';
import { MeshoptEncoder } from 'meshoptimizer';
import sharp from 'sharp';
import { newIO } from './src/read.mjs';

// ---- Skeleton: name, parent, rest position in metres. He faces +Z, as glTF asks. His left is +X.
const SIDES = [['l', 1], ['r', -1]];
const JOINTS = [
  ['hips', null, [0, 0.96, 0]], ['spine', 'hips', [0, 1.1, 0]], ['chest', 'spine', [0, 1.28, 0]],
  ['neck', 'chest', [0, 1.5, -0.01]], ['head', 'neck', [0, 1.59, 0]], ['jaw', 'head', [0, 1.62, 0.02]],
  ['eye_l', 'head', [0.032, 1.685, 0.075]], ['eye_r', 'head', [-0.032, 1.685, 0.075]],
  ...SIDES.flatMap(([s, x]) => [
    [`clavicle_${s}`, 'chest', [0.03 * x, 1.44, 0]], [`upperarm_${s}`, `clavicle_${s}`, [0.18 * x, 1.43, 0]],
    [`forearm_${s}`, `upperarm_${s}`, [0.32 * x, 1.19, 0]], [`hand_${s}`, `forearm_${s}`, [0.43 * x, 0.97, 0.03]],
    [`thumb1_${s}`, `hand_${s}`, [0.43 * x, 0.945, 0.055]], [`thumb2_${s}`, `thumb1_${s}`, [0.437 * x, 0.915, 0.078]],
    [`fingers1_${s}`, `hand_${s}`, [0.468 * x, 0.885, 0.04]], [`fingers2_${s}`, `fingers1_${s}`, [0.485 * x, 0.845, 0.045]],
    [`thigh_${s}`, 'hips', [0.095 * x, 0.92, 0]], [`shin_${s}`, `thigh_${s}`, [0.105 * x, 0.5, 0.01]],
    [`foot_${s}`, `shin_${s}`, [0.11 * x, 0.09, -0.015]], [`toe_${s}`, `foot_${s}`, [0.115 * x, 0.03, 0.11]],
  ]),
];
const REST = Object.fromEntries(JOINTS.map(([name, , at]) => [name, at]));
const INDEX = Object.fromEntries(JOINTS.map(([name], i) => [name, i]));

// ---- Body: tubes through rings of [center, half width, half depth, { joint: weight }].
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const blend = (a, b, t) => ({ [a]: 1 - t, [b]: t });
const TUBES = [
  { region: 'shirt', axis: 'y', rings: [
    [[0, 0.95, 0], 0.165, 0.115, { hips: 1 }], [[0, 1.02, 0], 0.158, 0.11, blend('hips', 'spine', 0.4)],
    [[0, 1.12, 0], 0.148, 0.105, blend('spine', 'chest', 0.2)], [[0, 1.22, 0.005], 0.162, 0.115, blend('spine', 'chest', 0.6)],
    [[0, 1.32, 0.008], 0.178, 0.122, { chest: 1 }], [[0, 1.4, 0.004], 0.176, 0.112, { chest: 1 }],
    [[0, 1.455, 0], 0.13, 0.088, { chest: 1 }], [[0, 1.485, -0.004], 0.075, 0.068, blend('chest', 'neck', 0.4)]] },
  { region: 'skin', axis: 'y', rings: [
    [[0, 1.45, -0.005], 0.062, 0.06, { neck: 1 }], [[0, 1.52, -0.004], 0.056, 0.058, { neck: 1 }],
    [[0, 1.58, 0.0], 0.056, 0.06, blend('neck', 'head', 0.5)], [[0, 1.62, 0.0], 0.05, 0.055, { head: 1 }]] },
  ...SIDES.flatMap(([s, x]) => {
    const [clavicle, upper, fore, hand] = ['clavicle', 'upperarm', 'forearm', 'hand'].map((n) => `${n}_${s}`);
    const [f1, f2, t1, t2] = ['fingers1', 'fingers2', 'thumb1', 'thumb2'].map((n) => `${n}_${s}`);
    const [thigh, shin, foot, toe] = ['thigh', 'shin', 'foot', 'toe'].map((n) => `${n}_${s}`);
    const along = (a, b, t) => mix(REST[a], REST[b], t);
    const tip = (a, b, reach) => mix(REST[a], REST[b], 1 + reach);
    return [
      { region: 'shirt', axis: 'x', rings: [
        [[0.1 * x, 1.42, 0], 0.075, 0.08, { [clavicle]: 0.5, chest: 0.5 }], [[0.155 * x, 1.425, 0], 0.07, 0.072, blend(clavicle, upper, 0.4)],
        [along(upper, fore, 0.12), 0.058, 0.062, { [upper]: 1 }], [along(upper, fore, 0.5), 0.05, 0.053, { [upper]: 1 }],
        [along(upper, fore, 0.9), 0.045, 0.047, blend(upper, fore, 0.35)], [along(fore, hand, 0.1), 0.046, 0.046, blend(upper, fore, 0.7)],
        [along(fore, hand, 0.45), 0.047, 0.047, { [fore]: 1 }]] },
      { region: 'skin', axis: 'x', rings: [
        [along(fore, hand, 0.35), 0.037, 0.04, { [fore]: 1 }], [along(fore, hand, 0.7), 0.031, 0.034, { [fore]: 1 }],
        [along(fore, hand, 0.97), 0.024, 0.03, blend(fore, hand, 0.5)], [along(hand, f1, 0.4), 0.02, 0.04, { [hand]: 1 }],
        [along(hand, f1, 0.9), 0.016, 0.043, blend(hand, f1, 0.4)], [along(f1, f2, 0.6), 0.014, 0.038, blend(f1, f2, 0.3)],
        [along(f1, f2, 1.4), 0.012, 0.034, { [f2]: 1 }], [tip(f1, f2, 1.0), 0.005, 0.02, { [f2]: 1 }]] },
      { region: 'skin', axis: 'x', rings: [
        [along(hand, t1, 0.4), 0.014, 0.014, { [hand]: 1 }], [REST[t1], 0.013, 0.013, blend(hand, t1, 0.6)],
        [along(t1, t2, 0.8), 0.011, 0.011, blend(t1, t2, 0.4)], [tip(t1, t2, 0.8), 0.006, 0.006, { [t2]: 1 }]] },
      { region: 'trousers', axis: 'y', rings: [
        [[0.075 * x, 1.0, 0], 0.09, 0.112, { hips: 1 }], [[0.082 * x, 0.93, 0], 0.092, 0.112, blend('hips', thigh, 0.3)],
        [along(thigh, shin, 0.12), 0.09, 0.103, { [thigh]: 0.8, hips: 0.2 }], [along(thigh, shin, 0.5), 0.076, 0.083, { [thigh]: 1 }],
        [along(thigh, shin, 0.9), 0.063, 0.068, blend(thigh, shin, 0.3)], [along(shin, foot, 0.08), 0.062, 0.067, blend(thigh, shin, 0.7)],
        [along(shin, foot, 0.35), 0.064, 0.072, { [shin]: 1 }], [along(shin, foot, 0.8), 0.058, 0.066, { [shin]: 1 }]] },
      { region: 'shoes', axis: 'y', rings: [
        [along(shin, foot, 0.7), 0.04, 0.043, { [shin]: 1 }], [along(shin, foot, 0.95), 0.038, 0.045, blend(shin, foot, 0.5)],
        [mix(REST[foot], REST[toe], 0.2), 0.04, 0.062, { [foot]: 1 }], [mix(REST[foot], REST[toe], 0.65), 0.044, 0.04, { [foot]: 1 }],
        [mix(REST[foot], REST[toe], 1.0), 0.046, 0.028, blend(foot, toe, 0.5)], [mix(REST[foot], REST[toe], 1.45), 0.04, 0.02, { [toe]: 1 }],
        [mix(REST[foot], REST[toe], 1.65), 0.015, 0.009, { [toe]: 1 }]] },
    ];
  }),
];

// ---- Head: a sphere pushed into shape. The same function makes the 30 face shapes.
const bump = (p, [x, y, z], r) => Math.exp(-((p[0] - x) ** 2 + (p[1] - y) ** 2 + (p[2] - z) ** 2) / (r * r));
const add = (p, d, w) => { for (let i = 0; i < 3; i++) p[i] += d[i] * w; };
const EYE = (x) => [0.032 * x, 1.685, 0.085], BROW = (x) => [0.034 * x, 1.708, 0.092];
const MOUTH = [0, 1.622, 0.096], CORNER = (x) => [0.026 * x, 1.622, 0.086], CHEEK = (x) => [0.045 * x, 1.65, 0.075];
const push = (at, move, r) => (p, q) => add(q, move, bump(p, at, r));
const both = (make) => [1, -1].map(make);
const all = (...parts) => (p, q) => parts.flat().forEach((f) => f(p, q));
const FACE_SHAPES = {
  jaw_open: all(push([0, 1.6, 0.08], [0, -0.022, -0.006], 0.035)),
  ...Object.fromEntries(SIDES.flatMap(([s, x]) => [
    [`blink_${s}`, push(EYE(x), [0, -0.008, 0.002], 0.011)], [`eye_wide_${s}`, push(EYE(x), [0, 0.005, 0], 0.013)],
    [`squint_${s}`, push([0.032 * x, 1.672, 0.085], [0, 0.005, 0.001], 0.012)], [`brow_up_${s}`, push(BROW(x), [0, 0.008, 0], 0.016)],
    [`brow_down_${s}`, push(BROW(x), [-0.002 * x, -0.007, 0.001], 0.016)], [`smile_${s}`, push(CORNER(x), [0.008 * x, 0.009, -0.004], 0.018)],
    [`frown_${s}`, push(CORNER(x), [0.002 * x, -0.009, -0.002], 0.016)], [`cheek_puff_${s}`, push(CHEEK(x), [0.008 * x, 0, 0.006], 0.024)],
    [`stretch_${s}`, push(CORNER(x), [0.011 * x, -0.002, -0.004], 0.016)], [`sneer_${s}`, push([0.014 * x, 1.655, 0.1], [0, 0.005, 0.001], 0.012)],
  ])),
  pucker: all(both((x) => push(CORNER(x), [-0.01 * x, 0, 0.004], 0.016)), push(MOUTH, [0, 0, 0.008], 0.016)),
  lips_up: push([0, 1.632, 0.1], [0, 0.007, 0], 0.014), lips_down: push([0, 1.612, 0.096], [0, -0.007, 0], 0.014),
  lips_in: push(MOUTH, [0, 0, -0.007], 0.015), jaw_left: push([0, 1.6, 0.075], [0.009, 0, 0], 0.035),
  jaw_right: push([0, 1.6, 0.075], [-0.009, 0, 0], 0.035), jaw_forward: push([0, 1.6, 0.08], [0, 0, 0.009], 0.032),
  nose_wrinkle: push([0, 1.68, 0.1], [0, 0.004, 0.002], 0.013), chin_raise: push([0, 1.59, 0.085], [0, 0.007, 0.003], 0.018),
};
const SCULPT = all(
  push([0, 1.655, 0.1], [0, -0.004, 0.022], 0.013), push([0, 1.672, 0.096], [0, 0, 0.011], 0.012), // nose
  both((x) => push(EYE(x), [0, 0, -0.011], 0.014)), both((x) => push(BROW(x), [0, 0, 0.004], 0.015)),
  push([0, 1.63, 0.098], [0, 0, 0.005], 0.009), push([0, 1.614, 0.094], [0, 0, 0.005], 0.009), push(MOUTH, [0, 0, -0.004], 0.006), // lips
  push([0, 1.585, 0.08], [0, -0.004, 0.009], 0.02), // chin
  both((x) => push([0.077 * x, 1.665, -0.004], [0.017 * x, 0, -0.006], 0.014)), // ears
);

// ---- Mesh building.
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v) => { const l = Math.hypot(...v) || 1; return v.map((c) => c / l); };
/** Each region is a quarter of the texture: [u, v] of its corner. */
const QUARTER = { skin: [0, 0], shirt: [0.5, 0], trousers: [0, 0.5], shoes: [0.5, 0.5] };

class Builder {
  positions = []; uvs = []; bones = []; triangles = []; shapes = null; seams = [];
  grid(rows, columns, point, region, bone) {
    const first = this.positions.length, [u0, v0] = QUARTER[region];
    for (let r = 0; r <= rows; r++) for (let c = 0; c <= columns; c++) {
      // The last column repeats the first, for the texture. Same place exactly, so there is no crack.
      this.positions.push(point(r / rows, (c % columns) / columns));
      this.uvs.push([u0 + 0.01 + (0.48 * c) / columns, v0 + 0.01 + (0.48 * r) / rows]);
      this.bones.push(bone(r / rows, c / columns));
    }
    const at = (r, c) => first + r * (columns + 1) + c;
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < columns; c++) this.triangles.push([at(r, c), at(r, c + 1), at(r + 1, c + 1)], [at(r, c), at(r + 1, c + 1), at(r + 1, c)]);
      this.seams.push([at(r, 0), at(r, columns)]);
    }
    this.seams.push([at(rows, 0), at(rows, columns)]);
    return first;
  }
  /** Turns triangles that face inwards round, using the direction away from `inside`. */
  faceOut(from, inside) {
    let volume = 0;
    for (const t of this.triangles.slice(from)) {
      const [a, b, c] = t.map((i) => this.positions[i].map((v, k) => v - inside[k]));
      volume += a.reduce((s, v, k) => s + v * cross(b, c)[k], 0);
    }
    if (volume < 0) for (const t of this.triangles.slice(from)) t.reverse();
  }
  normals(positions = this.positions) {
    const out = positions.map(() => [0, 0, 0]);
    for (const [a, b, c] of this.triangles) {
      const n = cross(positions[b].map((v, i) => v - positions[a][i]), positions[c].map((v, i) => v - positions[a][i]));
      for (const v of [a, b, c]) add(out[v], n, 1);
    }
    for (const [a, b] of this.seams) { const sum = out[a].map((v, i) => v + out[b][i]); out[a] = sum; out[b] = [...sum]; }
    return out.map((n) => (Math.hypot(...n) > 1e-14 ? unit(n) : [0, 1, 0]));
  }
}

const smooth = (t) => t * t * (3 - 2 * t);
function ringAt(rings, t) {
  const x = t * (rings.length - 1), i = Math.min(rings.length - 2, Math.floor(x)), f = x - i, [a, b] = [rings[i], rings[i + 1]];
  const names = new Set([...Object.keys(a[3]), ...Object.keys(b[3])]), s = smooth(f);
  return [mix(a[0], b[0], f), a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s,
    Object.fromEntries([...names].map((n) => [n, (a[3][n] ?? 0) * (1 - f) + (b[3][n] ?? 0) * f]))];
}

/** Detail: segments around, segments along each piece of a tube. */
function body([around, along]) {
  const mesh = new Builder();
  for (const { region, axis, rings } of TUBES) {
    const start = mesh.triangles.length, rows = (rings.length - 1) * along;
    mesh.grid(rows, around, (t, turn) => {
      const [center, w, d] = ringAt(rings, t), a = turn * 2 * Math.PI;
      const next = ringAt(rings, Math.min(1, t + 0.02))[0], before = ringAt(rings, Math.max(0, t - 0.02))[0];
      const forward = unit(next.map((v, i) => v - before[i]));
      const depth = unit(cross(forward, axis === 'y' ? [1, 0, 0] : cross([0, 0, 1], forward)));
      const width = unit(cross(depth, forward));
      return center.map((v, i) => v + width[i] * Math.cos(a) * w + depth[i] * Math.sin(a) * d);
    }, region, (t) => ringAt(rings, t)[3]);
    mesh.faceOut(start, ringAt(rings, 0.5)[0]);
  }
  return mesh;
}

function headPoint(t, turn) {
  const up = t * Math.PI, a = turn * 2 * Math.PI - Math.PI / 2, side = Math.sin(up);
  const jaw = 1 - 0.28 * smooth(Math.max(0, (t - 0.5) * 2)); // narrower towards the chin
  const p = [side * Math.cos(a) * 0.076 * jaw, 1.68 + Math.cos(up) * 0.115, side * -Math.sin(a) * 0.098 * (jaw * 0.35 + 0.65)];
  const q = [...p];
  SCULPT(p, q);
  return q;
}

function head([around, down]) {
  const mesh = new Builder();
  // Rows and columns are packed closer around the face.
  const row = (t) => t + 0.05 * Math.sin(2 * Math.PI * (t - 0.05)) * 0.6;
  const column = (c) => c + 0.09 * Math.sin(2 * Math.PI * (c - 0.5)) * -1;
  mesh.grid(down, around, (t, c) => headPoint(t === 0 || t === 1 ? t : row(t), column(c) + 0.5), 'skin', () => ({ head: 1 }));
  mesh.positions.forEach((p, i) => { mesh.bones[i] = blend('head', 'jaw', smooth(Math.min(1, Math.max(0, (1.625 - p[1]) / 0.03))) * Math.max(0, Math.min(1, p[2] / 0.05))); });
  mesh.faceOut(0, [0, 1.68, 0]);
  mesh.shapes = Object.values(FACE_SHAPES).map((shape) => mesh.positions.map((p) => { const d = [0, 0, 0]; shape(p, d); return d; }));
  return mesh;
}

function eyes([around, down]) {
  const mesh = new Builder();
  for (const [s, x] of SIDES) {
    const start = mesh.triangles.length, [cx, cy, cz] = [0.032 * x, 1.685, 0.0735];
    // The pole of the ball points forward, so the iris is a ring of rows.
    mesh.grid(down, around, (t, turn) => {
      const up = t * Math.PI, a = turn * 2 * Math.PI;
      return [cx + Math.sin(up) * Math.cos(a) * 0.0125, cy + Math.sin(up) * Math.sin(a) * 0.0125, cz + Math.cos(up) * 0.0125];
    }, 'skin', () => ({ [`eye_${s}`]: 1 }));
    mesh.faceOut(start, [cx, cy, cz]);
  }
  // They have a texture of their own.
  mesh.uvs = mesh.uvs.map(([u, v]) => [(u - 0.01) / 0.48, (v - 0.01) / 0.48]);
  return mesh;
}

/** Hair: cut-out cards in layers over the skull. Tests `alphaMode: MASK` and its mipmaps. */
function hair(cards) {
  const mesh = new Builder(), layers = 4;
  for (let layer = 0; layer < layers; layer++) for (let i = 0; i < cards; i++) {
    const middle = (i + (layer % 2) / 2) / cards, start = 0.03 + 0.09 * layer, width = 0.75 / cards;
    // Longer behind than over the forehead.
    const length = 0.2 + 0.13 * Math.abs(2 * middle - 1) ** 2, first = mesh.positions.length;
    for (let r = 0; r <= 4; r++) for (const side of [-1, 1]) {
      const t = start + (length * r) / 4, p = headPoint(t, (middle + (side * width) / 2 + 1.5) % 1);
      const lift = 1.045 + 0.02 * (layers - layer) * Math.min(1, t * 4) * 0.3 + 0.03 * Math.sin((Math.PI * r) / 4) - (r === 4 ? 0.03 : 0);
      mesh.positions.push([p[0] * lift, 1.68 + (p[1] - 1.68) * lift, p[2] * lift]);
      mesh.uvs.push([(i % 4) / 4 + (side + 1) / 8, r / 4]);
      mesh.bones.push({ head: 1 });
    }
    for (let r = 0; r < 4; r++) { const a = first + r * 2; mesh.triangles.push([a, a + 2, a + 1], [a + 1, a + 2, a + 3]); }
  }
  mesh.normals = () => mesh.positions.map((p) => unit([p[0], p[1] - 1.66, p[2]]));
  return mesh;
}

// ---- Textures.
/** Always the same "random" number for the same place. */
const noise = (x, y) => { const s = Math.imul(x * 374761393 + y * 668265263, 1274126177); return ((s ^ (s >>> 16)) >>> 0) / 2 ** 32; };
async function image(size, pixel) {
  const data = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) pixel((x + 0.5) / size, (y + 0.5) / size, x, y).forEach((v, i) => { data[(y * size + x) * 4 + i] = Math.max(0, Math.min(255, Math.round(v))); });
  return new Uint8Array(await sharp(data, { raw: { width: size, height: size, channels: 4 } }).png().toBuffer());
}
const region = (u, v) => (v < 0.5 ? (u < 0.5 ? 'skin' : 'shirt') : u < 0.5 ? 'trousers' : 'shoes');
const TEXTURES = {
  body_color: (size) => image(size, (u, v, x, y) => {
    const n = (noise(x, y) - 0.5) * 10, stripe = Math.floor((v * 2 % 1) * 14) % 2;
    const base = { skin: [205, 160, 132], shirt: stripe ? [222, 216, 200] : [58, 74, 112], trousers: [196, 186, 160], shoes: [46, 34, 28] }[region(u, v)];
    return [...base.map((c) => c + n), 255];
  }),
  body_normal: (size) => image(size, (u, v, x, y) => {
    const cloth = region(u, v) === 'shirt' || region(u, v) === 'trousers' ? 0.2 : 0.012;
    const n = unit([Math.sin((x * Math.PI) / 2) * cloth, Math.sin((y * Math.PI) / 2) * cloth, 1]);
    return [...n.map((c) => (c * 0.5 + 0.5) * 255), 255];
  }),
  body_roughness: (size) => image(size, (u, v, x, y) => [255, { skin: 125, shirt: 225, trousers: 215, shoes: 95 }[region(u, v)] + 16 * (noise(y, x) - 0.5), 0, 255]),
  eye_color: (size) => image(size, (u, v) => (v < 0.1 ? [8, 8, 10, 255] : v < 0.22 ? [70, 105, 125, 255] : v < 0.245 ? [30, 40, 50, 255] : [232, 226, 220, 255])),
  hair_color: (size) => image(size, (u, v, x) => {
    const strand = noise(x, Math.floor(u * 4)), ends = 0.72 + 0.28 * noise(x, 7);
    const edge = Math.min(1, Math.min(u * 4 % 1, 1 - (u * 4 % 1)) * 9);
    return [62 + strand * 34, 40 + strand * 24, 24 + strand * 14, v < ends && strand * edge > 0.17 ? 255 : 0];
  }),
};

// ---- Animations. Angles in radians about x, y or z at each key.
const turn = (axis, angle) => { const s = Math.sin(angle / 2); return [axis === 'x' ? s : 0, axis === 'y' ? s : 0, axis === 'z' ? s : 0, Math.cos(angle / 2)]; };
const wave = (amount, phase = 0, offset = 0) => (t) => offset + amount * Math.sin(2 * Math.PI * (t + phase));
const CLIPS = {
  walk: { length: 1.2, keys: 24, turns: {
    chest: ['y', wave(0.08)], hips: ['y', wave(-0.06)], head: ['x', wave(0.03)],
    ...Object.fromEntries(SIDES.flatMap(([s], i) => [
      [`thigh_${s}`, ['x', wave(0.45, i / 2)]], [`shin_${s}`, ['x', wave(0.4, i / 2 + 0.72, 0.42)]], [`foot_${s}`, ['x', wave(0.2, i / 2 + 0.45)]],
      [`upperarm_${s}`, ['x', wave(0.4, i / 2 + 0.5)]], [`forearm_${s}`, ['x', wave(0.15, i / 2 + 0.5, -0.3)]], [`fingers1_${s}`, ['z', () => (i ? 0.3 : -0.3)]],
    ])) }, move: (t) => [0, 0.96 + 0.02 * Math.cos(4 * Math.PI * t), 0], faces: () => ({ blink_l: 0, blink_r: 0 }) },
  wave: { length: 2, keys: 40, turns: {
    upperarm_l: ['z', (t) => 1.9 * smooth(Math.min(1, t * 5, (1 - t) * 5))], forearm_l: ['z', (t) => (0.45 + 0.35 * Math.sin(10 * Math.PI * t)) * smooth(Math.min(1, t * 5, (1 - t) * 5))],
    fingers1_l: ['x', wave(0.15)], thumb1_l: ['x', wave(0.2, 0.3)], head: ['y', wave(0.2, 0, 0.1)], jaw: ['x', wave(0.06, 0, 0.06)], eye_l: ['y', wave(0.2)], eye_r: ['y', wave(0.2)],
  }, move: () => [0, 0.96, 0], faces: (t) => ({ smile_l: smooth(Math.min(1, t * 4)), smile_r: smooth(Math.min(1, t * 4)), blink_l: Math.max(0, 1 - Math.abs(t - 0.5) * 20), blink_r: Math.max(0, 1 - Math.abs(t - 0.5) * 20), brow_up_l: 0.6 }) },
};

const LEVELS = [
  { body: [28, 5], head: [56, 42], eyes: [20, 18], hair: 26 },
  { body: [14, 2], head: [32, 24], eyes: [10, 9], hair: 18 },
  { body: [8, 1], head: [16, 12], eyes: [6, 6], hair: 10 },
];

/** Returns the character as made (plain floats) and as a game would ship it (meshopt, quantized). */
export async function makeCharacter() {
  const document = new Document().setLogger(new Logger(Logger.Verbosity.WARN)), buffer = document.createBuffer(), scene = document.createScene('test_character');
  const store = (name, type, array) => document.createAccessor(name).setType(type).setArray(array).setBuffer(buffer);
  const floats = (name, type, rows) => store(name, type, new Float32Array(rows.flat()));

  const nodes = JOINTS.map(([name, parent, at]) => {
    const origin = parent ? REST[parent] : [0, 0, 0];
    return document.createNode(name).setTranslation(at.map((v, i) => v - origin[i]));
  });
  JOINTS.forEach(([, parent], i) => (parent ? nodes[INDEX[parent]].addChild(nodes[i]) : scene.addChild(nodes[i])));
  const inverse = JOINTS.map(([, , [x, y, z]]) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1]);
  const skin = document.createSkin('sailor').setSkeleton(nodes[0]).setInverseBindMatrices(floats('inverse_bind', 'MAT4', inverse));
  nodes.forEach((n) => skin.addJoint(n));

  const texture = {};
  for (const [name, size] of [['body_color', 512], ['body_normal', 256], ['body_roughness', 256], ['eye_color', 64], ['hair_color', 256]]) {
    texture[name] = document.createTexture(name).setImage(await TEXTURES[name](size)).setMimeType('image/png');
  }
  const paint = document.createMaterial('body').setBaseColorTexture(texture.body_color).setNormalTexture(texture.body_normal)
    .setMetallicRoughnessTexture(texture.body_roughness).setMetallicFactor(1).setRoughnessFactor(1);
  const eye = document.createMaterial('eyes').setBaseColorTexture(texture.eye_color).setMetallicFactor(0).setRoughnessFactor(0.12);
  const strands = document.createMaterial('hair').setBaseColorTexture(texture.hair_color).setMetallicFactor(0).setRoughnessFactor(0.55)
    .setAlphaMode('MASK').setAlphaCutoff(0.5).setDoubleSided(true);

  const heads = [];
  LEVELS.forEach((level, i) => {
    const parts = [['body', body(level.body), paint], ['head', head(level.head), paint], ['eyes', eyes(level.eyes), eye], ['hair', hair(level.hair), strands]];
    for (const [part, built, material] of parts) {
      const name = `${part}_LOD${i}`, bones = built.bones.map((b) => Object.entries(b).filter(([, w]) => w > 1e-6).sort((x, y) => y[1] - x[1]).slice(0, 4));
      const four = (list) => [0, 1, 2, 3].map((k) => list[k] ?? 0);
      const normals = built.normals();
      const primitive = document.createPrimitive().setMaterial(material)
        .setIndices(store(`${name}_indices`, 'SCALAR', new Uint16Array(built.triangles.flat())))
        .setAttribute('POSITION', floats(`${name}_position`, 'VEC3', built.positions))
        .setAttribute('NORMAL', floats(`${name}_normal`, 'VEC3', normals))
        .setAttribute('TEXCOORD_0', floats(`${name}_uv`, 'VEC2', built.uvs))
        .setAttribute('JOINTS_0', store(`${name}_joints`, 'VEC4', new Uint8Array(bones.flatMap((b) => four(b.map(([n]) => INDEX[n]))))))
        .setAttribute('WEIGHTS_0', floats(`${name}_weights`, 'VEC4', bones.map((b) => { const sum = b.reduce((s, [, w]) => s + w, 0); return four(b.map(([, w]) => w / sum)); })));
      const mesh = document.createMesh(name).addPrimitive(primitive);
      if (built.shapes) {
        const names = Object.keys(FACE_SHAPES);
        built.shapes.forEach((moves, k) => {
          const moved = built.normals(built.positions.map((p, v) => p.map((c, j) => c + moves[v][j])));
          primitive.addTarget(document.createPrimitiveTarget(names[k])
            .setAttribute('POSITION', floats(`${name}_${names[k]}`, 'VEC3', moves))
            .setAttribute('NORMAL', floats(`${name}_${names[k]}_normal`, 'VEC3', moved.map((n, v) => n.map((c, j) => c - normals[v][j])))));
        });
        mesh.setExtras({ targetNames: names }).setWeights(names.map(() => 0));
      }
      const node = document.createNode(name).setMesh(mesh).setSkin(skin);
      scene.addChild(node);
      if (built.shapes) heads.push(node);
    }
  });

  for (const [name, { length, keys, turns, move, faces }] of Object.entries(CLIPS)) {
    const clip = document.createAnimation(name), at = Array.from({ length: keys + 1 }, (_, i) => i / keys);
    const times = floats(`${name}_times`, 'SCALAR', at.map((t) => t * length));
    const channel = (node, path, values) => {
      const sampler = document.createAnimationSampler().setInput(times).setOutput(values).setInterpolation('LINEAR');
      clip.addSampler(sampler).addChannel(document.createAnimationChannel().setTargetNode(node).setTargetPath(path).setSampler(sampler));
    };
    for (const [joint, [axis, angle]] of Object.entries(turns)) channel(nodes[INDEX[joint]], 'rotation', floats(`${name}_${joint}`, 'VEC4', at.map((t) => turn(axis, angle(t)))));
    channel(nodes[0], 'translation', floats(`${name}_hips_move`, 'VEC3', at.map(move)));
    const weights = floats(`${name}_face`, 'SCALAR', at.map((t) => Object.keys(FACE_SHAPES).map((shape) => faces(t)[shape] ?? 0)));
    heads.forEach((node) => channel(node, 'weights', weights));
  }

  const io = await newIO();
  await document.transform(reorder({ encoder: MeshoptEncoder }));
  const plain = await io.writeBinary(document);
  await document.transform(quantize({ quantizePosition: 14, quantizeNormal: 10, quantizeTexcoord: 12 }));
  document.createExtension(EXTMeshoptCompression).setRequired(true).setEncoderOptions({ method: EXTMeshoptCompression.EncoderMethod.QUANTIZE });
  return { plain, packed: await io.writeBinary(document) };
}

export const RECIPE = { source: 'test_character.glb', forward: '+Z', zstd: false };

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const out = process.argv[2] ?? 'out/character', { packed } = await makeCharacter();
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'test_character.glb'), packed);
  writeFileSync(join(out, 'test_character.cook.json'), `${JSON.stringify(RECIPE, null, 2)}\n`);
  console.log(`${join(out, 'test_character.glb')}: ${(packed.length / 1e6).toFixed(2)} MB`);
}
