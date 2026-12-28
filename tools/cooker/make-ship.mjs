#!/usr/bin/env node
// Generates the public test ship: an original 30 m brig with gun ports, two decks, a hatch and a ladder.
// Everything comes from the numbers below. Bow -Z, starboard +X, waterline at y = 0.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document } from '@gltf-transform/core';
import { newIO } from './src/read.mjs';

const LENGTH = 30, STATIONS = 60, ROWS = 24, WALL = 0.25;
const MAIN = 1.5, LOWER = -0.6, HATCH = { x: 0.7, z: [-3, 0] }, LADDER = { foot: -0.8, head: -3 };
const PORTS = [12, 18, 24, 32, 38, 44], PORT_ROWS = [20, 21]; // each two stations wide

const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const zAt = (i) => -LENGTH / 2 + (LENGTH * i) / STATIONS;
const keel = (t) => -3 + 2.4 * clamp((0.14 - t) / 0.14) ** 2 + 2.7 * clamp((t - 0.72) / 0.28) ** 2;
const rail = (t) => 2.55 + 1.2 * (t - 0.45) ** 2;
/** Half breadth at `t` (0 at the bow, 1 at the stern) and height y. */
function breadth(t, y) {
  const plan = Math.sin((Math.PI / 2) * clamp(t / 0.34 + 0.02)) ** 0.75 * (1 - 0.32 * clamp((t - 0.6) / 0.4) ** 2);
  const up = clamp((y - keel(t)) / (0.6 - keel(t))), belly = up ** (0.42 + 0.5 * clamp((t - 0.6) / 0.4) + 0.4 * clamp((0.3 - t) / 0.3));
  return 0.05 + 3.95 * plan * belly * (1 - 0.035 * clamp(y - 0.6, 0, 3));
}

class Part {
  points = []; triangles = [];
  quad(a, b, c, d) { const n = this.points.length; this.points.push(a, b, c, d); this.triangles.push([n, n + 1, n + 2], [n, n + 2, n + 3]); }
  /** Same four corners on both sides of the ship, facing the same way relative to her. */
  pair(a, b, c, d) { this.quad(a, b, c, d); const m = ([x, y, z]) => [-x, y, z]; this.quad(m(d), m(c), m(b), m(a)); }
  box([x0, y0, z0], [x1, y1, z1]) {
    const p = (i, j, k) => [i ? x1 : x0, j ? y1 : y0, k ? z1 : z0];
    this.quad(p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)); this.quad(p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1));
    this.quad(p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)); this.quad(p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0));
    this.quad(p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)); this.quad(p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0));
  }
  mast(z, foot, head, radius) {
    const at = (k, y, r) => [Math.cos((k * Math.PI) / 6) * r, y, z + Math.sin((k * Math.PI) / 6) * r];
    for (let k = 0; k < 12; k++) this.quad(at(k, foot, radius), at(k, head, radius * 0.6), at(k + 1, head, radius * 0.6), at(k + 1, foot, radius));
  }
}

/** A point of the outside: station `i` from the bow and row `j` from the keel, both may lie between two of them. */
const at = (i, j, inwards = 0) => {
  const t = i / STATIONS, y = keel(t) + ((rail(t) - keel(t)) * j) / ROWS;
  return [Math.max(0.02, breadth(t, y) - inwards), y, zAt(i)];
};
const paintOf = (y, j) => (y < 0.05 ? 'copper' : j >= 19 && j <= 22 ? 'ochre' : 'black');
const deckHeight = (height, i, x) => height + 0.5 * (i / STATIONS - 0.45) ** 2 + 0.07 * (1 - (x / 4) ** 2);
const deckEdge = (height, i) => breadth(i / STATIONS, height) - WALL * 0.8;
/** Her lines, for make-detailed-ship.mjs. */
export const lines = { STATIONS, ROWS, WALL, MAIN, LOWER, HATCH, LADDER, PORTS, PORT_ROWS, at, zAt, paintOf, deckHeight, deckEdge };

export async function makeShip() {
  const parts = Object.fromEntries(['hull:copper', 'hull:black', 'hull:ochre', 'hull_inner:lining', 'deck_main:planks', 'deck_lower:planks', 'fittings:oak', 'masts:pine'].map((k) => [k, new Part()]));
  const open = (i, j) => PORT_ROWS.includes(j) && PORTS.some((p) => i === p || i === p + 1);
  for (let i = 0; i < STATIONS; i++) {
    for (let j = 0; j < ROWS; j++) {
      const [a, b, c, d] = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
      if (open(i, j)) continue;
      const y = (a[1] + c[1]) / 2, paint = paintOf(y, j);
      parts[`hull:${paint}`].pair(a, b, c, d);
      parts['hull_inner:lining'].pair(at(i, j, WALL), at(i + 1, j, WALL), at(i + 1, j + 1, WALL), at(i, j + 1, WALL));
    }
    parts['fittings:oak'].pair(at(i, ROWS), at(i, ROWS, WALL), at(i + 1, ROWS, WALL), at(i + 1, ROWS));
    parts['hull:copper'].quad(at(i, 0), at(i + 1, 0), at(i + 1, 0).map((v, k) => (k ? v : -v)), at(i, 0).map((v, k) => (k ? v : -v)));
  }
  // The frames of the ports, then the flat stern.
  for (const i of PORTS) {
    const [j0, j1] = [PORT_ROWS[0], PORT_ROWS[1] + 1], ring = [[i, j0], [i + 2, j0], [i + 2, j1], [i, j1]];
    ring.forEach(([a, b], k) => { const [c, d] = ring[(k + 1) % 4]; parts['fittings:oak'].pair(at(a, b), at(c, d), at(c, d, WALL), at(a, b, WALL)); });
  }
  const flip = ([x, y, z]) => [-x, y, z], back = ([x, y, z], by) => [x, y, z - by];
  for (let j = 0; j < ROWS; j++) {
    const [a, b] = [at(STATIONS, j), at(STATIONS, j + 1)], y = a[1];
    parts[`hull:${paintOf(y, j)}`].quad(a, b, flip(b), flip(a));
    parts['hull_inner:lining'].quad(back(flip(a), WALL), back(flip(b), WALL), back(b, WALL), back(a, WALL));
  }

  // The stem: a narrow flat front.
  for (let j = 0; j < ROWS; j++) {
    const [a, b] = [at(0, j), at(0, j + 1)];
    parts[`hull:${paintOf(a[1], j)}`].quad(flip(a), flip(b), b, a);
  }

  const deck = (part, height, [from, to], hatch) => {
    const y = (i, x) => deckHeight(height, i, x);
    for (let i = from; i < to; i++) {
      const edge = (k) => deckEdge(height, k);
      const xs = (k) => [0, HATCH.x, ...[0.25, 0.5, 0.75, 1].map((f) => HATCH.x + Math.max(0, edge(k) - HATCH.x) * f)].map((x) => Math.min(x, edge(k)));
      const [a, b] = [xs(i), xs(i + 1)];
      for (let k = 0; k + 1 < a.length; k++) {
        if (hatch && k === 0 && zAt(i) >= HATCH.z[0] - 1e-6 && zAt(i + 1) <= HATCH.z[1] + 1e-6) continue;
        for (const [side, down] of [[1, 0], [1, 0.06], [-1, 0], [-1, 0.06]]) {
          const corner = (x, n) => [x * side, y(n, x) - down, zAt(n)];
          const four = [corner(a[k], i), corner(b[k], i + 1), corner(b[k + 1], i + 1), corner(a[k + 1], i)];
          part.quad(...((side > 0) === (down === 0) ? four : four.reverse()));
        }
      }
    }
    return y;
  };
  const mainAt = deck(parts['deck_main:planks'], MAIN, [2, STATIONS - 1], true), lowerAt = deck(parts['deck_lower:planks'], LOWER, [8, 50], false);
  const station = (z) => ((z + LENGTH / 2) / LENGTH) * STATIONS;

  const ladder = { foot: [0, lowerAt(station(LADDER.foot), 0), LADDER.foot], head: [0, mainAt(station(LADDER.head), 0), LADDER.head], width: 0.9 }, steps = 11;
  for (let k = 0; k < steps; k++) {
    const t = (k + 0.5) / steps, z = ladder.foot[2] + (ladder.head[2] - ladder.foot[2]) * t, y = ladder.foot[1] + ((ladder.head[1] - ladder.foot[1]) * (k + 1)) / steps;
    parts['fittings:oak'].box([-0.45, y - 0.05, z - 0.12], [0.45, y, z + 0.12]);
  }
  const house = { center: [0, mainAt(station(9), 0) + 0.45, 9], half: [0.8, 0.5, 1.1] };
  parts['fittings:oak'].box(house.center.map((v, i) => v - house.half[i]), house.center.map((v, i) => v + house.half[i]));
  const masts = [[-7, 17, 0.2], [3.5, 19, 0.22]].map(([z, head, radius]) => {
    parts['masts:pine'].mast(z, -2.2, head, radius);
    return { foot: [0, -2.2, z], head: [0, head, z], radius };
  });

  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene('test_ship');
  const colors = { copper: [0.33, 0.15, 0.08], black: [0.018, 0.017, 0.016], ochre: [0.55, 0.32, 0.08], lining: [0.5, 0.43, 0.31], planks: [0.46, 0.33, 0.2], oak: [0.24, 0.13, 0.06], pine: [0.5, 0.31, 0.13] };
  const nodes = new Map();
  for (const [key, { points, triangles }] of Object.entries(parts)) {
    const [name, paint] = key.split(':');
    const normals = new Float32Array(points.length * 3);
    for (const [a, b, c] of triangles) {
      const [u, v] = [b, c].map((k) => points[k].map((w, i) => w - points[a][i]));
      const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
      for (const k of [a, b, c]) n.forEach((w, i) => { normals[k * 3 + i] += w; });
    }
    for (let k = 0; k < normals.length; k += 3) {
      const l = Math.hypot(normals[k], normals[k + 1], normals[k + 2]);
      if (l > 0) for (let i = 0; i < 3; i++) normals[k + i] /= l; else normals[k + 1] = 1;
    }
    const store = (type, array) => document.createAccessor().setType(type).setArray(array).setBuffer(buffer);
    const material = document.getRoot().listMaterials().find((m) => m.getName() === paint)
      ?? document.createMaterial(paint).setBaseColorFactor([...colors[paint], 1]).setMetallicFactor(0).setRoughnessFactor(paint === 'copper' ? 0.5 : 0.85);
    if (!nodes.has(name)) {
      nodes.set(name, document.createMesh(name));
      scene.addChild(document.createNode(name).setMesh(nodes.get(name)));
    }
    nodes.get(name).addPrimitive(document.createPrimitive().setMaterial(material).setIndices(store('SCALAR', new Uint16Array(triangles.flat())))
      .setAttribute('POSITION', store('VEC3', new Float32Array(points.flat()))).setAttribute('NORMAL', store('VEC3', normals)));
  }

  const guns = PORTS.flatMap((i, n) => [['starboard', 1], ['port', -1]].map(([side, x]) => {
    const [w, y, z] = at(i + 1, PORT_ROWS[1]);
    return { name: `cannon_${side}_${String(n + 1).padStart(2, '0')}`, at: [x * (w + 0.4), y, z], facing: [x, 0, 0] };
  }));
  const recipe = {
    source: 'test_ship.glb',
    ship: {
      hull: ['hull'], decks: ['deck_*'], floatTop: MAIN, metacentricHeight: 0.9,
      // The scenes and limits made with her are for a ship that one drag holds back.
      slices: false, dragVertical: 0.8, dragHorizontal: 0.15,
      hatches: [], ladders: [ladder], posts: masts, blocks: [house],
      sockets: [...guns, { name: 'helm', at: [0, mainAt(station(11.5), 0), 11.5], facing: [0, 0, -1] }],
    },
  };
  // Rounded, so the recipe reads well and never changes in the last digit.
  const round = (_, v) => (typeof v === 'number' ? Math.round(v * 1e4) / 1e4 : v);
  return { bytes: await (await newIO()).writeBinary(document), recipe: JSON.parse(JSON.stringify(recipe, round)) };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const out = process.argv[2] ?? 'out/ship', { bytes, recipe } = await makeShip();
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'test_ship.glb'), bytes);
  writeFileSync(join(out, 'test_ship.cook.json'), `${JSON.stringify(recipe, null, 2)}\n`);
  console.log(`${join(out, 'test_ship.glb')}: ${(bytes.length / 1e6).toFixed(2)} MB`);
}
