// The main mast of our ship, as text, beside the old one. Written before the model: what it has to be comes from the old mast.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { mastAlone, rigging } from '../make-detailed-ship.mjs';
import { Parts, add, cross, sub, unit } from '../src/detail.mjs';
import { draw } from '../src/draw.mjs';
import { build } from '../src/pieces.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url)), FILE = new URL('../ship-mast.build.json', import.meta.url);
const apart = (p, q) => Math.hypot(...p.map((v, i) => v - q[i])), dot = (p, q) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
const say = (ends) => ends.map((p) => `[${p.map((v) => v.toFixed(3)).join(', ')}]`).join(' to ');
/** How far the two ends of two ropes are from each other, the worse one, whichever way round they are told. */
const between = ([a, b], [c, d]) => Math.min(Math.max(apart(a, c), apart(b, d)), Math.max(apart(a, d), apart(b, c)));
const once = (make) => { let made; return () => (made ??= make()); };

// ---- The old one
const old = once(() => mastAlone(library, 'main', 0));
/** Every old rope, as its two ends. */
const oldRopes = once(() => {
  // `rigging` takes 8 s, nearly all of it for settling sails. Here every sail is a flat sheet: no rope of ours hangs on one.
  Object.defineProperty(Parts.prototype, 'settled', { configurable: true, get: () => () => (u, v) => [u, v, 0], set() {} });
  try { return rigging(library).lines.map(({ kind, points }) => ({ kind, ends: [points[0], points.at(-1)].sort((p, q) => q[1] - p[1]) })); } finally { delete Parts.prototype.settled; }
});
/** From the mast (x = 0, z = 3.5, the upper parts up to 0.7 m ahead) at least 3 m down. That leaves out the lifts of the yard. */
const fromMast = once(() => oldRopes().filter(({ kind, ends: [[x, y, z], low] }) => ['heavy', 'standing'].includes(kind) && Math.abs(x) < 0.3 && z > 2.7 && z < 3.8 && y - low[1] > 3));
/** The topmast shrouds end on the rim of the top, within 1.5 m of the mast. All others go to the side or to the foremast. */
const onTop = ({ ends: [, [x, , z]] }) => Math.hypot(x, z - 3.5) < 1.5;
const held = () => fromMast().filter((rope) => !onTop(rope)), topmast = () => fromMast().filter(onTop);
/**
 * The upper 10 cm of the ropes that hold her, 4 cm thick, as two crossed ribbons. On the old ship some end up to 6 cm
 * beside the wood, in the air. A new rope must end on something, so what she has under these bits isn't too much.
 */
const ropeEnds = once(() => held().flatMap(({ ends: [high, low] }) => {
  const along = unit(sub(low, high)), wide = unit(cross(along, [1, 0, 0])), end = add(high, along, 0.1);
  return [wide, cross(along, wide)].flatMap((way) => [[high, high, end], [end, end, high]].map(([p, q, r], i) => [add(p, way, 0.02), add(q, way, -0.02), add(r, way, i ? -0.02 : 0.02)]));
}));

// ---- The new one
const text = () => { assert.ok(existsSync(FILE), 'tools/cooker/ship-mast.build.json is missing: the mast is not made yet'); return readFileSync(FILE, 'utf8'); };
const model = once(() => build(text()));
const isFree = ({ pieces }) => pieces.some(({ moves }) => moves?.free);
function mast() {
  const free = model().objects.filter(isFree);
  assert.equal(free.length, 1, `one object is free, not ${free.length}`);
  return free[0];
}
/** Metres that an end of a drawn rope may be off, and how thick it may be at most. An old one is 4 cm thick. */
const OFF = 0.03, THICK = 0.06;
/** The middles of the two ends of a long thin shape that is only drawn, or null. */
function endsOf({ solid, turned }) {
  if (turned) {
    const { at, along, profile } = turned, end = ([far]) => at.map((v, i) => v + along[i] * far);
    return Math.max(...profile.map(([, r]) => r)) * 2 <= THICK ? [end(profile[0]), end(profile.at(-1))] : null;
  }
  if (!solid[0].box) return null;
  const { at, half, turn: [x, y, z, w] } = solid[0].box, long = half.indexOf(Math.max(...half));
  if (half.some((v, i) => i !== long && v * 2 > THICK)) return null;
  const way = [[1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)], [2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)], [2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)]][long];
  return [-1, 1].map((s) => at.map((v, i) => v + way[i] * half[long] * s));
}
/**
 * The triangles of the free object without its drawn ropes. Which ones those are is not asked of names or looks: a
 * `trim` is a rope if it is thin and runs between the two ends of any old rope. Ropes in `ropes` are never drawn here.
 * So a drawn rope in a wrong place stays in the outline, and is found.
 */
function newTriangles(level) {
  const { pieces, stands } = mast(), isRope = (shape) => { const ends = endsOf(shape); return ends && oldRopes().some((rope) => between(ends, rope.ends) <= OFF); };
  const { document, levels } = draw(pieces.map((piece) => ({ ...piece, trim: (piece.trim ?? []).filter((shape) => !isRope(shape)) })), { stands, library });
  return document.getRoot().listNodes().filter((node) => levels[level].includes(node.getName())).flatMap((node) => node.getMesh().listPrimitives().flatMap((primitive) => {
    const places = primitive.getAttribute('POSITION'), index = primitive.getIndices();
    return Array.from({ length: index.getCount() / 3 }, (_, t) => [0, 1, 2].map((c) => places.getElement(index.getScalar(3 * t + c), [])));
  }));
}

// ---- The pictures
/** Pixels a metre. She is 20.88 m from foot to truck, so 1,044 of a picture 1,080 high, with a little air. A pixel is 2 cm. */
const SCALE = 50, PICTURE = 1200, MIDDLE = [0, 11.84, 3.4];
/** Right and up in each picture. The last looks from ahead on starboard, 30 degrees from above. */
const [c, s] = [Math.cos(Math.PI / 6), 0.5], h = Math.SQRT1_2;
const VIEWS = { front: [[-1, 0, 0], [0, 1, 0]], side: [[0, 0, -1], [0, 1, 0]], above: [[1, 0, 0], [0, 0, -1]], slanting: [[-h, 0, -h], [-h * s, c, h * s]] };
/** Fills each pixel whose middle lies in a triangle or on its edge. */
function picture(triangles, [right, up]) {
  const filled = new Uint8Array(PICTURE * PICTURE);
  const flat = (p) => { const from = p.map((v, i) => v - MIDDLE[i]); return [right, up].map((way) => dot(from, way) * SCALE + PICTURE / 2); };
  for (const triangle of triangles) {
    const [a, b, d] = triangle.map(flat), [low, high] = [Math.min, Math.max].map((pick) => [0, 1].map((i) => pick(a[i], b[i], d[i])));
    assert.ok(low.every((v) => v > 2) && high.every((v) => v < PICTURE - 2), `a triangle reaches out of the picture: ${say(triangle)}`);
    const side = (p, q, x, y) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]), turn = Math.sign(side(a, b, ...d));
    if (!turn) continue;
    for (let j = Math.ceil(low[1] - 0.5); j + 0.5 <= high[1]; j++) for (let i = Math.ceil(low[0] - 0.5); i + 0.5 <= high[0]; i++) {
      if ([[a, b], [b, d], [d, a]].every(([p, q]) => side(p, q, i + 0.5, j + 0.5) * turn >= -1e-9)) filled[j * PICTURE + i] = 1;
    }
  }
  return filled;
}
/** The filled pixels of one picture with none of the other on them or on the 8 around them, as places in the picture. */
function lonely(one, other) {
  const found = [], around = [-1, 0, 1].flatMap((j) => [-1, 0, 1].map((i) => j * PICTURE + i));
  one.forEach((on, k) => { if (on && !around.some((by) => other[k + by])) found.push([k % PICTURE, Math.floor(k / PICTURE)]); });
  return found;
}
/** What differs by more than a pixel, in words: metres to the right of and above the middle of the picture. */
const differences = (now, before, views = Object.keys(VIEWS), ends = []) => views.flatMap((view) => {
  const [a, b] = [now, before].map((list) => picture(list, VIEWS[view]));
  return [['too much', lonely(a, ends.length ? picture([...before, ...ends], VIEWS[view]) : b)], ['missing', lonely(b, a)]].filter(([, list]) => list.length)
    .map(([what, list]) => `${view}: ${list.length} pixels ${what}, such as at ${list[list.length >> 1].map((v) => ((v + 0.5 - PICTURE / 2) / SCALE).toFixed(2))}`);
});

test('the pictures tell a spar that is thicker or moved, and nothing else', () => {
  const change = (is, to) => old().map((triangle) => (triangle.every(is) ? triangle.map(to) : triangle)), all = () => true, px = 1 / SCALE;
  assert.deepEqual(differences(old(), old()), []);
  assert.deepEqual(differences(change(all, (p) => p.map((v) => v + 0.4 * px)), old()), [], 'less than a pixel off');
  // The topgallant mast, the only thing above 17.5 m. Its axis is at z = 2.949. In the picture from above the top hides it.
  const gallant = ([, y]) => y > 15, seen = ['front', 'side', 'slanting'];
  const thicker = change(gallant, ([x, y, z]) => { const r = Math.hypot(x, z - 2.949) || 1, k = 1 + (1.5 * px) / r; return [x * k, y, 2.949 + (z - 2.949) * k]; });
  const moved = change(gallant, ([x, y, z]) => [x + 3 * px, y, z + 3 * px]);
  for (const wrong of [thicker, moved]) for (const view of seen) assert.ok(differences(wrong, old(), [view]).length, `${view}: not found`);
  assert.ok(differences(change(all, ([x, y, z]) => [x + 3 * px, y, z]), old(), ['above']).length, 'above: not found');
});

test('the same outline as the old mast, within a pixel', () => {
  // At 2 cm a pixel the engine shows level 1, and level 0 closer by.
  for (const level of [0, 1]) assert.deepEqual(differences(newTriangles(level), old(), undefined, ropeEnds()), [], `level ${level}`);
});

test('the ropes that hold her end where the old ones do, and there are no others', () => {
  const before = held().map(({ ends }) => ends);
  assert.equal(before.length, 17, '5 shrouds and 2 backstays a side, and 3 stays');
  // Nothing here has a hinge, so every object has its [0, 0, 0] where the model has it.
  const now = model().joints.filter(({ kind }) => kind === 'rope').map(({ name, at, to }) => ({ name, ends: [at, to] }));
  const same = (a, b) => between(a, b) <= 1e-3;
  for (const ends of before) assert.equal(now.filter((rope) => same(rope.ends, ends)).length, 1, `ropes from ${say(ends)}`);
  assert.deepEqual(now.filter((rope) => !before.some((ends) => same(rope.ends, ends))).map(({ name, ends }) => `${name}: ${say(ends)}`), [], 'ropes too many');
  assert.equal(now.length, 17);
});

test('one free mast and what stands on the ground, and the topmast shrouds are drawn', () => {
  const { objects, joints } = model(), drawn = mast().pieces.flatMap(({ trim = [] }) => trim.map(endsOf)).filter(Boolean);
  for (const object of objects) if (!isFree(object)) assert.equal(object.stands, 'ground', object.name);
  assert.ok(objects.length > 1, 'nothing stands on the ground');
  assert.deepEqual(joints.filter(({ kind }) => kind !== 'rope'), [], 'only ropes join them');
  assert.equal(topmast().length, 6, '3 a side');
  for (const { ends } of topmast()) assert.ok(drawn.some((each) => between(each, ends) <= OFF), `no thin trim within ${OFF} m of both ends of the shroud from ${say(ends)}`);
});

test('the same text makes the same mast', () => {
  const told = ({ objects, joints }) => JSON.stringify([objects.map(({ name, text: own }) => [name, own]), joints]);
  assert.equal(told(build(text())), told(model()));
});
