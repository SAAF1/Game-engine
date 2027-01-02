// Sticks that bend. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bodyOf } from '../src/checks.mjs';
import { build, lay } from '../src/pieces.mjs';
import { dot, refused, sub } from './helpers.mjs';

const OAK = { of: 'oak', look: 'spar' };
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
/** One entry, `plank`, 0.2 wide and 0.05 thick unless told. */
const plank = (stick, more = {}) => ({ plank: { stick, wide: 0.2, thick: 0.05, ...OAK, ...more } });
const pieces = (...of) => lay(file(plank(...of))).pieces;
const one = (...of) => { const all = pieces(...of); assert.equal(all.length, 1); return all[0]; };
const volume = (piece) => bodyOf(piece).volume;
const same = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room * want, `${what}: ${found}, not ${want}`);

const add = (...all) => [0, 1, 2].map((k) => all.reduce((sum, v) => sum + v[k], 0)), times = (v, s) => v.map((c) => c * s);
const unit = (v) => times(v, 1 / Math.hypot(...v)), rad = (degrees) => (degrees * Math.PI) / 180;
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
/** Metres. Room for rounding. */
const NEAR = 1e-6, near = (a, b) => Math.hypot(...sub(a, b)) <= NEAR;
const sameGrain = (grain, way) => assert.ok(Math.abs(dot(grain, unit(way))) > 1 - 1e-9, `grain ${grain}, not ${way}`);

/** Both lists hold the same points, in any order. */
function samePoints(found, wanted, what) {
  assert.equal(found.length, wanted.length, `${what}: ${JSON.stringify(found)}`);
  for (const p of wanted) assert.ok(found.some((q) => near(p, q)), `${what}: no corner at ${p}, only ${JSON.stringify(found)}`);
}
/** The four corners round `p`, half of `wide` along `right` and half of `thick` along `up`. */
const four = (p, right, wide, up, thick) => [-0.5, 0.5].flatMap((a) => [-0.5, 0.5].map((b) => add(p, times(right, a * wide), times(up, b * thick))));
/** The corners of each stretch. A box counts too. */
const corners = (piece) => bodyOf(piece).parts.map((part) => part.points);
/** Those that lie in the flat cut through `p`, square to `n`. */
const inCut = (points, p, n) => points.filter((q) => Math.abs(dot(n, sub(q, p))) <= NEAR);

/** Points from the origin, in the plane of `x` and `y`: each stretch goes `degrees` away from `x`, towards `y`. */
function bent(degrees, long, x = [1, 0, 0], y = [0, 1, 0]) {
  const points = [[0, 0, 0]];
  degrees.forEach((a, i) => points.push(add(points.at(-1), times(x, (long[i] ?? long) * Math.cos(rad(a))), times(y, (long[i] ?? long) * Math.sin(rad(a))))));
  return points;
}
/** Refused with the piece's name and one of these points, by its number from 0 or by its place. */
function refusedAt(act, points, which, words = /./) {
  refused(act, 'plank', words);
  let message;
  try { act(); } catch (error) { message = error.message; }
  const places = [...message.matchAll(/\[([^\]]*,[^\]]*)\]/g)].map((found) => found[1].split(',').map(Number));
  const rest = message.replaceAll(/\[[^\]]*,[^\]]*\]/g, '');
  const told = which.some((i) => places.some((p) => Math.hypot(...sub(p, points[i])) < 2e-3) || new RegExp(`(?<![\\d.])${i}(?![\\d]|\\.\\d)`).test(rest));
  assert.ok(told, `"${message}" doesn't say that it is at point ${which.join(' or ')}`);
}

test('a quarter of a ring has its volume, bent over its thickness or over its width', () => {
  // Stretches with their corners on a circle are a bit shorter than it: by 1 in 1400 for 7.5 degrees each.
  const points = Array.from({ length: 13 }, (_, i) => [2 * Math.cos(rad(7.5 * i)), 1, 2 * Math.sin(rad(7.5 * i))]);
  const upright = points.map(([x, y, z]) => [y, x, z]), straight = 12 * 4 * Math.sin(rad(3.75));
  for (const [path, more] of [[points, {}], [points, { facing: [0, 1, 0] }], [upright, { facing: [1, 0, 0] }], [points, { wide: 0.05, thick: 0.2 }]]) {
    const piece = one(path, more);
    assert.equal(piece.name, 'plank');
    assert.equal(piece.solid.length, 12);
    for (const { hull } of piece.solid) assert.ok(hull, 'not one hull a stretch');
    // What a slanted cut takes from the inside it gives to the outside.
    same(volume(piece), 0.2 * 0.05 * straight, 1e-6, 'm3 of straight stretches');
    same(volume(piece), 0.2 * 0.05 * Math.PI, 1e-3, 'm3 of the ring');
  }
});

test('it ends square at both ends, and is as wide near a bend as elsewhere', () => {
  // 30 degrees up. The cut leans by 15, so along it the thickness is longer by 1 / cos 15.
  const points = bent([0, 30], 1, [0, 0, 1]), [low, high] = corners(one(points)), X = [1, 0, 0];
  const up = [0, Math.cos(rad(30)), -Math.sin(rad(30))], half = [0, Math.cos(rad(15)), -Math.sin(rad(15))];
  const start = four(points[0], X, 0.2, [0, 1, 0], 0.05), bend = four(points[1], X, 0.2, half, 0.05 / Math.cos(rad(15))), end = four(points[2], X, 0.2, up, 0.05);
  samePoints(low, [...start, ...bend], 'first stretch');
  samePoints(high, [...bend, ...end], 'second stretch');
  // The README's own: its ends lie square to the first and the last stretch.
  const path = [[0, 0, 0], [0.1, 0, 1], [0.3, 0.1, 2]], piece = one(path, { wide: [0.15, 0.18, 0.12], thick: 0.02, facing: [0, 1, 0] });
  assert.equal(piece.solid.length, 2);
  for (const [i, at, wide] of [[0, 0, 0.15], [1, 2, 0.12]]) {
    const along = unit(sub(path[i + 1], path[i])), face = unit(sub([0, 1, 0], times(along, along[1])));
    samePoints(inCut(corners(piece)[i], path[at], along), four(path[at], cross(face, along), wide, face, 0.02), `end at ${path[at]}`);
  }
});

test('two stretches share their cut, half-way between their ways: no gap and no overlap', () => {
  const path = [[0, 1, 0], [0.1, 1, 0.5], [0.3, 1.1, 1], [0.35, 1.3, 1.5], [0.2, 1.4, 2]];
  const facing = [[0, 1, 0], [0.1, 1, 0], [0.3, 1, 0], [0.4, 1, 0], [0.5, 1, 0]];
  for (const more of [{}, { wide: [0.2, 0.25, 0.3, 0.2, 0.1], thick: [0.05, 0.04, 0.03, 0.05, 0.06], facing }]) {
    const all = corners(one(path, more)), ways = path.slice(1).map((p, i) => unit(sub(p, path[i])));
    assert.equal(all.length, 4);
    for (let i = 1; i < 4; i++) {
      const cut = unit(add(ways[i - 1], ways[i])), off = (p) => dot(cut, sub(p, path[i]));
      assert.ok(all[i - 1].every((p) => off(p) <= NEAR), `stretch ${i - 1} reaches over point ${i}`);
      assert.ok(all[i].every((p) => off(p) >= -NEAR), `stretch ${i} begins before point ${i}`);
      const before = inCut(all[i - 1], path[i], cut);
      assert.equal(before.length, 4);
      samePoints(inCut(all[i], path[i], cut), before, `cut at point ${i}`);
    }
  }
});

test('`wide` and `thick` may have a number for each point, and change evenly in between', () => {
  const path = [[0, 1, 0], [0, 1, 1], [0, 1, 3]], wide = [0.2, 0.4, 0.1], thick = [0.1, 0.06, 0.08];
  const piece = one(path, { wide, thick }), X = [1, 0, 0], Y = [0, 1, 0];
  corners(piece).forEach((points, i) => samePoints(points, [i, i + 1].flatMap((k) => four(path[k], X, wide[k], Y, thick[k])), `stretch ${i}`));
  // Even change of both: a sixth of both ends and four times the middle.
  const part = (i, long) => (long / 6) * (wide[i] * thick[i] + wide[i + 1] * thick[i + 1] + (wide[i] + wide[i + 1]) * (thick[i] + thick[i + 1]));
  same(volume(piece), part(0, 1) + part(1, 2), 1e-6, 'm3');
  same(volume(one(path, { wide })), 0.05 * (0.3 + 0.25 * 2), 1e-6, 'm3 with one thickness');
  for (const key of ['wide', 'thick']) {
    refused(() => pieces(path, { [key]: [0.1, 0.1] }), 'plank', new RegExp(key));
    refused(() => pieces(path, { [key]: [0.1, 0, 0.1] }), 'plank', new RegExp(key));
  }
});

test('without `facing` the rule of the straight stick holds: wide lies level', () => {
  for (const path of [bent([0, 20, 50], 1, [0, 0, 1]), bent([0, 20, 40], 1, [1, 0, 0], [0, 0, 1])]) {
    const [first] = path, all = corners(one(path)).flat();
    const along = unit(sub(path[1], first)), up = [0, 1, 0];
    samePoints(inCut(all, first, along), four(first, cross(up, along), 0.2, up, 0.05), 'start');
    const last = unit(sub(path[3], path[2])), right = unit(cross(up, last));
    samePoints(inCut(all, path[3], last), four(path[3], right, 0.2, cross(last, right), 0.05), 'end');
  }
  // Upright all the way: wide along X and thick along Z.
  const post = [[1, 0, 2], [1, 1, 2], [1, 2, 2]];
  corners(one(post)).forEach((points, i) => samePoints(points, [i, i + 1].flatMap((k) => four(post[k], [1, 0, 0], 0.2, [0, 0, 1], 0.05)), `upright, stretch ${i}`));
});

test('`facing` turns the thickness, one way for all or one for each point, and is made square', () => {
  const path = [[0, 1, 0], [0, 1, 1], [0, 1, 2]], turned = (a) => [[Math.cos(rad(a)), -Math.sin(rad(a)), 0], [Math.sin(rad(a)), Math.cos(rad(a)), 0]];
  const check = (facing, angles) => corners(one(path, { facing })).forEach((points, i) => samePoints(points, [i, i + 1].flatMap((k) => { const [right, up] = turned(angles[k]); return four(path[k], right, 0.2, up, 0.05); }), `facing ${JSON.stringify(facing)}, stretch ${i}`));
  check([1, 0, 0], [90, 90, 90]);
  check([1, 1, 0], [45, 45, 45]);
  check([0, 1, 1], [0, 0, 0]);
  check([0, 30, 60].map((a) => turned(a)[1]), [0, 30, 60]);
  check([[0, 1, 0.7], [0, 3, 0], [1, 2, -1]], [0, 0, Math.atan(0.5) / rad(1)]);
  refused(() => pieces(path, { facing: [[0, 1, 0], [0, 1, 0]] }), 'plank', /facing/);
});

test('a straight stick may have `facing` too', () => {
  const r = Math.SQRT1_2, [from, to] = [[1, 2, 3], [1, 2, 5]];
  for (const [facing, right, up] of [[[0, 1, 0], [1, 0, 0], [0, 1, 0]], [[1, 0, 0], [0, 1, 0], [1, 0, 0]], [[2, 2, 1], [r, -r, 0], [r, r, 0]]]) {
    const piece = one([from, to], { facing });
    samePoints(corners(piece).flat(), [from, to].flatMap((p) => four(p, right, 0.2, up, 0.05)), `facing ${facing}`);
    sameGrain(piece.grain, [0, 0, 1]);
  }
  refused(() => pieces([from, to], { facing: [0, 0, 1] }), 'plank', /facing/);
});

test('the grain runs from the first point to the last, unless told', () => {
  const path = [[0, 0, 0], [0.1, 0, 1], [0.3, 0.1, 2]];
  sameGrain(one(path).grain, [0.3, 0.1, 2]);
  sameGrain(one(path, { grain: [0, 2, 0] }).grain, [0, 1, 0]);
  assert.equal(one(path, { grain: null }).grain, null);
});

test('a point may turn by 45 degrees, no more', () => {
  for (const [x, y] of [[[1, 0, 0], [0, 0, 1]], [[0, 0, 1], [0, 1, 0]]]) {
    assert.equal(one(bent([0, 0, 44.9], 1, x, y)).solid.length, 3);
    const points = bent([0, 0, 45.1], 1, x, y);
    refusedAt(() => pieces(points), points, [2]);
  }
});

test('a stretch may leave the way from end to end by 60 degrees, no more', () => {
  // The last stretch is short, but turns that way a little too. So its angle is found step by step.
  const path = (by) => {
    let last = by, points;
    for (let i = 0; i < 60; i++) {
      points = bent([0, 35, last], [4, 1, 0.5], [1, 0, 0], [0, 0, 1]);
      last = by + Math.atan2(points[3][2], points[3][0]) / rad(1);
    }
    return points;
  };
  assert.equal(one(path(59.9)).solid.length, 3);
  const points = path(60.1);
  refusedAt(() => pieces(points), points, [2, 3]);
});

test('a bend whose inside folds over itself is refused', () => {
  // Two bends of 20 degrees: each takes half the width, 0.5, times tan 10 from the inside of the stretch between them.
  const gone = 2 * 0.5 * Math.tan(rad(10)), path = (long, last = 40) => bent([0, 20, last], [1, long, 1], [1, 0, 0], [0, 0, 1]);
  assert.equal(one(path(gone * 1.01), { wide: 1 }).solid.length, 3);
  const points = path(gone * 0.99);
  refusedAt(() => pieces(points, { wide: 1 }), points, [1, 2]);
  // Thick that way instead of wide, and thin enough.
  refusedAt(() => pieces(points, { thick: 1, facing: [0, 0, 1] }), points, [1, 2]);
  one(points, { wide: 0.9 });
  // There and back again shortens no side.
  one(path(gone / 2, 0), { wide: 1 });
});

test('a `facing` within 5 degrees of the middle line is refused', () => {
  const path = [[0, 1, 0], [0, 1, 1], [0, 1, 2], [0, 1, 3]], off = (a) => [0, Math.sin(rad(a)), Math.cos(rad(a))];
  const facing = (a) => [[0, 1, 0], [0, 1, 0], off(a), [0, 1, 0]];
  for (const a of [5.1, 174.9]) assert.equal(one(path, { facing: facing(a) }).solid.length, 3);
  for (const a of [4.9, 0, 175.1]) refusedAt(() => pieces(path, { facing: facing(a) }), path, [2], /facing/);
});

test('a stick may twist by 45 degrees from one point to the next, no more', () => {
  const path = [[0, 1, 0], [0, 1, 1], [0, 1, 2], [0, 1, 3]], at = (a) => [Math.sin(rad(a)), Math.cos(rad(a)), 0];
  one(path, { facing: [0, 0, 44.9, 89.8].map(at) });
  refusedAt(() => pieces(path, { facing: [0, 0, 45.1, 45.1].map(at) }), path, [1, 2]);
  // Upright, then over to +X: wide lies along X below and along Z above.
  const bow = bent([0, 0, 30, 30], 1, [0, 1, 0], [1, 0, 0]);
  refused(() => pieces(bow), 'plank', /facing|twist/);
  assert.equal(one(bow, { facing: [0, 0, 1] }).solid.length, 4);
});

test('a row goes on by steps, and the mirror turns all of it over', () => {
  const path = [[0.5, 0, 0], [0.6, 0, 1], [0.8, 0.1, 2]], [first] = pieces(path), all = pieces(path, { row: { count: 2, step: [1, 0, 0] }, mirror: 'x' });
  assert.deepEqual(all.map((p) => p.name), ['plank/0', 'plank/1', 'plank/2', 'plank/3']);
  const there = [(p) => p, ([x, y, z]) => [x + 1, y, z], ([x, y, z]) => [-x, y, z], ([x, y, z]) => [-x - 1, y, z]];
  all.forEach((piece, i) => {
    assert.equal(piece.solid.length, 2);
    corners(piece).forEach((points, k) => samePoints(points, corners(first)[k].map(there[i]), `${piece.name}, stretch ${k}`));
    sameGrain(piece.grain, [i < 2 ? 0.3 : -0.3, 0.1, 2]);
  });
});

test('the whole `build` nails a bent plank to the beams under it', () => {
  // Bent sideways only, so it lies flat on both beams.
  const path = bent([0, 10, 20], 1, [0, 0, 1], [1, 0, 0]).map(([x, , z]) => [x, 0.225, z]);
  const beam = (z) => ({ stick: [[-0.5, 0.1, z], [1, 0.1, z]], wide: 0.1, thick: 0.2, ...OAK });
  const made = build(file({ ...plank(path), near: beam(0.5), far: beam(2.2) })), on = made.fastenings.filter((f) => f.a === 'plank');
  assert.deepEqual(on.map((f) => [f.b, f.by]).sort(), [['far', 'iron nail'], ['near', 'iron nail']]);
  // 0.2 by 0.1 on the first, which lies square to it.
  same(on.find((f) => f.b === 'near').area, 0.02, 1e-3, 'm2 on the first beam');
});
