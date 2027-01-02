// A skin read from a finished model. Written before the code: the answers come from the README, "Read from a finished
// model", worked out by hand, or from our own boat, whose planks we know.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { Document, NodeIO } from '@gltf-transform/core';
import { cookPieces } from '../src/cook.mjs';
import { build, lay } from '../src/pieces.mjs';
import { CookError } from '../src/read.mjs';
import { dot, folder, refused, sub } from './helpers.mjs';

const THICK = 0.018, LONG = 2.1, EVERY = 0.3, BESIDE = 0.03, MODEL = 'old.glb', rad = (degrees) => (degrees * Math.PI) / 180;
const evenly = (from, to, count) => Array.from({ length: count + 1 }, (_, i) => from + ((to - from) * i) / count);
const mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t), far = (a, b) => Math.hypot(...a.map((v, k) => v - b[k]));
const close = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room, `${what}: ${found}, not ${want}`);

/** The same numbers between 0 and 1 in every run. */
function dice(seed) {
  return () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
}
/** A loose heap: any order, any corner first, a third of the faces turned the other way. */
function heap(list, seed = 1) {
  const roll = dice(seed), all = list.map((t) => { const k = Math.floor(roll() * 3), [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]; return roll() < 1 / 3 ? [a, c, b] : [a, b, c]; });
  for (let i = all.length - 1; i > 0; i--) { const k = Math.floor(roll() * (i + 1)); [all[i], all[k]] = [all[k], all[i]]; }
  return all;
}

// Shapes that run straight along Z. Each is the line of its inner side, [x, y] from the middle below up to the rail.
const PIPE = evenly(0, 90, 24).map((a) => [0.5 * Math.sin(rad(a)), -0.5 * Math.cos(rad(a))]);
const VEE = [[0, -0.4], [0.5, 0.1]];
/** A flat bottom, a slope of 45 degrees and an upright side. From 3 cm beside the middle on each is 0.3 m long, so edges of 12 strips lie in its corners. */
const SLOPE = 0.3 * Math.SQRT1_2, BOX = [[0, -0.4], [0.33, -0.4], [0.33 + SLOPE, -0.4 + SLOPE], [0.33 + SLOPE, -0.1 + SLOPE]];

/** The line `thick` further out, which is to the right of its way, with sharp corners. */
function outside(line, thick = THICK) {
  const out = line.slice(1).map((b, i) => { const a = line[i], d = far(a, b); return [(b[1] - a[1]) / d, (a[0] - b[0]) / d]; });
  return line.map(([x, y], i) => { const m = out[Math.max(i - 1, 0)], n = out[Math.min(i, out.length - 1)], k = thick / (1 + m[0] * n[0] + m[1] * n[1]); return [x + (m[0] + n[0]) * k, y + (m[1] + n[1]) * k]; });
}
/** Both sides of a model whose outer line at each of the places `zs` is `lineAt(z)`, as triangles. `keep(x, y, z)` leaves holes. */
function loft(lineAt, zs, keep = () => true) {
  const rows = zs.map((z) => lineAt(z).map(([x, y]) => [x, y, z])), all = [];
  for (let i = 1; i < rows.length; i++) for (let j = 1; j < rows[0].length; j++) {
    const [a, b, c, d] = [rows[i - 1][j - 1], rows[i - 1][j], rows[i][j], rows[i][j - 1]], own = [[a, b, c], [a, c, d]];
    if (keep(...mix(a, c, 0.5))) all.push(...own);
    all.push(...own.map((t) => t.map(([x, y, z]) => [-x, y, z])));
  }
  return all;
}
/** Rows that don't lie where the cuts do. */
const ROWS = evenly(0, LONG, 47);
const modelOf = (inner, keep) => loft(() => outside(inner), ROWS, keep);

/** Two lines up that say where the skin begins and ends, from below the shape to above it. */
const upright = (z, low, high) => [[BESIDE, low, z], [BESIDE, high, z]];
const reading = (more = {}) => ({ model: MODEL, first: upright(0, -0.5, 0.3), last: upright(LONG, -0.5, 0.3), every: EVERY, ...more });
/** 12 strips on ribs, which hold them together. */
const text = (sections) => JSON.stringify({ name: 'try', stands: 'loose', pieces: {
  plank: { skin: { sections, strips: 12, long: 5 }, thick: THICK, of: 'pine', look: 'spar' },
  rib: { ribs: { under: 'plank', every: 0.4 }, wide: 0.035, thick: 0.03, of: 'oak', look: 'spar' },
} });
const planksOf = (made) => made.pieces.filter((p) => p.entry === 'plank'), ribsOf = (made) => made.pieces.filter((p) => p.entry === 'rib');
const read = (model, more) => build(text(reading(more)), undefined, { [MODEL]: model });

/** How far a point is from a line of points. */
const offLine = (p, line) => Math.min(...line.slice(1).map((b, i) => { const a = line[i], way = b.map((v, k) => v - a[k]), t = way.reduce((s, v, k) => s + v * (p[k] - a[k]), 0) / way.reduce((s, v) => s + v * v, 0); return far(p, mix(a, b, Math.min(1, Math.max(0, t)))); }));
/** A line from where it is 3 cm beside the middle. */
function begun(line) {
  const k = line.findIndex(([x]) => x > BESIDE), [a, b] = [line[k - 1], line[k]];
  return [mix(a, b, (BESIDE - a[0]) / (b[0] - a[0])), ...line.slice(k)];
}
/** The sections lie in the right cuts and on the known inner side, all of it. `corners`: where the line may be cut short a little. */
function checkSections(sections, inner, { room = 0.003, corners = [], count = 7 } = {}) {
  const known = begun(inner), roomAt = (p) => (corners.some((c) => far(p, c) < 0.05) ? 0.015 : room);
  assert.equal(sections.length, count + 1, 'sections');
  sections.forEach((section, i) => {
    const line = section.map(([x, y, z]) => { close(z, (LONG * i) / count, 1e-4, `section ${i}, its cut`); return [x, y]; });
    assert.ok(line.length >= 2, `section ${i} has ${line.length} points`);
    for (const p of line) assert.ok(offLine(p, inner) <= roomAt(p), `section ${i}: [${p}] is ${offLine(p, inner)} m off the inner side`);
    // Whether the first point is measured on the inner or the outer side makes one thickness.
    assert.ok(far(line[0], known[0]) < 0.02, `section ${i} begins at [${line[0]}], not [${known[0]}]`);
    assert.ok(far(line.at(-1), known.at(-1)) < 0.02, `section ${i} ends at [${line.at(-1)}], not [${known.at(-1)}]`);
    for (const [k, b] of known.slice(1).entries()) for (const t of evenly(0, 1, 10)) {
      const p = mix(known[k], b, t);
      if (far(p, known[0]) > 0.02 && far(p, known.at(-1)) > 0.02) assert.ok(offLine(p, line) <= roomAt(p), `section ${i} passes [${p}] at ${offLine(p, line)} m`);
    }
  });
}
/** What a perfect reading would give. */
const perfect = (inner) => evenly(0, LONG, 7).map((z) => begun(inner).map(([x, y]) => [x, y, z]));

test('the sums of this test: shapes, and what compares them', () => {
  for (const [x, y] of outside(PIPE)) close(Math.hypot(x, y), 0.5 + THICK, 1e-4, 'outside of the pipe');
  // 45 degrees: 1.8 cm out is 1.27 cm to the side and as much down.
  outside(VEE).forEach((p, i) => p.forEach((v, k) => close(v, VEE[i][k] + [1, -1][k] * 0.012728, 1e-6, 'outside of the V')));
  // Out of a corner of 45 degrees: tan 22.5 of the thickness further along.
  outside(BOX)[1].forEach((v, k) => close(v, [0.33 + THICK * Math.tan(rad(22.5)), -0.4 - THICK][k], 1e-9, 'outside of the box'));
  for (const [inner, more] of [[PIPE], [VEE], [BOX, { corners: BOX.slice(1, 3) }]]) {
    checkSections(perfect(inner), inner, more);
    for (const wrong of [
      perfect(outside(inner)), perfect(inner).map((s) => s.slice(0, -1).concat([mix(s.at(-2), s.at(-1), 0.3)])), perfect(inner).slice(1),
      perfect(inner).map((s, i) => (i === 3 ? s.map(([x, y, z]) => [x + 0.01, y, z]) : s)),
    ]) assert.throws(() => checkSections(wrong, inner, more), assert.AssertionError);
    // And the planks that belong to them are no reason to refuse anything.
    assert.equal(planksOf(build(text(perfect(inner)))).length, 12);
  }
});

test('half a pipe, a V and a box: sections lie on the known inner side', () => {
  for (const [inner, more] of [[PIPE], [VEE], [BOX, { corners: BOX.slice(1, 3) }]]) {
    const made = read(heap(modelOf(inner))), { sections, missing, far: off } = made.readings.plank;
    checkSections(sections, inner, more);
    close(missing, 0, 0.001, 'missing');
    assert.ok(off.within >= 0.99 && off.within <= 1, `within: ${off.within}`);
    assert.ok(Array.isArray(off.worst) && off.worst.every(({ at, off: by }) => at.length === 3 && Number.isFinite(by)), 'worst');
    assert.equal(planksOf(made).length, 12);
  }
});

test('a double skin is read on its outside, and faces that don\'t meet are fine', () => {
  const model = modelOf(PIPE), within = loft(() => PIPE.slice(0, -1), ROWS);
  checkSections(read(heap([...model, ...within])).readings.plank.sections, PIPE);
  // Each face drawn in a little, so that no two touch.
  const apart = model.map((t) => { const middle = [0, 1, 2].map((k) => (t[0][k] + t[1][k] + t[2][k]) / 3); return t.map((p) => mix(p, middle, 0.003)); });
  checkSections(read(heap(apart)).readings.plank.sections, PIPE);
});

test('outside goes with the lines, not with +X', () => {
  const [c, s] = [Math.cos(rad(210)), Math.sin(rad(210))], turn = ([x, y, z]) => [c * x + s * z, y, c * z - s * x], back = ([x, y, z]) => [c * x - s * z, y, c * z + s * x];
  const { first, last } = reading(), made = read(heap(modelOf(PIPE).map((t) => t.map(turn))), { first: first.map(turn), last: last.map(turn) });
  checkSections(made.readings.plank.sections.map((section) => section.map(back)), PIPE);
});

test('`every` is the longest gap, and a section ends as high as its line if the model goes on', () => {
  checkSections(read(heap(modelOf(PIPE)), { every: 0.4 }).readings.plank.sections, PIPE, { count: 6 });
  const { sections } = read(heap(modelOf(PIPE)), { first: upright(0, -0.5, -0.2), last: upright(LONG, -0.5, -0.2) }).readings.plank;
  for (const section of sections) {
    close(section.at(-1)[1], -0.2, 0.02, 'top');
    for (const [x, y] of section) close(Math.hypot(x, y), 0.5, 0.003, 'from the axis');
  }
});

/** A hole of 25 of the 90 degrees at each of these cuts, 5 cm to both sides. Behind it one sees the other side of the model. */
const holed = (...cuts) => modelOf(PIPE, (x, y, z) => { const a = (Math.atan2(x, -y) * 180) / Math.PI; return !(a > 34 && a < 60 && cuts.some((i) => Math.abs(z - i * EVERY) < 0.06)); });

test('a few holes are filled from what lies round them, many are refused', () => {
  const { sections, missing } = read(heap(holed(3))).readings.plank;
  // 26 of 87 degrees in one of 8 cuts: 3.7%.
  assert.ok(missing > 0.02 && missing < 0.05, `missing: ${missing}`);
  // Straight across such a hole is 1.3 cm off.
  checkSections(sections, PIPE, { room: 0.015 });
  refused(() => read(heap(holed(2, 4, 6))), 'plank', /can't be read/);
});

test('each refusal', () => {
  const model = heap(modelOf(PIPE)), { first, last } = reading();
  for (const models of [undefined, {}, { 'other.glb': model }]) refused(() => build(text(reading()), undefined, models), 'plank', /old\.glb/);
  refused(() => read(model, { first: [first[0], last[1]], last: [last[0], first[1]] }), 'plank', /cross/);
  refused(() => read(model, { first: [first[0], first[0]] }), 'plank', /length/);
  refused(() => read(model, { last: [last[0], last[0]] }), 'plank', /length/);
  refused(() => read([]), 'plank', /can't be read/);
  // As the pipe at each cut, and 6 cm further out half-way between two.
  const round = (by) => outside(PIPE, THICK + by), fine = evenly(0, LONG, 210);
  refused(() => read(heap(loft((z) => round(0.06 * Math.sin((Math.PI * z) / EVERY) ** 2), fine))), 'plank', /not where the model is/);
  // 4 cm out and in again each 1.2 m: the planks follow, and bend by 17 degrees in 30 cm one way, then the other.
  refused(() => read(heap(loft((z) => round(0.04 * Math.sin((2 * Math.PI * z) / 1.2)), fine))), 'plank', /zigzags/);
});

// The boat, melted and read back.
const BOAT = readFileSync(new URL('../boat.build.json', import.meta.url), 'utf8');
/** The README's own lines. Her rail lies lower than both tops. */
const HERS = { model: MODEL, first: [[0.03, 0.24, -2], [0.03, 0.74, -2.25]], last: [[0.03, 0.08, 1.9], [0.03, 0.66, 1.9]], every: 0.3 };
const boatWith = (sections) => { const file = JSON.parse(BOAT); file.pieces.plank.skin.sections = sections; return JSON.stringify(file); };
const quad = (a, b, c, d) => [[a, b, c], [a, c, d]];
/** Corners 2 and 3 of each cut through a plank are its outer ones: see `laySkin`. */
const outerFaces = (made) => planksOf(made).flatMap(({ rings }) => rings.slice(1).flatMap((b, i) => quad(rings[i][2], rings[i][3], b[3], b[2])));
const allFaces = (made) => planksOf(made).flatMap(({ rings }) => [...[rings[0], rings.at(-1)].flatMap((r) => quad(...r)), ...rings.slice(1).flatMap((b, i) => [0, 1, 2, 3].flatMap((k) => quad(rings[i][k], rings[i][(k + 1) % 4], b[(k + 1) % 4], b[k])))]);

const areaOf = ([a, b, c]) => { const u = sub(b, a), v = sub(c, a); return Math.sqrt(Math.max(0, dot(u, u) * dot(v, v) - dot(u, v) ** 2)) / 2; };
/** How far a point is from a triangle. */
function offFace(p, [a, b, c]) {
  const u = sub(b, a), v = sub(c, a), w = sub(p, a), uu = dot(u, u), uv = dot(u, v), vv = dot(v, v), wu = dot(w, u), wv = dot(w, v), k = uu * vv - uv * uv;
  const s = (vv * wu - uv * wv) / k, t = (uu * wv - uv * wu) / k;
  return k > 1e-16 && s >= 0 && t >= 0 && s + t <= 1 ? far(p, a.map((x, i) => x + u[i] * s + v[i] * t)) : offLine(p, [a, b, c, a]);
}
/** The share of places on `from`, spread evenly over its area, that lie within 2 cm of `to`. */
function shareNear(from, to, count = 1000) {
  const roll = dice(7), sums = [];
  for (const t of from) sums.push((sums.at(-1) ?? 0) + areaOf(t));
  let near = 0;
  for (let i = 0; i < count; i++) {
    const at = ((i + 0.5) / count) * sums.at(-1), [a, b, c] = from[sums.findIndex((s) => s >= at)];
    let [s, t] = [roll(), roll()];
    if (s + t > 1) [s, t] = [1 - s, 1 - t];
    const p = a.map((v, k) => v + (b[k] - v) * s + (c[k] - v) * t);
    if (to.some((face) => offFace(p, face) <= 0.02)) near++;
  }
  return near / count;
}
function checkBoat(made, old) {
  assert.equal(planksOf(made).length, planksOf(old).length, 'planks');
  assert.equal(ribsOf(made).length, ribsOf(old).length, 'ribs');
  close(made.mass, old.mass, 0.02 * old.mass, 'kg');
  close(made.float.level, old.float.level, 0.01, 'floats at');
  const [mine, hers] = [outerFaces(made), outerFaces(old)];
  for (const [what, share] of [['new on old', shareNear(mine, hers)], ['old on new', shareNear(hers, mine)]]) assert.ok(share >= 0.99, `${what}: only ${share} within 2 cm`);
}

test('the sums of this test: the boat, and what compares her', () => {
  const old = build(BOAT), faces = outerFaces(old), { rings } = planksOf(old)[0];
  close(offFace([0.2, 0.2, 0.5], [[0, 0, 0], [1, 0, 0], [0, 1, 0]]), 0.5, 1e-12, 'over a face');
  close(offFace([2, 0, 0], [[0, 0, 0], [1, 0, 0], [0, 1, 0]]), 1, 1e-12, 'beside a face');
  // The outer faces are the outer ones: all other corners lie one thickness behind them, and two planks of one place share theirs.
  for (const ring of rings) for (const k of [0, 1]) close(Math.min(...faces.map((t) => offFace(ring[k], t))), THICK, 0.002, 'inner corner to the outside');
  const middle = (t) => [0, 1, 2].map((k) => (t[0][k] + t[1][k] + t[2][k]) / 3);
  assert.ok(faces.every((t) => middle(t)[1] > -0.03) && Math.max(...faces.flat().map(([x]) => x)) > 0.81, 'outside');
  assert.equal(allFaces(old).length, 4 * faces.length + 4 * planksOf(old).length);
  checkBoat(old, old);
  // Her own inner side at every station, read off her planks, is a right answer too. 3 cm wider isn't.
  const half = planksOf(old).slice(0, planksOf(old).length / 2), stations = [], same = (p, q) => far(p, q) < 1e-9;
  for (const ring of half.flatMap((plank) => plank.rings)) {
    const two = ring.slice(0, 2), line = stations.find((all) => all.some((q) => two.some((p) => same(p, q))));
    if (line) line.push(...two.filter((p) => !line.some((q) => same(p, q))));
    else stations.push(two);
  }
  const lines = stations.map((line) => line.sort((a, b) => a[0] + a[1] - b[0] - b[1])).sort((a, b) => a[0][2] - b[0][2]);
  assert.ok(lines.every((line) => line.length === 9), 'each station has the 9 edges of 8 strips');
  checkBoat(build(boatWith(lines)), old);
  const shifted = (by) => shareNear(outerFaces(lay(boatWith(lines.map((line) => line.map(([x, y, z]) => [x + by, y, z]))))), faces);
  assert.ok(shifted(0.01) === 1, '1 cm wider');
  assert.ok(shifted(0.03) < 0.9, '3 cm wider');
});

/**
 * Her text with a reading in it, and what is kept of her own. What she says in `held` of ribs and seats goes: cuts lean
 * like her bow, ribs with them, so that other ribs meet the seats. Her wale ends 2 cm before the stem, not 1.7: that
 * narrow a gap is only allowed while the top plank fills it, and a rail read 1 cm low would decide.
 */
function readingOf(file) {
  const all = structuredClone(file);
  all.pieces.plank.skin.sections = HERS;
  all.held = all.held.filter(({ a }) => !a.startsWith('rib/'));
  all.pieces.wale.stick[0] = [0.066, 0.714, -2.247];
  return all;
}
function checkMelted(file, faces, old) {
  const models = { [MODEL]: heap(faces, 5) }, source = JSON.stringify(file);
  // Her `expect` is still in the text, so a build that isn't refused keeps it.
  const made = build(source, undefined, models), { missing, far: off } = made.readings.plank;
  checkBoat(made, old);
  assert.ok(missing < 0.01, `missing: ${missing}`);
  assert.ok(off.within >= 0.99, `within: ${off.within}`);
  return () => assert.equal(build(source, undefined, models).text, made.text, 'two builds');
}

test('the boat melted and read back, from the outside of her planks or from all their faces', () => {
  const old = build(BOAT), file = readingOf(JSON.parse(BOAT));
  // Her bow is curved, up to 5 cm before the straight line `first`, so light comes in there beside the stem.
  delete file.expect.closed;
  checkMelted(file, outerFaces(old), old)();
  checkMelted(file, allFaces(old), old);
});

test('the boat with a straight bow, melted and read back, lets no light in and keeps all that she expects', () => {
  const file = JSON.parse(BOAT), { plank, stem } = file.pieces, [[, low, from], [, high, to]] = HERS.first;
  plank.skin.sections[0] = plank.skin.sections[0].map(([x, y]) => [x, y, from + ((to - from) * (y - low)) / (high - low)]);
  // 5 mm wider on each side than where the planks begin, so that a millimetre doesn't decide.
  Object.assign(stem, { stick: [[0, 0.17, -1.95], [0, 0.74, -2.25]], wide: 0.07 });
  // Weight and water line hardly change with the bow, so they are the boat's own.
  const old = { ...build(BOAT), pieces: lay(JSON.stringify(file)).pieces };
  checkMelted(readingOf(file), outerFaces(old), old);
});

test('a `.glb` beside the text is read, with its nodes moved and turned', async (t) => {
  const from = folder(t), out = folder(t), path = join(from, 'try.build.json'), model = heap(modelOf(PIPE)), half = model.length >> 1;
  writeFileSync(path, text(reading()));
  await assert.rejects(cookPieces(path, out), (error) => error instanceof CookError && /plank/.test(error.message) && /old\.glb/.test(error.message));

  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene();
  const mesh = (list, indexed) => {
    const primitive = document.createPrimitive().setAttribute('POSITION', document.createAccessor().setType('VEC3').setArray(new Float32Array(list.flat(2))).setBuffer(buffer));
    if (indexed) primitive.setIndices(document.createAccessor().setType('SCALAR').setArray(new Uint16Array(list.length * 3).map((_, i) => i)).setBuffer(buffer));
    return document.createMesh().addPrimitive(primitive);
  };
  // One half lies as it is. The other hangs on a node that is moved by [1, 2, 3], in one turned by 90 degrees about Y and twice as large, which
  // brings [x, y, z] to [2z, 2y, -2x] and then there. So the file has the way back.
  const turned = model.slice(half).map((face) => face.map(([x, y, z]) => [-(z - 3) / 2, (y - 2) / 2, (x - 1) / 2]));
  const inner = document.createNode('turned').setRotation([0, Math.SQRT1_2, 0, Math.SQRT1_2]).setScale([2, 2, 2]).setMesh(mesh(turned, false));
  scene.addChild(document.createNode('still').setMesh(mesh(model.slice(0, half), true))).addChild(document.createNode('moved').setTranslation([1, 2, 3]).addChild(inner));
  const there = inner.getWorldMatrix(), [x, y, z] = turned[0][0];
  [0, 1, 2].forEach((k) => close(there[k] * x + there[4 + k] * y + there[8 + k] * z + there[12 + k], model[half][0][k], 1e-6, 'this test\'s own way back'));
  await new NodeIO().write(join(from, MODEL), document);

  const made = await cookPieces(path, out);
  checkSections(made.readings.plank.sections, PIPE);
  close(made.readings.plank.missing, 0, 0.001, 'missing');
  assert.equal(planksOf(made).length, 12);
  assert.ok(existsSync(join(out, 'try.pieces.ron')));
});
