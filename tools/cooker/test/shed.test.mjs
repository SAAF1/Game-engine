// The shed: what it must be, measured from the pieces that the cooker gives. Written before tools/cooker/shed.build.json.
//
// These tests go by the first word of a piece's name, so `board`, `board left` and `board left/3` are all a `board`:
//   post    the four corner posts, and nothing else. Other uprights are called otherwise, such as `stud` or `jamb`
//   rail    what lies level and ties the frame together
//   board   what shuts the walls
//   rafter  what bears the roof
//   roof    the boards of the roof, and a cap on its ridge if there is one
//   door    the wing. The entry `door` is a single piece and the one that `moves`; its others are `door board` and so on
// Further names are free. sandboxes/land/tests/shed.rs reads what the cooker writes, and takes out each `post` in turn.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cookPieces } from '../src/cook.mjs';
import { build } from '../src/pieces.mjs';
import { met, shared, solidOf, volumeOf } from '../src/solids.mjs';
import { folder } from './helpers.mjs';

const SOURCE = fileURLToPath(new URL('../shed.build.json', import.meta.url)), repo = (path) => new URL(`../../../${path}`, import.meta.url);
const FIXTURES = repo('sandboxes/land/tests/shed/');
/** Between two lines that look for holes, and what counts as shut: a gap of 5 mm, half of it from each side. Metres. */
const GRID = 0.025, SHUT = 0.00251;
const UP = [0, 1, 0], DOWN = [0, -1, 0];

let made;
/** The shed, each piece with its group and its solids where they are in the model. */
function shed() {
  if (made) return made;
  const text = readFileSync(SOURCE, 'utf8'), model = build(text);
  const pieces = model.pieces.map((piece) => ({ name: piece.name, of: piece.of, group: piece.name.match(/^[a-z]+/i)[0], solids: piece.solid.map(solidOf) }));
  const wing = new Set(model.objects.slice(1).flatMap((object) => object.pieces.map(({ name }) => name)));
  made = { text, model, pieces, wing: pieces.filter(({ name }) => wing.has(name)), stays: pieces.filter(({ name }) => !wing.has(name)) };
  return made;
}
const group = (...names) => shed().pieces.filter((piece) => names.includes(piece.group));
const solidsOf = (pieces) => pieces.flatMap(({ solids }) => solids);
function reach(pieces) {
  const all = solidsOf(pieces), on = (pick, side) => [0, 1, 2].map((k) => pick(...all.map((solid) => solid[side][k])));
  const low = on(Math.min, 'low'), high = on(Math.max, 'high');
  return { low, high, size: high.map((v, k) => v - low[k]) };
}
const within = (value, [least, most], what) => assert.ok(value >= least && value <= most, `${what}: ${value}, not ${least} to ${most}`);
/** How far a line goes until it meets one of them, or null. */
const far = (solids, from, way, more = 0) => solids.reduce((best, solid) => { const at = met(solid, from, way, more); return at !== null && (best === null || at < best) ? at : best; }, null);
const steps = (from, to, by) => Array.from({ length: Math.max(1, Math.round((to - from) / by)) }, (_, i) => from + (i + 0.5) * by);

/** The holes in the walls: lines from the middle of the shed, square to each wall, that meet none of `pieces`. */
function holes(pieces) {
  const { low, high } = reach(group('post')), middle = low.map((v, k) => (v + high[k]) / 2), roof = solidsOf(group('roof')), solids = solidsOf(pieces);
  const top = reach(group('roof')).high[1], found = [];
  for (const [across, out] of [[0, 2], [2, 0]]) for (const side of [-1, 1]) {
    const way = [0, 0, 0], open = new Map();
    way[out] = side;
    steps(low[across], high[across], GRID).forEach((u, i) => steps(0.1, top, GRID).forEach((y, j) => {
      const from = [0, y, 0];
      [from[across], from[out]] = [u, middle[out]];
      // Above the roof there is no wall.
      if (far(roof, from, UP) && far(solids, from, way, SHUT) === null) open.set(`${i} ${j}`, [i, j, u, y]);
    }));
    while (open.size) {
      const [[key, first]] = open, cells = [first];
      open.delete(key);
      for (const [i, j] of cells) for (const next of [`${i + 1} ${j}`, `${i - 1} ${j}`, `${i} ${j + 1}`, `${i} ${j - 1}`]) if (open.has(next)) { cells.push(open.get(next)); open.delete(next); }
      const ends = (k) => [Math.min(...cells.map((cell) => cell[k])) - GRID / 2, Math.max(...cells.map((cell) => cell[k])) + GRID / 2];
      const [u, y] = [ends(2), ends(3)], wide = u[1] - u[0], tall = y[1] - y[0];
      found.push({ across, out, side, u, y, wide, tall, full: (cells.length * GRID * GRID) / (wide * tall), cells });
    }
  }
  return found;
}
const told = ({ out, side, u, y }) => `${side < 0 ? '-' : '+'}${'xyz'[out]} side, ${u.map((v) => v.toFixed(2)).join(' to ')}, ${y.map((v) => v.toFixed(2)).join(' to ')} m high`;
/** The two that must be there once the wing is out: where the door is, and the window. */
function openings() {
  const { size, low, high } = reach(shed().wing), out = size[0] < size[2] ? 0 : 2, across = 2 - out, all = holes(shed().stays);
  const middle = (low[across] + high[across]) / 2, side = Math.sign(low[out] + high[out] - reach(group('post')).low[out] - reach(group('post')).high[out]);
  const door = all.filter((hole) => hole.out === out && hole.side === side && hole.u[0] < middle && hole.u[1] > middle && hole.y[0] < 1 && hole.y[1] > 1);
  assert.equal(door.length, 1, 'there is a way in where the door is');
  return { door: door[0], others: all.filter((hole) => hole !== door[0]) };
}

test('40 to 90 pieces of wood, and how many of which', () => {
  const { pieces } = shed(), ranges = { post: [4, 4], rail: [2, 24], board: [12, 64], rafter: [3, 12], roof: [4, 30], door: [1, 12] };
  within(pieces.length, [40, 90], 'pieces');
  for (const [name, range] of Object.entries(ranges)) within(group(name).length, range, name);
  for (const { name, of } of pieces) assert.ok(['oak', 'pine', 'elm'].includes(of), `${name} is of ${of}`);
});

test('as large as a small shed, and one can stand in it', () => {
  const walls = reach(group('post', 'board')).size, all = reach(shed().pieces), { low, high } = reach(group('post'));
  for (const k of [0, 2]) { within(walls[k], [1.4, 3.6], `walls along ${'xyz'[k]}`); within(all.size[k], [1.6, 4.6], `all of it along ${'xyz'[k]}`); }
  within(all.high[1], [2, 3.4], 'its top');
  within(all.low[1], [-0.001, 0.005], 'its foot');
  // Straight up from the middle of its floor.
  within(far(solidsOf(shed().stays), [(low[0] + high[0]) / 2, 0.02, (low[2] + high[2]) / 2], UP) ?? Infinity, [1.8, 3.2], 'head room');
});

test('the posts are its four corners, upright, and stand on the ground', () => {
  const posts = group('post'), { model, stays } = shed(), { low, high } = reach(posts), corners = new Set();
  for (const post of posts) {
    const one = reach([post]), middle = one.low.map((v, k) => (v + one.high[k]) / 2);
    within(one.low[1], [-0.001, 0.005], `${post.name}, foot`);
    assert.ok(one.size[1] >= 1.5 && one.size[0] <= 0.25 && one.size[2] <= 0.25, `${post.name} is ${one.size}`);
    for (const k of [0, 2]) within(Math.min(middle[k] - low[k], high[k] - middle[k]), [0, 0.2], `${post.name} from the corner along ${'xyz'[k]}`);
    corners.add([0, 2].map((k) => Math.sign(middle[k] - (low[k] + high[k]) / 2)).join());
    assert.ok(model.fastenings.some(({ a, b }) => a === post.name && b === 'ground'), `${post.name} isn't held to the ground`);
  }
  assert.equal(corners.size, 4);
  // Whatever else reaches down there stands on it too: no upright ends just above.
  for (const piece of stays) {
    const one = reach([piece]);
    if (one.size[1] > 1.5 && one.size[1] > 4 * Math.max(one.size[0], one.size[2]) && one.low[1] < 0.3 && piece.group !== 'board') within(one.low[1], [-0.001, 0.005], `${piece.name}, foot`);
  }
});

test('the roof sheds rain: shut, sloping all the way down, and wider than the walls', () => {
  const roof = solidsOf(group('roof')), all = solidsOf(shed().pieces), walls = reach(group('post', 'board')), outer = reach(group('roof'));
  const over = 0.1, inside = (k) => steps(walls.low[k] - over, walls.high[k] + over, GRID), top = outer.high[1] + 1;
  const height = (x, z) => { const down = far(roof, [x, top, z], DOWN, SHUT); return down === null ? null : top - down; };
  for (const k of [0, 2]) for (const past of [walls.low[k] - outer.low[k], outer.high[k] - walls.high[k]]) within(past, [over, 0.6], `overhang along ${'xyz'[k]}`);
  for (const x of inside(0)) for (const z of inside(2)) {
    const here = height(x, z), at = `[${x.toFixed(2)}, ${z.toFixed(2)}]`;
    assert.ok(here !== null, `it rains in at ${at}`);
    assert.ok(top - far(all, [x, top, z], DOWN, SHUT) < here + 1e-6, `something sticks out of the roof at ${at}`);
  }
  // A drop goes the steepest way, 30 cm at a time, and never up again until it falls off.
  const far30 = Array.from({ length: 16 }, (_, i) => [0.3 * Math.cos((i * Math.PI) / 8), 0.3 * Math.sin((i * Math.PI) / 8)]);
  for (const x0 of steps(walls.low[0], walls.high[0], 0.2)) for (const z0 of steps(walls.low[2], walls.high[2], 0.2)) {
    let [x, z, here] = [x0, z0, height(x0, z0)];
    for (let step = 0; ; step++) {
      const round = far30.map(([dx, dz]) => [x + dx, z + dz, height(x + dx, z + dz)]), falls = round.filter((to) => to[2] !== null).sort((a, b) => a[2] - b[2])[0];
      const slope = falls ? (here - falls[2]) / 0.3 : -1;
      // Close to the eaves the steepest way leads off it.
      if (slope < 0.15 && round.some((to) => to[2] === null)) break;
      within(slope, [0.15, 1.3], `slope at [${x.toFixed(2)}, ${z.toFixed(2)}]`);
      assert.ok(step < 40, 'a drop never gets off');
      [x, z, here] = falls;
    }
  }
});

test('one door to walk through and one window to look out of, both square', () => {
  const { door, others } = openings();
  within(door.wide, [0.6, 1.1], 'door, wide');
  within(door.y[0], [0, 0.2], 'door, sill');
  within(door.y[1], [1.7, 2.3], 'door, top');
  assert.equal(others.length, 1, `one window and no other hole: ${others.map(told).join('; ')}`);
  const [window] = others;
  within(window.wide, [0.3, 1.2], 'window, wide');
  within(window.tall, [0.3, 1], 'window, tall');
  within(window.y[0], [0.7, 1.45], 'window, sill');
  within(window.y[1], [1.4, 2.1], 'window, top');
  for (const [hole, name] of [[door, 'door'], [window, 'window']]) assert.ok(hole.full > 0.95, `${name}: something is in the way, ${told(hole)}`);
});

test('with its door to, it is shut but for the window and the slits round the door', () => {
  const { text, pieces, stays } = shed(), { door, others } = openings(), wing = solidsOf(shed().wing), walls = reach(stays);
  const way = [0, 0, 0], { low, high } = reach(group('post')), middle = low.map((v, k) => (v + high[k]) / 2);
  way[door.out] = door.side;
  const open = door.cells.filter(([, , u, y]) => { const from = [...middle]; [from[door.across], from[1]] = [u, y]; return far(wing, from, way, SHUT) === null; });
  within(open.length / door.cells.length, [0, 0.12], 'share of the doorway that the door leaves open');
  // And past every edge of every piece, by the cooker's own eye, from three heights. No line leads down, so the walls may end above the ground.
  const box = ({ across, out, side, u, y }, name) => {
    const [from, to] = [[0, y[0] - 0.03, 0], [0, y[1] + 0.03, 0]], wall = side < 0 ? walls.low[out] : walls.high[out];
    [from[across], to[across], from[out], to[out]] = [u[0] - 0.03, u[1] + 0.03, (side < 0 ? low : high)[out] - side * 0.15, wall + side * 0.05];
    return { name, from, to };
  };
  const file = JSON.parse(text), at = [0.6, 1.2, 1.6].map((y) => [middle[0], y, middle[2]]);
  for (const from of at) assert.equal(solidsOf(pieces).some((solid) => met(solid, from, UP, 0) === 0), false, `the middle of the shed is free at ${from}`);
  build(JSON.stringify({ ...file, expect: { closed: { from: at, openings: [box(door, 'door'), ...others.map((hole) => box(hole, 'window'))] } } }));
});

test('the door is an object of its own, on two hinges or more on one upright edge', () => {
  const { model, wing, pieces } = shed();
  assert.deepEqual(model.objects.map(({ name }) => name), ['shed', 'shed door']);
  assert.ok(wing.some(({ name }) => name === 'door'), 'the entry `door` is the piece that moves');
  assert.deepEqual(wing.map(({ name }) => name), pieces.filter((piece) => piece.group === 'door').map(({ name }) => name), 'every `door` piece goes along, and nothing else');
  assert.ok(model.joints.length >= 2, `${model.joints.length} hinges`);
  const { low, high, size } = reach(wing), across = size[0] < size[2] ? 2 : 0, out = 2 - across, [{ at: first }] = model.joints;
  for (const { name, a, b, at, axis, strength } of model.joints) {
    assert.deepEqual([a, b], ['shed', 'shed door'], name);
    assert.ok(Math.abs(axis[1]) > 0.9999, `${name} turns about ${axis}`);
    assert.ok(Math.hypot(at[0] - first[0], at[2] - first[2]) < 1e-3, `${name} isn't above the other`);
    within(Math.min(Math.abs(at[across] - low[across]), Math.abs(at[across] - high[across])), [0, 0.06], `${name}, from the edge of the door`);
    within(at[out], [low[out] - 0.03, high[out] + 0.03], `${name}, in the door's thickness`);
    within(at[1], [low[1], high[1]], `${name}, height`);
    assert.ok(!strength, `${name} is as strong as it takes`);
  }
  const heights = model.joints.map(({ at }) => at[1]);
  assert.ok(Math.max(...heights) - Math.min(...heights) >= size[1] / 2, 'the hinges are far apart');
  // What hangs on a corner would go with the corner, and the door has to stay.
  for (const post of group('post')) for (const solid of post.solids) {
    const off = [0, 2].map((k) => Math.max(solid.low[k] - first[k], first[k] - solid.high[k], 0));
    assert.ok(Math.hypot(...off) > 0.1, `the door hangs at the corner ${post.name}`);
  }
});

test('the door opens by 90 degrees or more and touches nothing on its way', () => {
  const { model, wing, stays } = shed(), [{ at, axis, limits }] = model.joints, frame = solidsOf(stays);
  for (const joint of model.joints) assert.deepEqual([joint.limits, joint.axis], [limits, axis], joint.name);
  assert.ok(limits && Math.max(-limits[0], limits[1]) >= 90, `limits: ${limits}`);
  assert.ok(reach(wing).low[1] >= 0.005, 'it is clear of the ground');
  for (const end of limits) for (let degrees = 0; degrees <= Math.abs(end); degrees += 2.5) {
    const angle = (Math.sign(end) * Math.sign(axis[1]) * degrees * Math.PI) / 180, [c, s] = [Math.cos(angle), Math.sin(angle)];
    const turned = ([x, y, z]) => { const [u, w] = [x - at[0], z - at[2]]; return [at[0] + c * u + s * w, y, at[2] - s * u + c * w]; };
    for (const { name, solids } of wing) for (const { points } of solids) {
      const solid = solidOf({ hull: points.map(turned) });
      // Less than 1 cm3 is rounding.
      for (const [i, other] of frame.entries()) assert.ok(shared(solid, other) < 1e-6, `${name} is in ${stays.find(({ solids: own }) => own.includes(frame[i])).name} at ${degrees} degrees`);
    }
  }
});

test('it weighs what so much wood weighs', () => {
  const { model, pieces, wing } = shed();
  const density = (of) => Number(readFileSync(repo(`assets/materials/${of}.material.ron`), 'utf8').match(/density: ([\d.]+)/)[1]);
  const weighs = (list) => list.reduce((sum, { of, solids }) => sum + density(of) * solids.reduce((all, solid) => all + volumeOf(solid), 0), 0);
  within(model.mass / weighs(pieces), [0.999, 1.001], 'kg, against its volume');
  within(model.mass, [200, 900], 'kg, all of it');
  within(weighs(wing), [8, 50], 'kg, the door');
  within(model.objects.reduce((sum, { mass }) => sum + mass, 0) / model.mass, [0.999, 1.001], 'kg, both objects');
});

test('cooked twice it is the same, byte for byte', async (t) => {
  const first = folder(t), again = folder(t);
  for (const out of [first, again]) await cookPieces(SOURCE, out);
  const files = readdirSync(first).sort();
  assert.deepEqual(readdirSync(again).sort(), files);
  for (const file of ['shed.pieces.ron', 'shed_door.pieces.ron', 'shed.scenario.ron', 'shed.glb', 'shed_door.glb']) assert.ok(files.includes(file), `no ${file} in ${files}`);
  for (const file of files) assert.ok(readFileSync(join(first, file)).equals(readFileSync(join(again, file))), file);
});

test('the shed that the simulation reads is up to date', () => {
  const wanted = new Map(shed().model.objects.map(({ file, text }) => [`${file}.pieces.ron`, text]));
  assert.deepEqual(readdirSync(FIXTURES).filter((file) => file.endsWith('.pieces.ron')).sort(), [...wanted.keys()].sort());
  for (const [file, text] of wanted) assert.equal(readFileSync(new URL(file, FIXTURES), 'utf8'), text, `${file}: cook it again, see sandboxes/land/tests/shed.rs`);
  // Its hinges are only in the scenario. Each place is written as in the model, as the shed stands at [0, 0, 0].
  const scenario = readFileSync(new URL('shed.scenario.ron', FIXTURES), 'utf8');
  for (const { name, at } of shed().model.joints) {
    const place = scenario.split(`name: "${name}"`)[1]?.match(/at: \(([^)]*)\)/)?.[1].split(',').map(Number);
    assert.ok(place && at.every((v, k) => Math.abs(v - place[k]) < 1e-4), `${name}: ${place}, not ${at}`);
  }
});
