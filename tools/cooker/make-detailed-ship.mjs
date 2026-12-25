#!/usr/bin/env node
// Dresses the test ship: the same lines, collisions and floating, but built from planks, copper plates, guns and ropes.
// Three detail levels. One gun and the deck around it are finished for a close look. Bow -Z, starboard +X.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document } from '@gltf-transform/core';
import sharp from 'sharp';
import { lines, makeShip } from './make-ship.mjs';
import { Parts, X, Y, Z, add, addParts, between, buildFittings, buildGun, buildLid, cross, random, restart, unit } from './src/detail.mjs';
import { newIO } from './src/read.mjs';
import { readSurface } from './src/surfaces.mjs';

const { STATIONS, ROWS, WALL, MAIN, HATCH, PORTS, PORT_ROWS, at, zAt, paintOf, deckHeight, deckEdge } = lines;
const MATERIAL = { copper: 'surface:copper', black: 'surface:tarred', ochre: 'surface:painted/ochre' };
const PLANK = 0.035, STEP = [1, 1.5, 2], BUTT = 7.2;
/** The openings are narrower than the holes in the plain hull, to suit the guns. Stations from the port's first. */
const OPENING = [0.35, 1.65];
/** The port that gets every bolt and rope. */
const FINE = { port: 32, side: 1 }, FINE_Z = zAt(FINE.port + 1);
const GUN_SCALE = 0.46;

const mirror = (v, side) => [v[0] * side, v[1], v[2]];
const minus = (a, b) => add(a, b, -1), size = (v) => Math.hypot(...v), middle = (a, b) => add(a, minus(b, a), 0.5);

/** Where a strake is at station `u`: its middle on the surface, its width, up along it and out of it. */
function strake(u, j, side, inwards = 0) {
  const low = at(u, j, inwards), high = at(u, j + 1, inwards), up = unit(minus(high, low)), v = Math.min(STATIONS - 0.05, Math.max(0.05, u));
  const along = minus(at(v + 0.05, j + 0.5, inwards), at(v - 0.05, j + 0.5, inwards)), out = unit(cross(along, up));
  const outward = out[0] < 0 ? out.map((c) => -c) : out;
  return { p: mirror(middle(low, high), side), up: mirror(up, side), out: mirror(outward, side), width: size(minus(high, low)) };
}

/** Stretches of a row between ports and changes of paint, as [from, to, paint, starts at a port, ends at one]. */
function stretches(j) {
  const found = [], isOpen = (i) => PORT_ROWS.includes(j) && PORTS.some((p) => i === p || i === p + 1);
  for (let i = 0; i < STATIONS; i++) {
    if (isOpen(i)) continue;
    const paint = paintOf((at(i, j)[1] + at(i + 1, j + 1)[1]) / 2, j), last = found.at(-1);
    if (last && last[1] === i && last[2] === paint) last[1] = i + 1; else found.push([i, i + 1, paint]);
  }
  return found.map(([a, b, paint]) => [isOpen(a - 1) ? a - 2 + OPENING[1] : a, isOpen(b) ? b + OPENING[0] : b, paint]);
}

/** Cuts a stretch where one plank ends and the next begins, somewhere else in every row. */
function cuts(from, to, length, row) {
  const list = [from];
  for (let u = -length + ((row * 0.37) % 1) * length; u < to - 0.6; u += length) if (u > from + 0.6) list.push(u);
  return [...list, to];
}

const between2 = (a, b, step) => { const n = Math.max(1, Math.ceil((b - a) / step)); return Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n); };
const near = (z, reach) => Math.abs(z - FINE_Z) < reach;

function planking(m, side) {
  const { level } = m;
  for (let j = 0; j < ROWS; j++) for (const [from, to, paint] of stretches(j)) {
    const copper = paint === 'copper', wale = j === 18 && !copper ? 0.03 : 0, list = level === 2 ? [from, to] : cuts(from, to, copper ? 2.4 : BUTT, copper ? j * 1.35 : j);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`side ${side} ${j} ${list[k].toFixed(2)}`);
      const gap = level === 2 ? 0 : copper ? -0.012 : 0.004, shift = between(-0.0012, 0.0012), end = copper || level === 2 ? 0 : 0.003;
      const place = (u) => {
        const { p, up, out, width } = strake(u, j, side);
        // Each copper plate lies over the one below it, so its lower edge stands out.
        const tilted = copper && level < 2 ? unit(add(out, up, -0.018)) : out;
        return { p: add(p, out, copper ? 0.003 + (k % 2) * 0.0015 : wale + shift - PLANK / 2), side: unit(cross(tilted, cross(up, tilted))), up: tilted, width: width - gap };
      };
      const frames = between2(list[k] + end, list[k + 1] - end + (copper ? 0.03 : 0), copper && level < 2 ? 1.2 : STEP[level]).map((u) => place(Math.min(STATIONS, u)));
      m.sweep(MATERIAL[paint], frames, copper ? 0.003 : PLANK, copper ? { sheet: true, wear: 0.6 } : { round: 0.005, wear: wale ? 0.9 : 0.7 });
      if (level) continue;
      if (copper && side === FINE.side && near(zAt(list[k]), 7) && at(list[k], j)[1] > -0.6) {
        for (let u = list[k] + 0.1; u < list[k + 1]; u += 0.2) { const f = place(u); m.lathe('surface:copper', add(add(f.p, f.side, (f.width / 2 - 0.018) * Math.sign(f.side[1])), f.up, 0.0015), f.up, [[0, 0.0055], [0.002, 0.0001]], { sides: 5, look: 0.85 }); }
        for (const q of [-0.3, 0, 0.3]) { const f = place(list[k] + 0.04); m.lathe('surface:copper', add(add(f.p, f.side, f.width * q), f.up, 0.0015), f.up, [[0, 0.0055], [0.002, 0.0001]], { sides: 5, look: 0.85 }); }
      } else if (!copper && near(zAt(list[k]), 9)) {
        for (let u = Math.ceil(list[k] + 0.3); u < list[k + 1] - 0.2; u++) for (const q of [-0.27, 0.27]) { const f = place(u + q * 0.3); if (near(f.p[2], 5)) m.bolt(add(add(f.p, f.side, f.width * q), f.up, PLANK / 2), f.up, 0.009, MATERIAL[paint]); }
      }
    }
  }
  // The inside above the deck.
  for (let j = 19; j < ROWS; j++) for (const [from, to] of stretches(j)) {
    const list = level === 2 ? [from, to] : cuts(Math.max(from, 2), Math.min(to, STATIONS - 0.6), BUTT, j + 2);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`inside ${side} ${j} ${list[k].toFixed(2)}`);
      const frames = between2(list[k] + 0.003, list[k + 1] - 0.003, STEP[level]).map((u) => { const { p, up, out, width } = strake(u, j, side, WALL); return { p: add(p, out, -PLANK / 2), side: up, up: out.map((c) => -c), width: width - 0.004 }; });
      m.sweep('surface:painted/red', frames, PLANK, { round: 0.005, wear: 0.8 });
    }
  }
  // The rail, smooth from hands and ropes, and the waterway at the deck's edge.
  const flat = (u) => { const [a, b] = [at(Math.max(0, u - 0.05), ROWS), at(Math.min(STATIONS, u + 0.05), ROWS)]; return mirror(unit([b[2] - a[2], 0, a[0] - b[0]]), side); };
  for (const [name, material, width, thick, place, options] of [
    ['rail', 'surface:spar', 0.36, 0.06, (u) => add(add(mirror(at(u, ROWS), side), flat(u), -WALL / 2), Y, 0.03), { round: 0.02, wear: 0.9, handled: 0.35 }],
    ['waterway', 'surface:painted/ochre', 0.13, 0.09, (u) => { const x = deckEdge(MAIN, u) - 0.09; return [side * x, deckHeight(MAIN, u, x) + 0.03, zAt(u)]; }, { round: 0.02, wear: 0.9 }],
  ]) {
    const list = level === 2 ? [0.5, STATIONS] : cuts(name === 'rail' ? 0.3 : 2, STATIONS - (name === 'rail' ? 0 : 0.6), 11, 1);
    for (let k = 0; k + 1 < list.length; k++) {
      restart(`${name} ${side} ${k}`);
      m.sweep(material, between2(list[k] + 0.003, list[k + 1] - 0.003, STEP[level]).map((u) => ({ p: place(u), side: flat(u), up: Y, width })), thick, options);
    }
  }
}

function ends(m) {
  for (let j = 0; j < ROWS; j++) {
    const [a, b] = [at(STATIONS, j), at(STATIONS, j + 1)], y = (a[1] + b[1]) / 2, w = (a[0] + b[0]) / 2;
    restart(`stern ${j}`);
    if (w > 0.1) m.board(MATERIAL[paintOf(a[1], j)], [-w, y, a[2] - 0.002], [w, y, a[2] - 0.002], Y, Z, b[1] - a[1] - 0.004, 0.03, { round: 0.004 });
  }
  restart('stem');
  m.sweep('surface:tarred', between2(0, ROWS + 0.6, 2).map((j) => ({ p: [0, at(0, j)[1], zAt(0) - 0.05], side: X, up: [0, 0, -1], width: 0.16 })), 0.14, { round: 0.02, wear: 0.8 });
}

function deck(m) {
  const { level } = m, WIDE = HATCH.x / 4;
  for (const side of [-1, 1]) for (let row = 0; row < 24; row++) {
    const x = (row + 0.5) * WIDE, fits = (u) => deckEdge(MAIN, u) > x - WIDE * 0.4;
    let [from, to] = [2, STATIONS - 1];
    while (from < to && !fits(from)) from += 0.5;
    while (to > from && !fits(to)) to -= 0.5;
    if (to - from < 1) continue;
    const hatch = HATCH.z.map((z) => ((z - zAt(0)) / (zAt(STATIONS) - zAt(0))) * STATIONS);
    for (const [a, b] of x < HATCH.x ? [[from, hatch[0]], [hatch[1], to]] : [[from, to]]) {
      const list = level === 2 ? [a, b] : cuts(a, b, BUTT, row * 1.7 + (side > 0 ? 1 : 0));
      for (let k = 0; k + 1 < list.length; k++) {
        restart(`deck ${side} ${row} ${k} ${a.toFixed(1)}`);
        const shift = between(-0.001, 0.0005), tilt = unit([side, -0.0088 * x, 0]), up = unit([0.0088 * x * side, 1, 0]);
        const place = (u) => ({ p: [side * x, deckHeight(MAIN, u, x) + shift - 0.02, zAt(u)], side: tilt, up, width: WIDE - 0.007 });
        m.sweep('surface:deck', between2(list[k] + 0.007, list[k + 1] - 0.007, [3, 6, 12][level]).map(place), 0.04, { round: 0.004, wear: 0.35 });
        if (level === 0 && side > 0) for (let u = Math.ceil(list[k] + 0.3); u < list[k + 1] - 0.2; u += 1.4) if (near(zAt(u), 3.5)) for (const q of [-0.28, 0.28]) {
          const f = place(u);
          m.lathe('surface:deck', add([f.p[0] + q * WIDE, f.p[1] + 0.0165, f.p[2]], Z, between(-0.02, 0.02)), up, [[0, 0.011], [0.0045, 0.0108], [0.005, 0.0001]], { sides: 8, look: 0.3 + 0.2 * random() });
        }
      }
    }
  }
}

function ports(m) {
  // Away from the finished one, guns never need more than the second level.
  const simple = Object.assign(new Parts(m.library, Math.max(1, m.level)), { parts: m.parts });
  for (const i of PORTS) for (const side of [-1, 1]) {
    const fine = i === FINE.port && side === FINE.side, own = fine ? m : simple, u = i + 1;
    const corner = (v, j) => mirror(at(v, j), side), [a, b] = OPENING.map((v) => i + v), [low, high] = [PORT_ROWS[0], PORT_ROWS[1] + 1];
    const face = strake(u, low + 0.5, side), out = unit([face.out[0], 0, face.out[2]]), inside = (p) => add(p, out, -WALL / 2);
    restart(`port ${i} ${side}`);
    for (const j of [low, high]) own.board('surface:painted/red', inside(corner(a, j)), inside(corner(b, j)), out, Y, WALL + 0.05, 0.045, { round: 0.008, wear: 1, handled: j === low ? 0.5 : 0 });
    for (const v of [a, b]) own.board('surface:painted/red', inside(corner(v, low)), inside(corner(v, high)), out, unit(minus(corner(b, low), corner(a, low))), WALL + 0.05, 0.045, { round: 0.008, wear: 1 });
    const [foot, head] = [corner(u, low), corner(u, high)], wide = size(minus(corner(b, low), corner(a, low)));
    own.at(add(add(head, out, 0.02), Y, 0.03), out, 1, () => buildLid(own, wide, head[1] - foot[1]));

    const inner = mirror(at(u, low + 1, WALL), side), x = Math.abs(inner[0]) - 0.5, origin = add([inner[0], deckHeight(MAIN, u, x), inner[2]], out, -PLANK + 0.11 * GUN_SCALE);
    restart(`gun ${i} ${side}`);
    own.at(origin, out, GUN_SCALE, () => {
      buildGun(own, { out: 0.4, fine: fine && m.level === 0 });
      if (!fine) return;
      const ahead = cross(out, Y), to = minus([0, 13, 3.5], origin), dot = (p, q) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
      buildFittings(own, [dot(to, out), dot(to, Y), dot(to, ahead)].map((c) => c / GUN_SCALE));
    });
  }
}

/** The plain ship's own surfaces, for what the planks don't cover. Hull and deck go below the planks, dark as the pitch in the seams. */
function plainParts(m, plain) {
  const under = { 'hull': ['surface:tarred', 0.06], 'hull_inner': ['surface:painted/lime', 0], 'deck_main': ['surface:tarred', PLANK], 'deck_lower': ['surface:deck', 0], 'fittings': ['surface:spar', 0], 'masts': ['surface:spar', 0] };
  for (const node of plain.getRoot().listNodes()) for (const primitive of node.getMesh().listPrimitives()) {
    const [material, sink] = under[node.getName()], index = primitive.getIndices().getArray(), [P, N] = ['POSITION', 'NORMAL'].map((k) => primitive.getAttribute(k));
    for (let i = 0; i < index.length; i += 3) {
      const three = [0, 1, 2].map((k) => index[i + k]), n = three.map((k) => N.getElement(k, [])), below = node.getName() === 'deck_main' && n[0][1] < 0;
      const use = below ? 'surface:spar' : material, part = m.part(use), s = m.surface(use), main = [0, 1, 2].sort((a, b) => Math.abs(n[0][b]) - Math.abs(n[0][a]))[0];
      // Pictures are laid on from the side a face looks to most, boards along the ship or up a mast.
      const uv = ([x, y, z]) => { const [across, along] = node.getName() === 'masts' ? [main === 0 ? z : x, y] : main === 1 ? [x, z] : main === 0 ? [y, z] : [y, x]; return s.grain === 'u' ? [along / s.size, across / s.size] : [across / s.size, along / s.size]; };
      part.index.push(...three.map((k, q) => { const p = add(P.getElement(k, []), n[q], below ? 0 : -sink); return m.vertex(part, p, n[q], uv(p), [0.5, 0.5]); }));
    }
  }
}

export async function makeDetailedShip(library, plainBytes) {
  const document = new Document(), plain = new Parts(library);
  plainParts(plain, await (await newIO()).readBinary(plainBytes));
  addParts(document, plain, '_plain');
  const triangles = [];
  for (const level of [0, 1, 2]) {
    const m = new Parts(library, level);
    planking(m, 1); planking(m, -1); ends(m); deck(m); ports(m);
    addParts(document, m, `_LOD${level}`);
    triangles.push([...m.parts.values()].reduce((sum, p) => sum + p.index.length / 3, 0) + [...plain.parts.values()].reduce((sum, p) => sum + p.index.length / 3, 0));
  }
  return { bytes: await (await newIO()).writeBinary(document), triangles };
}

/** One plank with tiny pictures of its own: enough to run the surface shader in checks without the library. */
export async function makePlank(library) {
  restart('plank');
  const m = new Parts(library), side = 32;
  m.board('surface:deck', [0, 0, -0.6], [0, 0, 0.6], X, Y, 0.3, 0.06);
  const document = addParts(new Document(), m), [material] = document.getRoot().listMaterials();
  const picture = async (name, pixel) => document.createTexture(name).setMimeType('image/png').setImage(await sharp(Buffer.from(Array.from({ length: side * side }, (_, i) => pixel(i % side, random())).flat()), { raw: { width: side, height: side, channels: 3 } }).png().toBuffer());
  const shades = await picture('orm', (_, r) => [255, 170 + 60 * r, 0].map(Math.round));
  material.setName('plank').setExtras({ surface: readSurface(library, 'deck').look })
    .setBaseColorTexture(await picture('color', (x, r) => [0.62, 0.55, 0.45].map((c) => Math.round(c * (180 + 40 * Math.sin(x) + 30 * r)))))
    .setNormalTexture(await picture('normal', (x) => [Math.round(128 + 20 * Math.cos(x)), 128, 254]))
    .setMetallicRoughnessTexture(shades).setOcclusionTexture(shades);
  return (await newIO()).writeBinary(document);
}

export const detailedRecipe = (recipe) => ({ ...recipe, source: 'detailed_ship.glb', shapesFrom: 'test_ship.glb', lodScreenHeights: [0.9, 0.5, 0] });

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const here = fileURLToPath(new URL('../../', import.meta.url)), out = process.argv[2] ?? join(here, 'out/made'), library = join(here, 'assets/surfaces');
  const plain = await makeShip(), { bytes, triangles } = await makeDetailedShip(library, plain.bytes);
  mkdirSync(out, { recursive: true });
  const write = (name, data) => writeFileSync(join(out, name), typeof data === 'object' && !(data instanceof Uint8Array) ? `${JSON.stringify(data, null, 2)}\n` : data);
  write('test_ship.glb', plain.bytes);
  write('detailed_ship.glb', bytes);
  write('detailed_ship.cook.json', { ...detailedRecipe(plain.recipe), surfaces: { from: '../../assets/surfaces', link: '../surfaces' } });
  write('plank.glb', await makePlank(library));
  write('plank.cook.json', { source: 'plank.glb' });
  console.log(`detailed_ship.glb: ${(bytes.length / 1e6).toFixed(1)} MB, triangles at each level: ${triangles.join(', ')}`);
}
