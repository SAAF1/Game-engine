// Boards on a flat side. Written before the code: the answers come from the README, "Boards on a flat side", worked out
// by hand, or from our own shed, whose boards we know. What was read from a model is measured on the boards it gives.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { Document, NodeIO } from '@gltf-transform/core';
import { cookPieces } from '../src/cook.mjs';
import { build, lay } from '../src/pieces.mjs';
import { solidOf } from '../src/solids.mjs';
import { dot, folder, refused, sub } from './helpers.mjs';

/** `FOUND`: how well the edges of a model are found. Metres. */
const MODEL = 'old.glb', THICK = 0.02, EXACT = 2e-4, FOUND = 0.002;
const close = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room, `${what}: ${found}, not ${want}`);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v) => v.map((c) => c / Math.hypot(...v));

/** A side from its three points: its ways right, up and out, and how to get there and back. */
function frame([a, b, c]) {
  const right = unit(sub(b, a)), slant = sub(c, a), up = unit(slant.map((v, k) => v - right[k] * dot(slant, right))), out = cross(right, up);
  return { right, up, out, to: ([x, y], z = 0) => a.map((v, k) => v + x * right[k] + y * up[k] + z * out[k]), from: (p) => { const d = sub(p, a); return [dot(d, right), dot(d, up), dot(d, out)]; } };
}
/** Three points for a side that begins at `a`. */
const side = (a, right, up, wide, high) => [a, a.map((v, k) => v + right[k] * wide), a.map((v, k) => v + up[k] * high)];
/** A front: who looks at it from -Z has +X to the left. */
const front = (wide, high) => side([1, 0.5, -2], [-1, 0, 0], [0, 1, 0], wide, high);
/** Turned and leaning back. */
const leaning = (wide, high) => side([0.3, 1, -0.7], [0.8, 0, 0.6], [0.48, 0.6, -0.64], wide, high);
const rect = (x, y, X, Y) => [[x, y], [X, y], [X, Y], [x, Y]];

const areaOf = (ring) => ring.reduce((sum, p, i) => { const q = ring[(i + 1) % ring.length]; return sum + p[0] * q[1] - q[0] * p[1]; }, 0) / 2;
const total = (rings) => rings.reduce((sum, ring) => sum + areaOf(ring), 0);
/** The tightest outline round flat points, counter-clockwise. */
function round(points) {
  const sorted = points.toSorted((p, q) => (Math.abs(p[0] - q[0]) > 1e-7 ? p[0] - q[0] : p[1] - q[1]));
  const half = (list) => list.reduce((line, p) => {
    while (line.length > 1 && areaOf([line.at(-2), line.at(-1), p]) < 1e-9) line.pop();
    return [...line, p];
  }, []).slice(0, -1);
  return [...half(sorted), ...half(sorted.toReversed())];
}
/** The edges of a counter-clockwise outline as [a, b, c], with a x + b y <= c inside. */
const edges = (ring) => ring.map((p, i) => { const q = ring[(i + 1) % ring.length], [a, b] = unit([q[1] - p[1], p[0] - q[0]]); return [a, b, a * p[0] + b * p[1]]; });
/** What of an outline lies inside one edge. */
const cut = (ring, [a, b, c]) => ring.flatMap((p, i) => {
  const q = ring[(i + 1) % ring.length], here = a * p[0] + b * p[1] - c, there = a * q[0] + b * q[1] - c, k = here / (here - there);
  return [...(here <= 0 ? [p] : []), ...(here * there < 0 ? [[p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]] : [])];
});

/** The outlines of pieces on a side. All must reach from the side `THICK` inwards. */
function ringsOf(pieces, on) { const { from } = frame(on);
  return pieces.map(({ name, solid }) => {
    const points = solid.flatMap((each) => solidOf(each).points).map(from), ring = round(points.map(([x, y]) => [x, y]));
    for (const [x, y, z] of points) assert.ok(Math.abs(z) < EXACT || Math.abs(z + THICK) < EXACT, `${name}: [${x}, ${y}] lies ${z} out of the side`);
    close(points.filter(([, , z]) => z > -THICK / 2).length, points.length / 2, 0, `${name}: corners outside`);
    return ring;
  });
}
function sameRing(found, want, what, room = EXACT) {
  const all = `${what}: ${JSON.stringify(found)}, not ${JSON.stringify(want)}`;
  assert.equal(found.length, want.length, all);
  for (const p of want) assert.ok(found.some((q) => Math.hypot(p[0] - q[0], p[1] - q[1]) <= room), all);
}
const text = (boards, more = {}) => JSON.stringify({ name: 'try', stands: 'loose', pieces: { wall: { boards, thick: THICK, of: 'pine', look: 'spar' }, ...more } });
/** The boards that are laid, and their outlines on the side. */
const laid = (boards, models) => { const { pieces } = lay(text(boards), models); return { pieces, rings: ringsOf(pieces, boards.on) }; };
function expect(boards, want) { const { pieces, rings } = laid(boards);
  assert.deepEqual(pieces.map(({ name }) => name), want.map((_, i) => `wall/${i}`)); rings.forEach((ring, i) => sameRing(ring, want[i], `board ${i}`)); return pieces; }
const grainOf = ({ grain }, way) => close(Math.abs(dot(grain, way)), 1, 1e-6, `grain ${grain}`);

/** Where a line across an outline goes in and out. `axis`: the way it goes, 0 or 1. */
function span(ring, axis, at) { const on = ring.flatMap((p, i) => { const q = ring[(i + 1) % ring.length], [s, t] = [p[1 - axis] - at, q[1 - axis] - at]; return s < 0 !== t < 0 ? [p[axis] + ((q[axis] - p[axis]) * s) / (s - t)] : []; }); return on.length ? [Math.min(...on), Math.max(...on)] : null; }
/** All places without a board inside the outline round them, as patches of a grid of 1 cm. A gap of 3 mm is none. */
function patches(rings) {
  const hull = round(rings.flat()), lines = rings.map(edges), inside = (list, [x, y], more) => list.every(([a, b, c]) => a * x + b * y <= c + more), limits = edges(hull), open = new Map(), found = [];
  const ends = [0, 1].map((k) => [Math.min(...hull.map((p) => p[k])), Math.max(...hull.map((p) => p[k]))]);
  for (let i = 0; ends[0][0] + i / 100 < ends[0][1]; i++) for (let j = 0; ends[1][0] + j / 100 < ends[1][1]; j++) {
    const p = [ends[0][0] + (i + 0.5) / 100, ends[1][0] + (j + 0.5) / 100];
    if (inside(limits, p, 0) && !lines.some((list) => inside(list, p, 0.002))) open.set(`${i} ${j}`, [i, j]);
  }
  while (open.size) {
    const [[key, first]] = open, cells = [first]; open.delete(key);
    for (const [i, j] of cells) for (const next of [`${i + 1} ${j}`, `${i - 1} ${j}`, `${i} ${j + 1}`, `${i} ${j - 1}`]) if (open.has(next)) { cells.push(open.get(next)); open.delete(next); }
    if (cells.length >= 10) found.push(cells); } return found;
}
/** Boards fill this outline but for these openings, each `[[x, y], [X, Y]]`. Beyond an edge at the outline there is no board. */
function checkSide(rings, outline, openings, room) {
  const hull = round(rings.flat());
  for (const [a, b, c] of edges(outline)) close(Math.max(...hull.map(([x, y]) => a * x + b * y)), c, room, `the outline towards [${a}, ${b}]`);
  const long = outline.reduce((sum, p, i) => sum + Math.hypot(...[0, 1].map((k) => p[k] - outline.at(i - 1)[k])), 0);
  close(areaOf(hull), areaOf(outline), long * room, 'm2 in the outline'); assert.equal(patches(rings).length, openings.length, 'openings');
  const limits = [0, 1].map((k) => [Math.min(...outline.map((p) => p[k])), Math.max(...outline.map((p) => p[k]))]);
  for (const [low, high] of openings) for (const axis of [0, 1]) for (const end of [0, 1]) {
    const want = [low, high][end][axis], other = 1 - axis, middle = (low[axis] + high[axis]) / 2;
    const near = [0.1, 0.3, 0.5, 0.7, 0.9].map((t) => {
      const spans = rings.map((ring) => span(ring, axis, low[other] + (high[other] - low[other]) * t)).filter(Boolean);
      assert.ok(!spans.some(([from, to]) => from < middle && to > middle), `a board in the opening [${low}], [${high}]`);
      return end ? Math.min(...spans.map(([from]) => from).filter((v) => v > middle)) : Math.max(...spans.map(([, to]) => to).filter((v) => v < middle));
    });
    const what = `edge ${want} of the opening [${low}], [${high}]: ${near}`;
    if (Math.abs(want - limits[axis][end]) < 1e-3) assert.ok(near.every((v) => !Number.isFinite(v)), what);
    // One of the five lines may run into a gap.
    else assert.ok(near.filter((v) => Math.abs(v - want) <= room).length >= 4, what);
  }
}

test('strips from the foot up, as few as `wide` allows, half of the gap from each, thickness inwards', () => {
  const on = front(2, 0.9), told = { on, outline: rect(0, 0, 2, 0.9), wide: 0.3, gap: 0.004 };
  const want = [rect(0, 0, 2, 0.298), rect(0, 0.302, 2, 0.598), rect(0, 0.602, 2, 0.9)], pieces = expect(told, want);
  for (const piece of pieces) { grainOf(piece, [1, 0, 0]); assert.deepEqual([piece.of, piece.look], ['pine', 'spar']); }
  // In the model: from x = 1 to -1, and inwards is +Z.
  const { low, high } = solidOf(pieces[0].solid[0]); [-1, 0.5, -2].forEach((v, k) => close(low[k], v, EXACT, 'low')); [1, 0.798, -1.98].forEach((v, k) => close(high[k], v, EXACT, 'high'));
  // Of the third point only the height counts.
  expect({ ...told, on: [on[0], on[1], [-0.3, 1.4, -2]] }, want);
  // A hair less than three times as wide: four strips.
  assert.equal(laid({ ...told, wide: 0.299 }).pieces.length, 4);
});

test('upright strips from the left, with joints: along its way in each strip', () => {
  const on = front(2, 1), edge = (i) => (2 * i) / 7, told = { on, outline: rect(0, 0, 2, 1), wide: 0.3, gap: 0.004, way: 'up', joints: [0.6] };
  const pieces = expect(told, Array.from({ length: 7 }, (_, i) => [edge(i) + (i ? 0.002 : 0), edge(i + 1) - (i < 6 ? 0.002 : 0)]).flatMap(([x, X]) => [rect(x, 0, X, 0.598), rect(x, 0.602, X, 1)]));
  for (const piece of pieces) grainOf(piece, [0, 1, 0]);
  // Along the foot a joint is counted from the left.
  expect({ ...told, way: undefined, wide: 0.5, joints: [0.5, 1.5] }, [[0, 0.498], [0.502, 1]].flatMap(([y, Y]) => [rect(0, y, 0.498, Y), rect(0.502, y, 1.498, Y), rect(1.502, y, 2, Y)]));
});

test('a roof: up goes along its slope, thickness square to it', () => {
  // 3 up on 4 back, so out is [0, 0.8, 0.6], and 2 cm inwards are 1.6 down and 1.2 back.
  const on = [[-1, 1, 2], [1, 1, 2], [0, 1.6, 1.2]], [board, ...rest] = expect({ on, outline: rect(0, 0, 2, 1), wide: 0.25, gap: 0 }, [0, 0.25, 0.5, 0.75].map((y) => rect(0, y, 2, y + 0.25)));
  assert.equal(rest.length, 3);
  grainOf(board, [1, 0, 0]); const { points } = solidOf(board.solid[0]);
  for (const want of [-1, 1].flatMap((x) => [[x, 1, 2], [x, 1.15, 1.8], [x, 0.984, 1.988], [x, 1.134, 1.788]])) assert.ok(points.some((p) => Math.hypot(...sub(p, want)) < EXACT), `no corner at ${want}`);
});

const GABLE = [[0, 0], [2, 0], [2, 1], [1, 1.5], [0, 1]];
test('under a gable boards end slanting', () => {
  const told = { on: front(2, 1.5), outline: GABLE, wide: 0.25 };
  const top = (y) => [[0.5 + 2 * (y - 1.25), y], [1.5 - 2 * (y - 1.25), y], [1, 1.5]];
  expect({ ...told, gap: 0 }, [...[0, 1, 2, 3].map((i) => rect(0, i / 4, 2, (i + 1) / 4)), [[0, 1], [2, 1], [1.5, 1.25], [0.5, 1.25]], top(1.25)]);
  sameRing(laid({ ...told, gap: 0.004 }).rings[5], top(1.252), 'top');
  // Upright: 1 m at the sides, and half as much more as it is from there.
  const high = (x) => 1 + 0.5 * Math.min(x, 2 - x);
  expect({ ...told, gap: 0, way: 'up' }, Array.from({ length: 8 }, (_, i) => [i / 4, (i + 1) / 4]).map(([x, X]) => [[x, 0], [X, 0], [X, high(X)], [x, high(x)]]));
});

test('strips begin and end at the edges of openings, inside and at the foot', () => {
  const third = 0.8 / 3, on = front(2.4, 2), outline = rect(0, 0, 2.4, 2), window = [[0.8, 0.8], [1.4, 1.2]], door = [[0.5, 0], [1.3, 1.5]], told = { on, outline, wide: 0.3, gap: 0 };
  const level = (from) => [0, 1, 2].map((i) => rect(0, from + i * third, 2.4, from + (i + 1) * third)), beside = [0.8, 1].flatMap((y) => [rect(0, y, 0.8, y + 0.2), rect(1.4, y, 2.4, y + 0.2)]);
  expect({ ...told, openings: [window] }, [...level(0), ...beside, ...level(1.2)]);
  // A joint inside the window parts only what runs below and above it.
  expect({ ...told, openings: [window], joints: [1.15] }, [0, 1.2].map((from) => level(from).flatMap(([[x, y], , [X, Y]]) => [rect(x, y, 1.15, Y), rect(1.15, y, X, Y)])).flatMap((rows, i) => (i ? rows : [...rows, ...beside])));
  expect({ ...told, openings: [door] }, [...[0, 1, 2, 3, 4].flatMap((i) => [rect(0, i * 0.3, 0.5, (i + 1) * 0.3), rect(1.3, i * 0.3, 2.4, (i + 1) * 0.3)]), rect(0, 1.5, 2.4, 1.75), rect(0, 1.75, 2.4, 2)]);
  const strips = (from, to, count, low) => Array.from({ length: count }, (_, i) => rect(from + ((to - from) * i) / count, low, from + ((to - from) * (i + 1)) / count, 2));
  expect({ ...told, openings: [door], way: 'up' }, [...strips(0, 0.5, 2, 0), ...strips(0.5, 1.3, 3, 1.5), ...strips(1.3, 2.4, 4, 0)]);
  // Of a board's ends at the window nothing is taken.
  const { rings } = laid({ ...told, openings: [window], gap: 0.004 }); assert.equal(rings.length, 10);
  close(Math.max(...rings[3].map(([x]) => x)), 0.8, EXACT, 'left of the window');
  close(Math.min(...rings[4].map(([x]) => x)), 1.4, EXACT, 'right of the window');
});

test('edges less than 1 cm apart count as one, the one further from the opening\'s middle', () => {
  const told = { on: front(2.4, 2), outline: rect(0, 0, 2.4, 2), wide: 0.3, gap: 0 }, tops = laid({ ...told, openings: [[[0.4, 0.8], [0.8, 1.2]], [[1.4, 0.8], [2, 1.206]]] }).rings;
  // Strips: 3 in 0.8 m, 2 in 0.406, 3 in 0.794.
  assert.equal(tops.length, 3 + 2 * 3 + 3);
  checkSide(tops, told.outline, [[[0.4, 0.8], [0.8, 1.206]], [[1.4, 0.8], [2, 1.206]]], EXACT);
  checkSide(laid({ ...told, openings: [[[0.5, 0.006], [1.3, 1.5]]] }).rings, told.outline, [[[0.5, 0], [1.3, 1.5]]], EXACT);
});

test('areas add up, and only what is tiny is left out', () => {
  // 2.5 m2 under the gable, and the two openings have 0.24 and 0.54.
  const openings = [[[0.3, 0.5], [0.7, 1.1]], [[1, 0], [1.6, 0.9]]];
  for (const on of [front(2, 1.5), leaning(2, 1.5)]) for (const way of [{}, { way: 'up' }]) for (const joints of [{}, { joints: [0.4, 1.2] }]) {
    const { rings } = laid({ on, outline: GABLE, openings, wide: 0.17, gap: 0, ...way, ...joints });
    close(total(rings), 2.5 - 0.24 - 0.54, 1e-4, 'm2');
    checkSide(rings, GABLE, openings, EXACT);
  }
  // 6 mm long, and then 3 cm.
  const told = { on: front(2, 1), outline: rect(0, 0, 2, 1), wide: 0.25, gap: 0 };
  expect({ ...told, joints: [0.006] }, [0, 1, 2, 3].map((i) => rect(0.006, i / 4, 2, (i + 1) / 4)));
  assert.equal(laid({ ...told, joints: [0.03] }).pieces.length, 8);
  // Before this joint lies a tip 15 mm long and 7.5 high: 0.56 cm2.
  const { rings } = laid({ ...told, outline: [[0, 0], [2, 0], [2, 1]], joints: [0.015] });
  assert.equal(rings.length, 4); close(Math.min(...rings[0].map(([x]) => x)), 0.015, EXACT, 'begins at');
});

// Walls to be read.
function dice(seed) { return () => { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return seed / 2 ** 31; }; }
/** A loose heap: any order, any corner first, a third of the faces turned the other way. */
function heap(list) {
  const roll = dice(3), all = list.map((t) => { const k = Math.floor(roll() * 3), [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]; return roll() < 1 / 3 ? [a, c, b] : [a, b, c]; });
  return all.map((t) => [roll(), t]).sort((a, b) => a[0] - b[0]).map(([, t]) => t);
}
/** Outlines on a side as triangles, `z` metres out of it. */
const sheet = (rings, on, z = 0) => { const { to } = frame(on); return rings.flatMap((ring) => ring.slice(2).map((c, i) => [ring[0], ring[i + 1], c].map((p) => to(p, z)))); };
/** Boards 20 cm high with slits of 3 mm, sawn off at openings of any shape without a dent. */
function wall(outline, openings = []) {
  const high = Math.max(...outline.map((p) => p[1])), wide = Math.max(...outline.map((p) => p[0]));
  let rings = Array.from({ length: Math.ceil(high / 0.2 - 1e-9) }, (_, i) => rect(0, i * 0.2 + (i ? 0.0015 : 0), wide, Math.min(high, (i + 1) * 0.2 - 0.0015 + ((i + 1) * 0.2 >= high - 1e-9 ? 0.0015 : 0))));
  for (const edge of edges(outline)) rings = rings.map((ring) => cut(ring, edge));
  for (const hole of openings) rings = rings.flatMap((ring) => {
    const parts = []; let rest = ring;
    for (const [a, b, c] of edges(hole)) { parts.push(cut(rest, [-a, -b, -c])); rest = cut(rest, [a, b, c]); }
    return parts;
  }).filter((ring) => ring.length > 2 && areaOf(ring) > 1e-9);
  return rings; }
const asRect = ([[x, y], [X, Y]]) => rect(x, y, X, Y);
const reading = (on, more = {}) => ({ on, model: MODEL, wide: 0.25, gap: 0, ...more });
const read = (model, on, more) => laid(reading(on, more), { [MODEL]: heap(model) });
const HOUSE = rect(0, 0, 3, 2.2), HOLES = [[[0.4, 0], [1.237, 1.917]], [[1.873, 0.912], [2.641, 1.533]]];
const HIP = [[0, 0], [2.4, 0], [2.4, 1.4], [1.2, 2.1], [0, 1.4]], HIGH = [[[0.9, 0.57], [1.5, 1.23]]];

// The real one. Places of each side as [along, up] from its first point, out of the numbers in the shed's text.
const SHED = JSON.parse(readFileSync(new URL('../shed.build.json', import.meta.url), 'utf8'));
const SIDES = {
  front: { on: [[1.2, 0.05, -1.02], [-1.2, 0.05, -1.02], [1.2, 2.3, -1.02]], outline: rect(0, 0, 2.4, 2.149), openings: [[[0.25, 0], [1.05, 1.7465]]] },
  left: { on: [[-1.22, 0.05, -1.02], [-1.22, 0.05, 1.02], [-1.22, 2.3, -1.02]], outline: [[0, 0], [2.04, 0], [2.04, 1.744], [0, 2.151]], openings: [] },
  right: { on: [[1.22, 0.05, 1.02], [1.22, 0.05, -1.02], [1.22, 2.3, 1.02]], outline: [[0, 0], [2.04, 0], [2.04, 2.151], [0, 1.744]], openings: [[[0.67, 0.995], [1.37, 1.497]]] },
  back: { on: [[-1.2, 0.05, 1.02], [1.2, 0.05, 1.02], [-1.2, 1.9, 1.02]], outline: rect(0, 0, 2.4, 1.744), openings: [] },
  // Its foot is the low edge behind. 2.269 m level are 2.314 along the slope.
  roof: { on: [[-1.35, 1.7984, 1.133], [1.35, 1.7984, 1.133], [-1.35, 2.2522, -1.136]], outline: rect(0, 0, 2.7, 2.314), openings: [] },
};
const shedPieces = () => lay(JSON.stringify({ ...SHED, pieces: Object.fromEntries(Object.entries(SHED.pieces).filter(([name]) => !['door', 'door board', 'door ledge'].includes(name))) })).pieces;
const melted = (pieces) => pieces.flatMap(({ solid }) => solid.flatMap((each) => solidOf(each).faces.flatMap(({ ring }) => ring.slice(2).map((c, i) => [ring[0], ring[i + 1], c]))));

test('the sums of this test: walls, the shed, and what compares them', () => {
  // 11 boards, so 10 slits.
  close(total(wall(HOUSE)), 6.6 - 10 * 0.003 * 3, 1e-9, 'm2 of a wall');
  for (const [outline, holes] of [[HOUSE, HOLES], [HIP, HIGH], [HIP, []]]) {
    const rings = wall(outline, holes.map(asRect));
    checkSide(rings, outline, holes, 1e-6);
    for (const wrong of [() => checkSide(rings, outline, [...holes, [[0.1, 0.1], [0.2, 0.2]]], FOUND), () => checkSide(rings.slice(1), outline, holes, FOUND), () => checkSide(rings.map((ring) => ring.map(([x, y]) => [x + 0.003, y])), outline, holes, FOUND)]) assert.throws(wrong, assert.AssertionError);
  }
  for (const on of [front(3, 2.2), leaning(3, 2.2)]) { const { to, from, out } = frame(on); [1, 2, 0.5].forEach((v, k) => close(from(to([1, 2], 0.5))[k], v, 1e-9, 'there and back')); close(Math.hypot(...out), 1, 1e-9, 'out'); }
  assert.deepEqual(frame(front(3, 2)).out.map((v) => Math.round(v)), [0, 0, -1]);
  // The shed's own boards are a right answer.
  const pieces = shedPieces();
  for (const [name, { on, outline, openings }] of Object.entries(SIDES)) {
    const { from } = frame(on), own = pieces.filter(({ name: called, solid }) => /^(board|roof)/.test(called) && solid.every((each) => solidOf(each).points.every((p) => { const z = from(p)[2]; return z < 1e-4 && z > -0.0251; })));
    assert.ok(own.length > 6, name);
    checkSide(own.map(({ solid }) => round(solidOf(solid[0]).points.map(from).map(([x, y]) => [x, y]))), outline, openings, 0.005);
  }
});

test('a wall with a door and a window is read from a loose heap, upright or leaning', () => {
  const rings = wall(HOUSE, HOLES.map(asRect));
  for (const place of [front, leaning]) for (const way of [{}, { way: 'up' }]) {
    // Both skins, and a far wall behind the door and half of the window. Behind the rest is the sky.
    const on = place(3, 2.2), model = [...sheet(rings, on), ...sheet(rings, on, -THICK), ...sheet([rect(-1, -1, 2.2, 3)], on, -2)], { pieces, rings: found } = read(model, on, way);
    checkSide(found, HOUSE, HOLES, FOUND);
    assert.equal(pieces.length, laid({ on, outline: HOUSE, openings: HOLES, wide: 0.25, gap: 0, ...way }).pieces.length, 'as many as when it is told');
  }
});

test('a gable is read, one skin with open edges whose faces don\'t meet', () => {
  for (const place of [front, leaning]) { const on = place(2.4, 2.3), apart = sheet(wall(HIP, HIGH.map(asRect)), on).map((t) => { const middle = [0, 1, 2].map((k) => (t[0][k] + t[1][k] + t[2][k]) / 3); return t.map((p) => p.map((v, k) => v + (middle[k] - v) * 1e-4)); }); checkSide(read(apart, on).rings, HIP, HIGH, FOUND); } });

test('what counts as wall and as an opening', () => {
  const on = front(3, 2.2), whole = wall(HOUSE), small = [[1.5, 1.05], [1.58, 1.13]];
  // 2.5 cm is a gap between boards, 8 cm is a hole.
  checkSide(read(sheet(wall(HOUSE, [rect(0.5, 0.5, 0.525, 1.3)]), on), on).rings, HOUSE, [], FOUND);
  checkSide(read(sheet(wall(HOUSE, [asRect(small)]), on), on).rings, HOUSE, [small], FOUND);
  // 1.5 cm before and behind the side.
  for (const z of [0.015, -0.015]) checkSide(read(sheet(whole, on, z), on).rings, HOUSE, [], FOUND);
  // Only between both ends of the foot and up to the height.
  const part = side([0.5, 0.5, -2], [-1, 0, 0], [0, 1, 0], 2, 1.5);
  checkSide(read(sheet(whole, on), part).rings, rect(0, 0, 2, 1.5), [], FOUND);
  // A shut door, flush, with 3 mm round it.
  const [[x, y], [X, Y]] = HOLES[0], shut = [...wall(HOUSE, HOLES.map(asRect)), rect(x + 0.003, y, X - 0.003, Y - 0.003)];
  checkSide(read(sheet(shut, on), on).rings, HOUSE, HOLES.slice(1), FOUND);
  // A corner of 10 by 16 cm in an opening of 1 by 0.8 m: 98 of 100 are open.
  checkSide(read([...sheet(wall(HOUSE, [rect(1, 0.7, 2, 1.5)]), on), ...sheet([rect(1, 0.7, 1.1, 0.86)], on)], on).rings, HOUSE, [[[1, 0.7], [2, 1.5]]], 0.01);
});

test('the shed melted and read back, side by side', () => {
  const model = melted(shedPieces());
  for (const { on, outline, openings } of Object.values(SIDES)) checkSide(read(model, on, { gap: 0.003 }).rings, outline, openings, 0.03);
});

test('the shed still holds with boards told for its back', () => {
  const file = structuredClone(SHED), old = build(JSON.stringify(SHED)), on = [[-1.2, 0.05025, 1.02], [1.2, 0.05025, 1.02], [-1.2, 1.79375, 1.02]];
  file.pieces['board back'] = { boards: { on, outline: rect(0, 0, 2.4, 1.7435), wide: 0.25, gap: 0.003 }, thick: THICK, of: 'pine', look: 'spar' };
  const made = build(JSON.stringify(file)); assert.deepEqual(made.pieces.map(({ name }) => name), old.pieces.map(({ name }) => name)); close(made.mass, old.mass, 0.1, 'kg');
});

/** Two battens that bear a wall of 1.2 by 1 m, whose inner side is z = 0. */
const BATTENS = { batten: { stick: [[0.5, 0.02, 0.025], [0.5, 0.98, 0.025]], wide: 0.08, thick: 0.05, mirror: 'x', of: 'oak', look: 'spar' } };
test('a `.glb` beside the text is read, and the cooker tells of its openings', async (t) => {
  const from = folder(t), path = join(from, 'try.build.json'), on = side([0.6, 0, -THICK], [-1, 0, 0], [0, 1, 0], 1.2, 1), outline = rect(0, 0, 1.2, 1), window = [[0.4, 0.43], [0.8, 0.72]];
  const strips = [[0.1, 0.2], [0.315, 0.23], [0.79, 0.14], [0.93, 0.14]].map(([y, wide], i) => [`plain${'abcd'[i]}`, { stick: [[-0.6, y, -0.01], [0.6, y, -0.01]], wide: THICK, thick: wide, of: 'pine', look: 'spar' }]);
  const beside = { stick: [[0.2, 0.575, -0.01], [0.6, 0.575, -0.01]], wide: THICK, thick: 0.29, mirror: 'x', of: 'pine', look: 'spar' };
  // The same out of sticks holds, so nothing but the boards can be to blame.
  build(JSON.stringify({ name: 'try', stands: 'loose', pieces: { ...Object.fromEntries(strips), beside, ...BATTENS } }));
  const document = new Document(), buffer = document.createBuffer(), list = heap(sheet(wall(outline, [asRect(window)]), on));
  const mesh = document.createMesh().addPrimitive(document.createPrimitive().setAttribute('POSITION', document.createAccessor().setType('VEC3').setArray(new Float32Array(list.flat(2))).setBuffer(buffer)));
  document.createScene().addChild(document.createNode('wall').setMesh(mesh));
  await new NodeIO().write(join(from, MODEL), document); writeFileSync(path, text(reading(on, { wide: 0.2 }), BATTENS)); const made = await cookPieces(path, folder(t));
  checkSide(ringsOf(made.pieces.filter(({ entry }) => entry === 'wall'), on), outline, [window], FOUND);
  assert.ok(made.said.some((line) => line.includes('wall') && /opening/.test(line)), made.said.join('\n'));
});

test('each refusal', () => {
  const on = front(2, 1.5), outline = rect(0, 0, 2, 1.5), told = { on, outline, wide: 0.25, gap: 0.003 }, no = (more, words, models) => refused(() => lay(text({ ...told, ...more }), models), 'wall', words);
  const window = [[0.5, 0.5], [1, 1]], whole = sheet([outline], on), model = (list) => ({ [MODEL]: heap(list) }), melt = { outline: undefined, model: MODEL };
  no({ on: [on[0], on[0], on[2]] }, /length/); no({ on: [on[0], on[1], [0.3, 0.5, -2]] }, /length/);
  no({ outline: [[0, 0], [2, 0], [1, 0.5], [0, 1.5]] }, /outline/); no({ outline: outline.toReversed() }, /outline/);
  no({ openings: [window, [[0.8, 0.8], [1.4, 1.2]]] }, /openings/); no({ openings: [[[1.5, 0.5], [2.2, 1]]] }, /openings/);
  // Inside the rectangle round the gable, but not under it.
  no({ on: front(2, 1.5), outline: GABLE, openings: [[[0.1, 0.8], [0.5, 1.2]]] }, /openings/);
  no({ outline: undefined }, /outline|model/); no({ model: MODEL }, /outline|model/, model(whole));
  for (const models of [undefined, {}, { 'other.glb': whole }]) no(melt, /there is no model/, models);
  // Nothing at all, and a wall 2.5 cm behind the side.
  for (const list of [[], sheet([outline], on, -0.025)]) no(melt, /no wall/, model(list));
  // Half of its rectangle is open.
  no(melt, /not square/, model(sheet(wall(outline, [[[0.5, 0.3], [1.3, 0.3], [0.5, 1.1]]]), on)));
  for (const gap of [-0.001, 0.006]) no({ gap }, /gap/);
  for (const gap of [0, 0.005]) assert.equal(laid({ ...told, gap }).pieces.length, 6);
  // 3 cm below the window, then 5.
  no({ openings: [[[0.5, 0.03], [1, 1]]] }, /too narrow/); no({ wide: 0.03 }, /too narrow/);
  assert.equal(laid({ ...told, openings: [[[0.5, 0.05], [1, 1.05]]] }).pieces.length, 1 + 4 * 2 + 2);
});
