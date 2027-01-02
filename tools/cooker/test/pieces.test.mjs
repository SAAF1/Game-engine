// Models made of pieces. Written before the code: the answers come from the README and the plan, worked out by hand.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { build, lay } from '../src/pieces.mjs';
import { CookError } from '../src/read.mjs';
import { folder } from './helpers.mjs';

const repo = (path) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
const SOURCE = repo('tools/cooker/wall.build.json'), COMMITTED = repo('crates/eng-assets/tests/wall.pieces.ron');
/** Metres. Room for rounding in the file. */
const NEAR = 2e-4;

const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
/** These test pieces float in the air, so only laid. */
const made = (pieces) => lay(file(pieces)).pieces;
const names = (pieces) => pieces.map((p) => p.name);
const near = (a, b, room = NEAR) => a.every((v, i) => Math.abs(v - b[i]) <= room);

/** All corners of one solid, in model space. */
function corners({ box, hull }) {
  if (hull) return hull;
  const [x, y, z, w] = box.turn;
  assert.ok(Math.abs(Math.hypot(x, y, z, w) - 1) < 1e-4, `turn ${box.turn}`);
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  return [0, 1, 2, 3, 4, 5, 6, 7].map((n) => {
    const p = box.half.map((h, i) => (n >> i & 1 ? h : -h)), t = cross([x, y, z], p).map((v) => 2 * v), u = cross([x, y, z], t);
    return p.map((v, i) => box.at[i] + v + w * t[i] + u[i]);
  });
}
function sameCorners(solid, expected) {
  const found = corners(solid);
  assert.equal(found.length, expected.length);
  for (const e of expected) assert.ok(found.some((f) => near(f, e)), `no corner at ${e}, only ${JSON.stringify(found)}`);
}
function extents(solid) {
  const all = corners(solid), on = (pick) => [0, 1, 2].map((i) => pick(...all.map((c) => c[i])));
  return { low: on(Math.min), high: on(Math.max) };
}
const boxCorners = ([x, y, z], [X, Y, Z]) => [x, X].flatMap((a) => [y, Y].flatMap((b) => [z, Z].map((c) => [a, b, c])));
const middle = (piece) => { const { low, high } = extents(piece.solid[0]); return low.map((v, i) => (v + high[i]) / 2); };
/** Grain has no front and back. */
const sameGrain = (grain, e) => assert.ok(near(grain, e) || near(grain, e.map((v) => -v)), `grain ${grain}, not ${e}`);

test('a stick is one box: wide across it, thick the other way, grain along it', () => {
  const one = (stick) => {
    const [piece, ...rest] = made({ plank: { stick, wide: 0.4, thick: 0.1, of: 'oak', look: 'deck' } });
    assert.equal(rest.length, 0);
    assert.equal(piece.solid.length, 1);
    assert.ok(piece.solid[0].box);
    assert.deepEqual([piece.name, piece.of, piece.look], ['plank', 'oak', 'deck']);
    return piece;
  };
  const along = one([[1, 2, 3], [1, 2, 5]]);
  sameCorners(along.solid[0], boxCorners([0.8, 1.95, 3], [1.2, 2.05, 5]));
  sameGrain(along.grain, [0, 0, 1]);
  const across = one([[3, 2, 3], [1, 2, 3]]);
  sameCorners(across.solid[0], boxCorners([1, 1.95, 2.8], [3, 2.05, 3.2]));
  sameGrain(across.grain, [1, 0, 0]);
  const upright = one([[1, 0, 3], [1, 2, 3]]);
  sameCorners(upright.solid[0], boxCorners([0.8, 0, 2.95], [1.2, 2, 3.05]));
  sameGrain(upright.grain, [0, 1, 0]);
  // Rises 3 on 4. Half the thickness, 0.05, goes square to it: 0.04 up and 0.03 back.
  const sloping = one([[0, 0, 0], [0, 3, 4]]);
  sameCorners(sloping.solid[0], [-0.2, 0.2].flatMap((x) => [[x, 0.04, -0.03], [x, -0.04, 0.03], [x, 3.04, 3.97], [x, 2.96, 4.03]]));
  sameGrain(sloping.grain, [0, 0.6, 0.8]);
});

test('a block is one hull, its outline seen against `along`, in either order', () => {
  const outline = [[0, 0], [0.4, 0], [0, 0.3]];
  const block = (more) => made({ wedge: { block: outline, at: [1, 2, 3], thick: 0.2, of: 'stone', look: 'stone', ...more } })[0];
  const ahead = [2.9, 3.1].flatMap((z) => [[1, 2, z], [1.4, 2, z], [1, 2.3, z]]);
  for (const piece of [block(), block({ block: outline.toReversed() }), block({ along: [0, 0, 1] })]) {
    assert.equal(piece.solid.length, 1);
    assert.ok(piece.solid[0].hull);
    sameCorners(piece.solid[0], ahead);
    assert.equal(piece.grain, null);
  }
  // Who looks towards -X has -Z to the right.
  sameCorners(block({ along: [1, 0, 0] }).solid[0], [0.9, 1.1].flatMap((x) => [[x, 2, 3], [x, 2, 2.6], [x, 2.3, 3]]));
});

test('a turned piece has an outline of 16 sides for each stretch', () => {
  const [piece] = made({ mast: { turned: [[0, 0.5], [2, 0.5], [3, 0.2]], at: [1, 2, 3], along: [1, 0, 0], of: 'pine', look: 'spar' } });
  assert.equal(piece.solid.length, 2);
  for (const [i, ends] of [[[1, 0.5], [3, 0.5]], [[3, 0.5], [4, 0.2]]].entries()) {
    assert.equal(piece.solid[i].hull.length, 32);
    for (const [x, radius] of ends) {
      const ring = piece.solid[i].hull.filter((p) => Math.abs(p[0] - x) < NEAR);
      assert.equal(ring.length, 16);
      // Corners on the circle, or sides on it: 2% apart.
      for (const [, y, z] of ring) assert.ok(Math.abs(Math.hypot(y - 2, z - 3) / radius - 1) < 0.021, `${y}, ${z}`);
    }
  }
  assert.equal(piece.grain, null);
});

/** What the simulation gets for a stretch as thick at both ends. */
function sameRound({ round }, at, along, half, radius) {
  assert.ok(round, 'not round');
  assert.ok(near(round.at, at), `middle ${round.at}, not ${at}`);
  assert.ok(near(round.along, along), `along ${round.along}, not ${along}`);
  assert.ok(near([round.half, round.radius], [half, radius]), `half ${round.half}, radius ${round.radius}`);
}

test('a stretch as thick at both ends is round, one that gets thinner is not', () => {
  // `along` is 5 long here, and counts as [0.6, 0.8, 0].
  const mast = { turned: [[1, 0.5], [3, 0.5], [4, 0.2]], at: [1, 2, 3], along: [3, 4, 0], of: 'pine', look: 'spar' };
  const [one] = made({ mast });
  assert.equal(one.solid.length, 2);
  // Its middle is 2 m along.
  sameRound(one.solid[0], [2.2, 3.6, 3], [0.6, 0.8, 0], 1, 0.5);
  assert.ok(!one.solid[1].round);

  const all = made({ mast: { ...mast, row: { count: 2, step: [0, 0, 1.5] }, mirror: 'x' } });
  assert.equal(all.length, 4);
  for (const [i, [side, z]] of [[1, 3], [1, 4.5], [-1, 3], [-1, 4.5]].entries()) {
    sameRound(all[i].solid[0], [side * 2.2, 3.6, z], [side * 0.6, 0.8, 0], 1, 0.5);
    assert.equal(all[i].solid[0].hull.length, 32);
    assert.ok(!all[i].solid[1].round, all[i].name);
  }
});

test('the text has a cylinder for what is round, turned from up to `along`', () => {
  const number = '(-?[\\d.]+(?:e-?\\d+)?)', list = (n) => `\\(${Array(n).fill(number).join(', ')}\\)`;
  const CYLINDER = new RegExp(`\\(\\(position: ${list(3)}, rotation: ${list(4)}\\), Cylinder\\(half_height: ${number}, radius: ${number}\\)\\)`, 'g');
  // From 1 to 2 m along, so the middle is 1.5 m along from [1, 2, 3].
  for (const [along, unit, at] of [
    [[0, 1, 0], [0, 1, 0], [1, 3.5, 3]], [[0, -1, 0], [0, -1, 0], [1, 0.5, 3]], [[1, 0, 0], [1, 0, 0], [2.5, 2, 3]],
    [[2, -1, 2], [2 / 3, -1 / 3, 2 / 3], [2, 1.5, 4]],
  ]) {
    const { text } = build(file({ mast: { turned: [[1, 0.2], [2, 0.2], [3, 0.1]], at: [1, 2, 3], along, of: 'pine', look: 'spar' } }, { stands: 'loose' }));
    const found = [...text.matchAll(CYLINDER)].map((m) => m.slice(1).map(Number));
    assert.equal(found.length, 1, text);
    // The thinner stretch stays a hull.
    assert.equal([...text.matchAll(/\bHull\(/g)].length, 1, text);
    const [a, b, c, x, y, z, w, half, radius] = found[0];
    assert.ok(near([a, b, c], at), `position ${[a, b, c]}, not ${at}`);
    assert.ok(near([half, radius], [0.5, 0.2]), `half ${half}, radius ${radius}`);
    assert.ok(Math.abs(Math.hypot(x, y, z, w) - 1) < 1e-4, `rotation ${[x, y, z, w]}`);
    // Where that turn brings [0, 1, 0].
    const up = [2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)];
    assert.ok(near(up, unit), `${along}: up goes to ${up}`);
  }
});

test('grain says otherwise', () => {
  const plank = { stick: [[0, 0, 0], [0, 0, 1]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar' };
  sameGrain(made({ plank: { ...plank, grain: [0, 3, 4] } })[0].grain, [0, 0.6, 0.8]);
  assert.equal(made({ plank: { ...plank, grain: null } })[0].grain, null);
  const block = { block: [[0, 0], [1, 0], [0, 1]], at: [0, 0, 0], thick: 0.1, of: 'oak', look: 'spar', grain: [2, 0, 0] };
  sameGrain(made({ block })[0].grain, [1, 0, 0]);
});

test('a row, then all of it again in the mirror; names and order as in the file', () => {
  const pieces = made({
    rib: { stick: [[1, 0, 0], [2, 1, 0]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar', row: { count: 3, step: [0, 0, 0.5] }, mirror: 'x' },
    beam: { stick: [[0, 3, 0], [0, 3, 2]], wide: 0.1, thick: 0.1, of: 'pine', look: 'spar' },
    knee: { block: [[0, 0], [0.4, 0], [0, 0.3]], at: [1, 1, 1], thick: 0.2, of: 'elm', look: 'spar', mirror: 'z' },
    lid: { stick: [[0, 1, 0], [1, 1, 0]], wide: 0.1, thick: 0.1, of: 'pine', look: 'spar', mirror: 'y' },
  });
  assert.deepEqual(names(pieces), ['rib/0', 'rib/1', 'rib/2', 'rib/3', 'rib/4', 'rib/5', 'beam', 'knee/0', 'knee/1', 'lid/0', 'lid/1']);
  const middles = [[1.5, 0.5, 0], [1.5, 0.5, 0.5], [1.5, 0.5, 1], [-1.5, 0.5, 0], [-1.5, 0.5, 0.5], [-1.5, 0.5, 1]];
  for (const [i, e] of middles.entries()) assert.ok(near(middle(pieces[i]), e), `rib/${i} is at ${middle(pieces[i])}`);
  sameGrain(pieces[1].grain, [Math.SQRT1_2, Math.SQRT1_2, 0]);
  sameGrain(pieces[4].grain, [-Math.SQRT1_2, Math.SQRT1_2, 0]);
  sameCorners(pieces[4].solid[0], corners(pieces[1].solid[0]).map(([x, y, z]) => [-x, y, z]));
  sameCorners(pieces[8].solid[0], [-0.9, -1.1].flatMap((z) => [[1, 1, z], [1.4, 1, z], [1, 1.3, z]]));
  assert.ok(near(middle(pieces[10]), [0.5, -1, 0]));
});

test('the text names every piece in order, and nothing it may not say yet', () => {
  const text = file({
    post: { stick: [[0, 0, 0], [0, 1, 0]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar', row: { count: 2, step: [1, 0, 0] } },
    cap: { block: [[0, 0], [1, 0], [0, 1]], at: [0, 1, 0], thick: 0.1, of: 'stone', look: 'stone' },
  });
  const first = build(text), again = build(text);
  assert.equal(first.text, again.text);
  assert.deepEqual([first.name, first.stands], ['try', 'ground']);
  assert.deepEqual([...first.text.matchAll(/\bname:\s*"([^"]*)"/g)].map((m) => m[1]), ['post/0', 'post/1', 'cap']);
  assert.deepEqual([...first.text.matchAll(/\bof:\s*"([^"]*)"/g)].map((m) => m[1]), ['oak', 'oak', 'stone']);
  // Each post on the ground and under the cap.
  assert.equal([...first.text.matchAll(/\btoward:/g)].length, 4);
  assert.doesNotMatch(first.text, /\blook\b/);
});

/** Checks all that every wall promises, and gives its stones course by course. `area(row)`: of the ground it covers. */
function checkWall(pieces, { stone: [length, height], gap, rows, area }) {
  assert.deepEqual(names(pieces), pieces.map((_, i) => `stone/${i}`));
  const stones = pieces.map(({ name, solid, grain }) => {
    assert.equal(solid.length, 1, name);
    assert.ok(solid[0].box, name);
    assert.equal(grain, null, name);
    const e = extents(solid[0]), size = e.high.map((v, i) => v - e.low[i]);
    const volume = 8 * solid[0].box.half.reduce((a, b) => a * b);
    assert.ok(Math.abs(size[0] * size[1] * size[2] / volume - 1) < 1e-3, `${name} isn't square to the wall`);
    return { name, ...e };
  });
  const rowOf = stones.map((s) => Math.round(s.low[1] / (height + gap)));
  for (const [i, s] of stones.entries()) {
    const bottom = rowOf[i] * (height + gap);
    assert.ok(near([s.low[1], s.high[1]], [bottom, bottom + height]), `${s.name} is from ${s.low[1]} to ${s.high[1]}`);
    assert.ok(i === 0 || rowOf[i] >= rowOf[i - 1], `${s.name} comes after a higher one`);
  }
  const courses = Array.from({ length: rows }, (_, row) => stones.filter((_, i) => rowOf[i] === row));
  assert.equal(courses.flat().length, stones.length, 'more courses than `rows`');
  const joints = courses.map((course, row) => {
    const found = [];
    let covered = 0;
    for (const [i, a] of course.entries()) {
      covered += (a.high[0] - a.low[0]) * (a.high[2] - a.low[2]);
      for (const b of course.slice(i + 1)) for (const [axis, other] of [[0, 2], [2, 0]]) {
        const from = Math.max(a.low[other], b.low[other]), to = Math.min(a.high[other], b.high[other]);
        if (to - from < 0.01) continue;
        const left = Math.min(a.high[axis], b.high[axis]), apart = Math.max(a.low[axis], b.low[axis]) - left;
        if (apart > 0.05) continue;
        assert.ok(Math.abs(apart - gap) <= NEAR, `${a.name} and ${b.name} are ${apart} apart`);
        found.push({ axis, at: left + apart / 2, from, to });
        covered += apart * (to - from);
      }
    }
    assert.ok(Math.abs(covered - area(row)) < 1e-3, `course ${row} covers ${covered} m2, not ${area(row)}`);
    return found;
  });
  for (let row = 1; row < rows; row++) {
    for (const a of joints[row]) for (const b of joints[row - 1]) {
      if (a.axis !== b.axis || Math.min(a.to, b.to) - Math.max(a.from, b.from) < 0.01) continue;
      // A quarter, less what lengths may give.
      assert.ok(Math.abs(a.at - b.at) >= 0.23 * length, `joints at ${a.at} in course ${row} and ${b.at} below it`);
    }
  }
  return courses;
}
const wall = (path, thick, courses) => made({ stone: { courses: { path, ...courses }, thick, of: 'stone', look: 'stone' } });
const reach = (stones, axis) => [Math.min(...stones.map((s) => s.low[axis])), Math.max(...stones.map((s) => s.high[axis]))];

test('courses: a straight wall', () => {
  // Four stones of 0.6 and three gaps.
  const at = { rows: 3, stone: [0.6, 0.3], gap: 0.004 };
  const courses = checkWall(wall([[1, 2], [3.412, 2]], 0.3, at), { ...at, area: () => 2.412 * 0.3 });
  for (const course of courses) {
    assert.ok(near([...reach(course, 0), ...reach(course, 2)], [1, 3.412, 1.85, 2.15]));
    for (const s of course) {
      const length = s.high[0] - s.low[0];
      // Lengths give a little.
      assert.ok(length < 1.05 * 0.6 && length > 0.14, `${s.name} is ${length} long`);
    }
  }
});

test('courses: a door, and the stone above it', () => {
  const at = { rows: 4, stone: [0.4, 0.2], gap: 0.004, openings: [{ name: 'door', stretch: 0, from: 1.2, to: 1.8, rows: [0, 2] }] };
  const courses = checkWall(wall([[0, 0], [3.228, 0]], 0.2, at), { ...at, area: (row) => (row < 2 ? 2.628 : 3.228) * 0.2 });
  for (const course of courses.slice(0, 2)) {
    for (const s of course) assert.ok(s.high[0] <= 1.2 + NEAR || s.low[0] >= 1.8 - NEAR, `${s.name} is in the door`);
  }
  assert.equal(courses[2].filter((s) => s.low[0] <= 1.2 - 0.092 && s.high[0] >= 1.8 + 0.092).length, 1);
});

test('courses: round a corner, with a window after it, from either end', () => {
  const corner = { rows: 5, stone: [0.4, 0.2], gap: 0.004 };
  // The middle line turns at [1.9, 0], so the outside of the corner is at [2, -0.1]. Openings count from there, or from
  // [1.9, 1.5] the other way round: the same window.
  const ways = [
    [[[0, 0], [1.9, 0], [1.9, 1.5]], { stretch: 1, from: 0.6, to: 1 }],
    [[[1.9, 1.5], [1.9, 0], [0, 0]], { stretch: 0, from: 0.5, to: 0.9 }],
  ];
  for (const [path, window] of ways) {
    const at = { ...corner, openings: [{ name: 'window', ...window, rows: [1, 3] }] };
    const area = (row) => (2 + 1.4 - (row === 1 || row === 2 ? 0.4 : 0)) * 0.2;
    const courses = checkWall(wall(path, 0.2, at), { ...at, area });
    for (const course of courses) assert.ok(near([...reach(course, 0), ...reach(course, 2)], [0, 2, -0.1, 1.5]));
    for (const s of [...courses[1], ...courses[2]]) {
      assert.ok(s.high[0] < 1.81 || s.high[2] <= 0.6 + NEAR || s.low[2] >= 1 - NEAR, `${s.name} is in the window`);
    }
    assert.equal(courses[3].filter((s) => s.low[2] <= 0.6 - 0.092 && s.high[2] >= 1 + 0.092).length, 1);
    // Where the other stretch ends against the one that runs through.
    const endsAt = courses.map((course) => [course.some((s) => Math.abs(s.high[0] - 1.796) < 1e-3), course.some((s) => Math.abs(s.low[2] - 0.104) < 1e-3)]);
    for (const [row, [x, z]] of endsAt.entries()) {
      assert.notEqual(x, z, `course ${row}: one stretch runs through`);
      if (row) assert.notEqual(x, endsAt[row - 1][0], `courses ${row - 1} and ${row}: the same stretch runs through`);
    }
  }
});

test('the committed wall is what its source gives, also from the command line', (t) => {
  const text = readFileSync(SOURCE, 'utf8'), committed = readFileSync(COMMITTED, 'utf8');
  const first = build(text);
  assert.equal(first.name, 'wall');
  assert.equal(first.text, build(text).text);
  // No stone is missing: every course covers the whole path but for its openings.
  const { courses, thick } = JSON.parse(text).pieces.stone;
  const long = courses.path.slice(1).reduce((sum, [x, z], i) => sum + Math.hypot(x - courses.path[i][0], z - courses.path[i][1]), 0);
  const open = (row) => (courses.openings ?? []).reduce((sum, { from, to, rows: [low, high] }) => sum + (row >= low && row < high ? to - from : 0), 0);
  checkWall(first.pieces, { ...courses, area: (row) => (long - open(row)) * thick });
  assert.equal(first.text, committed, 'cook it again: node tools/cooker/cook.mjs tools/cooker/wall.build.json --out crates/eng-assets/tests');
  const out = folder(t), cook = (input) => spawnSync(process.execPath, [repo('tools/cooker/cook.mjs'), input, '--out', out], { encoding: 'utf8' });
  const run = cook(SOURCE);
  assert.equal(run.status, 0, run.stderr);
  assert.equal(readFileSync(join(out, 'wall.pieces.ron'), 'utf8'), committed);
  const bad = join(out, 'bad.build.json');
  writeFileSync(bad, file({ plank: { stick: [[0, 0, 0], [0, 0, 1]], wide: 0.1, of: 'oak', look: 'spar' } }));
  const refused = cook(bad);
  assert.notEqual(refused.status, 0);
  assert.match(refused.stderr, /plank/);
  assert.ok(!readdirSync(out).includes('try.pieces.ron'));
});

test('each mistake is refused with the name of the piece', () => {
  const plank = { stick: [[0, 0, 0], [0, 0, 1]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar' };
  const slab = { block: [[0, 0], [1, 0], [1, 1], [0, 1]], at: [0, 0, 0], thick: 0.1, of: 'stone', look: 'stone' };
  const mast = { turned: [[0, 0.2], [1, 0.2]], at: [0, 0, 0], along: [0, 1, 0], of: 'pine', look: 'spar' };
  const layers = { path: [[0, 0], [3.228, 0]], rows: 4, stone: [0.4, 0.2], gap: 0.004 };
  const layered = (more) => ({ courses: { ...layers, ...more }, thick: 0.2, of: 'stone', look: 'stone' });
  const opening = (more) => layered({ openings: [{ name: 'window', stretch: 0, from: 1, to: 1.6, rows: [1, 3], ...more }] });
  const without = (piece, word) => Object.fromEntries(Object.entries(piece).filter(([key]) => key !== word));
  // All of these are fine, so what is refused below is refused for its one change.
  made({ plank, slab, mast, fence: opening() });

  const refused = (text, name, words) => assert.throws(() => build(text), (error) => {
    assert.ok(error instanceof CookError, `${name}, ${words}: ${error.stack}`);
    assert.ok(error.message.includes(name), `"${error.message}" doesn't name ${name}`);
    assert.match(error.message, words);
    return true;
  }, `${name}, ${words}: not refused`);
  const mistakes = {
    plank: [
      [{ ...plank, thik: 0.1 }, /thik/],
      [without(plank, 'thick'), /thick/],
      [without(plank, 'of'), /\bof\b|material/],
      [without(plank, 'look'), /look|surface/],
      [without(plank, 'stick'), /stick|shape/],
      [{ ...plank, block: slab.block }, /stick|block|shape/],
      [{ ...plank, wide: -0.1 }, /wide/],
      [{ ...plank, wide: '0.1' }, /wide/],
      [{ ...plank, stick: [[0, 0, 0], [0, 0]] }, /stick|number|point/],
      [{ ...plank, stick: [[0, 0, 0], [0, 0, 1], [0, 1, 2]] }, /bend|bent|straight|two|2|stick/],
      [{ ...plank, mirror: 'w' }, /mirror/],
      [{ ...plank, row: { count: 2.5, step: [1, 0, 0] } }, /row|count/],
      [{ ...plank, row: { count: 2 } }, /row|step/],
      [{ ...plank, trim: true }, /trim/],
      [{ ...plank, moves: { hinge_on: 'post' } }, /moves/],
    ],
    slab: [[{ ...slab, block: [[0, 0], [1, 0], [0.5, 0.5], [1, 1], [0, 1]] }, /dent|outline|block/]],
    mast: [[{ ...mast, turned: [[0, 0.2], [1, 0.2], [0.5, 0.1]] }, /distance|grow|turned/]],
    fence: [
      [layered({ gap: 0.006 }), /gap/],
      [layered({ rows: 0 }), /rows/],
      [layered({ path: [[0, 0], [3, 0], [5, 2]] }), /angle|path|square|slant/],
      [layered({ path: [[0, 0], [3, 0], [3, 3], [0, 3], [0, 0]] }), /ring|clos|path/],
      // A tenth of a metre of wall is left, and half a stone is 0.2.
      [opening({ from: 0.1 }), /window|opening|beside|half/],
      [opening({ to: 3.128 }), /window|opening|beside|half/],
      [opening({ to: 5 }), /window|opening|past|end/],
      [opening({ stretch: 1 }), /window|opening|stretch/],
      [opening({ hight: 1 }), /hight/],
    ],
  };
  for (const [name, list] of Object.entries(mistakes)) for (const [piece, words] of list) refused(file({ [name]: piece }), name, words);
  // `PieceList` refuses both, so the cooker may not write them.
  refused(file({ ground: plank }), 'ground', /ground/);
  refused(file({ plank: { ...plank, row: { count: 2, step: [1, 0, 0] } }, 'plank/1': plank }), 'plank/1', /name|twice|both|called/);
  // No piece is at fault here.
  refused(file({ plank }, { stands: 'floating' }), 'stands', /floating|loose|ground/);
  refused('{ "name": "try",', '', /./);
});
