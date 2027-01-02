// What moves: objects and the hinges between them. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cookPieces } from '../src/cook.mjs';
import { build } from '../src/pieces.mjs';
import { folder, refused as refusedBy } from './helpers.mjs';

const source = (name) => fileURLToPath(new URL(`../${name}.build.json`, import.meta.url)), read = (name) => readFileSync(source(name), 'utf8');
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
const made = (pieces, more) => build(file(pieces, more));
const near = (a, b, what) => assert.ok(a?.length === b.length && a.every((v, i) => Math.abs(v - b[i]) <= 2e-4), `${what}: ${a}, not ${b}`);
const about = (a, b, what) => assert.ok(Math.abs(a - b) <= 2e-3 * Math.abs(b), `${what}: ${a}, not ${b}`);

const stone = { of: 'stone', look: 'stone' }, oak = { of: 'oak', look: 'spar' }, UP = [0, 1, 0], LOOSE = { stands: 'loose' };
/** From corner to corner. */
const box = ([x, y, z], [X, Y, Z], more = stone) => ({ block: [[x, y], [X, y], [X, Y], [x, Y]], at: [0, 0, (z + Z) / 2], thick: Z - z, ...more });
const stick = (from, to, wide, thick, more) => ({ stick: [from, to], wide, thick, ...oak, ...more });
const names = (list) => list.map((each) => each.name);
function refused(pieces, words, named, more) {
  const [first, ...rest] = named;
  refusedBy(() => made(pieces, more), first, words);
  for (const name of rest) refusedBy(() => made(pieces, more), name, words);
}
/** Each object: name, file, stands, origin, its pieces in order, kg. */
function objects(model, expected) {
  assert.deepEqual(names(model.objects), expected.map(([name]) => name));
  for (const [i, [name, called, stands, origin, pieces, mass]] of expected.entries()) {
    const object = model.objects[i];
    assert.deepEqual([object.file, object.stands, names(object.pieces)], [called, stands, pieces], name);
    near(object.origin, origin, `${name}, origin`);
    about(object.mass, mass, `${name}, kg`);
  }
}
/** Each joint: name, a, b, at, axis, and limits if it has some. */
function joints(model, expected) {
  assert.deepEqual(model.joints.map(({ name, a, b }) => [name, a, b]), expected.map((one) => one.slice(0, 3)));
  for (const [i, [name, , , at, axis, limits = null]] of expected.entries()) {
    near(model.joints[i].at, at, `${name}, at`);
    near(model.joints[i].axis, axis, `${name}, axis`);
    assert.deepEqual(model.joints[i].limits ?? null, limits, name);
  }
}
/** All fastenings of an object, in any order: a, b, by, at. */
function held({ name, fastenings }, expected) {
  const key = ({ a, b, by }) => `${a} on ${b}, ${by}`, sorted = fastenings.toSorted((f, g) => (key(f) < key(g) ? -1 : 1));
  const wanted = expected.map(([a, b, by, at]) => ({ a, b, by, at })).sort((f, g) => (key(f) < key(g) ? -1 : 1));
  assert.deepEqual(sorted.map(key), wanted.map(key), name);
  sorted.forEach((f, i) => near(f.at, wanted[i].at, `${name}: ${key(f)}`));
}

/** Two wings on two posts. The pot only lies on the left rail. */
const WINGS = {
  base: box([-1, 0, -0.5], [1, 0.2, 0.5]),
  post: stick([-0.8, 0.2, 0], [-0.8, 1.4, 0], 0.1, 0.1, { mirror: 'x' }),
  pot: box([-0.5, 0.85, -0.025], [-0.4, 0.95, 0.025]),
  stile: stick([-0.7, 0.4, 0], [-0.7, 1.2, 0], 0.1, 0.05, {
    mirror: 'x', moves: { hinge_on: 'post', at: [[-0.75, 0.5, 0], [-0.75, 1.1, 0]], axis: UP, limits: [0, 100], grip: 2, strength: { pull: 3000, bend: 400 } },
  }),
  rail: stick([-0.65, 0.8, 0], [-0.05, 0.8, 0], 0.05, 0.1, { mirror: 'x' }),
};

test('objects: each with its own pieces, weight and fastenings, seen from its first hinge', () => {
  const model = made(WINGS);
  // 1000 + 2 * 8.64. Then 2.88 + 2.16, and 1.25 for the pot.
  objects(model, [
    ['try', 'try', 'ground', [0, 0, 0], ['base', 'post/0', 'post/1'], 1017.28],
    ['try stile/0', 'try_stile_0', 'loose', [-0.75, 0.5, 0], ['pot', 'stile/0', 'rail/0'], 6.29],
    ['try stile/1', 'try_stile_1', 'loose', [0.75, 0.5, 0], ['stile/1', 'rail/1'], 5.04],
  ]);
  // Nothing between a stile and its post, though they touch.
  held(model.objects[0], [['base', 'ground', 'mortar', [0, 0, 0]], ['base', 'post/0', 'weight', [-0.8, 0.2, 0]], ['base', 'post/1', 'weight', [0.8, 0.2, 0]]]);
  held(model.objects[1], [['pot', 'rail/0', 'weight', [0.3, 0.35, 0]], ['stile/0', 'rail/0', 'iron nail', [0.1, 0.3, 0]]]);
  held(model.objects[2], [['stile/1', 'rail/1', 'iron nail', [-0.1, 0.3, 0]]]);
  const places = model.objects.slice(1).map(({ pieces }) => pieces.find((p) => p.name.startsWith('stile')).solid[0].box.at);
  near(places[0], [0.05, 0.3, 0], 'stile/0');
  near(places[1], [-0.05, 0.3, 0], 'stile/1');
  for (const { text, pieces } of model.objects) assert.deepEqual([...text.matchAll(/\(name: "([^"]+)"/g)].map((m) => m[1]), names(pieces));
});

test('joints: one for each `at`, and in the mirror the same limits open the other way', () => {
  const model = made(WINGS), limits = [0, 100];
  // The left wing opens towards -Z, about +Y. So does the right one, about -Y.
  joints(model, [
    ['try stile/0 hinge 1', 'try', 'try stile/0', [-0.75, 0.5, 0], UP, limits], ['try stile/0 hinge 2', 'try', 'try stile/0', [-0.75, 1.1, 0], UP, limits],
    ['try stile/1 hinge 1', 'try', 'try stile/1', [0.75, 0.5, 0], [0, -1, 0], limits], ['try stile/1 hinge 2', 'try', 'try stile/1', [0.75, 1.1, 0], [0, -1, 0], limits],
  ]);
  for (const { grip, strength } of model.joints) assert.deepEqual([grip, strength], [2, { pull: 3000, bend: 400 }]);
});

const BEAM = stick([0, 1, -1], [0, 1, 1], 0.1, 0.1);
/** An arm on a beam, and a wheel on the arm. The wheel is first in the file. */
const ARM = {
  beam: BEAM,
  wheel: { turned: [[0, 0.3], [0.1, 0.3]], at: [0.95, 1, 0.05], along: [0, 0, 1], of: 'elm', look: 'spar', moves: { hinge_on: 'arm' } },
  arm: stick([0.05, 1, 0], [1.05, 1, 0], 0.1, 0.1, { moves: { hinge_on: 'beam', at: [[0.05, 1, 0]], axis: UP } }),
};

test('a carrier that moves itself, and a turned piece that turns about its own axis', () => {
  const model = made(ARM, LOOSE);
  // The wheel is as thick at both ends, so a real cylinder: pi * 0.3^2 * 0.1 * 560.
  objects(model, [
    ['try', 'try', 'loose', [0, 0, 0], ['beam'], 14.4], ['try wheel', 'try_wheel', 'loose', [0.95, 1, 0.1], ['wheel'], 15.834], ['try arm', 'try_arm', 'loose', [0.05, 1, 0], ['arm'], 7.2],
  ]);
  joints(model, [['try wheel hinge', 'try arm', 'try wheel', [0.9, 0, 0.1], [0, 0, 1]], ['try arm hinge', 'try', 'try arm', [0.05, 1, 0], UP]]);
  for (const object of model.objects) assert.deepEqual(object.fastenings, [], object.name);
  // `at` and `axis` of its own overrule both.
  const own = made({ ...ARM, wheel: { ...ARM.wheel, moves: { hinge_on: 'arm', at: [[0.75, 1, 0.1]], axis: [0, 0, -1] } } }, LOOSE);
  joints(own, [['try wheel hinge', 'try arm', 'try wheel', [0.7, 0, 0.1], [0, 0, -1]], ['try arm hinge', 'try', 'try arm', [0.05, 1, 0], UP]]);
});

test('hinge_on an entry: the nearest solid, the first of two alike, and a row that takes its hinges along', () => {
  // Each bar moves, so that `a` tells which one it is. At [1.9, 0.35] bar/0 is 0.3 away and bar/1 0.6, though the middle of bar/1 is nearer.
  const bars = (x, z, carrier = 'bar') => ({
    beam: stick([-3, 1, 9], [5, 1, 9], 0.1, 0.1),
    bar: stick([-2, 1, 0], [2, 1, 0], 0.1, 0.1, { row: { count: 2, step: [2, 0, 1] }, moves: { hinge_on: 'beam', at: [[0, 1, 0]], axis: UP } }),
    flap: stick([x, 1.2, z], [x, 1.6, z], 0.05, 0.05, { moves: { hinge_on: carrier, at: [[x, 1, z]], axis: UP } }),
  });
  const carrier = (...flap) => made(bars(...flap), LOOSE).joints.at(-1);
  assert.equal(carrier(1.9, 0.35).a, 'try bar/0');
  assert.equal(carrier(0.1, 0.65).a, 'try bar/1');
  assert.equal(carrier(1, 0.5).a, 'try bar/0');
  assert.equal(carrier(1, 0.5, 'bar/1').a, 'try bar/1');
  near(carrier(0.1, 0.65).at, [-1.9, 0, -0.35], 'seen from bar/1');
  joints({ joints: made(bars(1, 0.5), LOOSE).joints.slice(0, 2) }, [['try bar/0 hinge', 'try', 'try bar/0', [0, 1, 0], UP], ['try bar/1 hinge', 'try', 'try bar/1', [2, 1, 1], UP]]);
});

/** A lid on two posts of one base. */
const LID = {
  base: box([-1, 0, -0.5], [1, 0.2, 0.5]),
  post: stick([-0.8, 0.2, 0], [-0.8, 1, 0], 0.1, 0.1, { mirror: 'x' }),
  lid: stick([-0.9, 1.05, 0], [0.9, 1.05, 0], 0.1, 0.1, { moves: { hinge_on: 'post/0', at: [[-0.8, 1, 0]], axis: [0, 0, 1], limits: [0, 90] } }),
};
const lid = (moves) => ({ ...LID, lid: { ...LID.lid, moves: { ...LID.lid.moves, ...moves } } });
const PART = [{ a: 'lid', b: 'post/1', by: 'nothing' }];

test('what holds on to a piece that stays, or to a second one that moves, is refused until `held` parts them', () => {
  refused(LID, /hold|fasten|lead/i, ['lid', 'post/1']);
  assert.deepEqual(names(made(LID, { held: PART }).objects), ['try', 'try lid']);
  // Both posts are of the entry it is hinged on.
  assert.equal(made(lid({ hinge_on: 'post' })).joints[0].a, 'try');

  const flap = (x) => stick([x, 1, 0], [x + 0.5, 1, 0], 0.1, 0.1, { moves: { hinge_on: 'beam', at: [[x, 1, 0]], axis: [1, 0, 0] } });
  const two = { beam: BEAM, left: flap(0.05), right: flap(0.05) };
  two.right.stick = [[0.05, 1, 0.1], [0.55, 1, 0.1]];
  refused(two, /hold|fasten|lead/i, ['left', 'right'], LOOSE);
  assert.deepEqual(names(made(two, { ...LOOSE, held: [{ a: 'left', b: 'right', by: 'nothing' }] }).objects), ['try', 'try left', 'try right']);
});

test('a hinge that is written down wrongly is refused with the name of its piece', () => {
  const wrong = (moves, words, named = ['lid']) => refused(lid(moves), words, named, { held: PART });
  for (const key of ['at', 'axis']) {
    const { [key]: gone, ...moves } = LID.lid.moves;
    refused({ ...LID, lid: { ...LID.lid, moves } }, new RegExp(`\\b${key}\\b`), ['lid'], { held: PART });
  }
  wrong({ at: [[-0.8, 1, 0], [-0.7, 1, 0]] }, /\bat\b.*\baxis\b|\baxis\b.*\bat\b/s);
  wrong({ at: [[-0.8, 1, -0.04], [-0.8, 1, 0.04], [-0.8, 1.02, 0]] }, /\bat\b.*\baxis\b|\baxis\b.*\bat\b/s);
  made(lid({ at: [[-0.8, 1, 0.04], [-0.8, 1, -0.04]] }), { held: PART });
  for (const limits of [[90, 0], [10, 90], [-90, -10], [0, 200], [-200, 0], [90]]) wrong({ limits }, /limits/);
  wrong({ hinge_on: 'pillar' }, /hinge_on/, ['lid', 'pillar']);
  wrong({ hinge_on: 'lid' }, /hinge_on|itself/);
  wrong({ squeak: 1 }, /squeak/);
  const { hinge_on: gone, ...nowhere } = LID.lid.moves;
  refused({ ...LID, lid: { ...LID.lid, moves: nowhere } }, /hinge_on/, ['lid'], { held: PART });
  refused({ beam: BEAM, wall: { courses: { path: [[3, 0], [6, 0]], rows: 2, stone: [0.6, 0.3], gap: 0.004 }, thick: 0.3, ...stone, moves: { hinge_on: 'beam' } } }, /moves/, ['wall'], LOOSE);
});

test('two objects never want the same file', () => {
  const wheel = (z, more) => ({ turned: [[0, 0.1], [0.1, 0.1]], at: [0.05, 1, z], along: [1, 0, 0], ...oak, moves: { hinge_on: 'beam' }, ...more });
  const pieces = { beam: BEAM, wheel: wheel(-0.8, { row: { count: 2, step: [0, 0, 0.5] } }), wheel_1: wheel(0.5) };
  refused(pieces, /file|called/, ['wheel/1', 'wheel_1'], LOOSE);
  assert.equal(made({ beam: BEAM, wheel: pieces.wheel, wheel_2: pieces.wheel_1 }, LOOSE).objects.length, 4);
});

test('between two objects a gap is fine, being in each other is not, and nothing hangs in the air', () => {
  const higher = (by, hinge_on) => ({ ...LID, lid: { ...lid({ hinge_on }).lid, stick: LID.lid.stick.map(([x, y, z]) => [x, y + by, z]) } });
  // 10 mm over both posts.
  assert.deepEqual(names(made(higher(0.01, 'post/0')).objects), ['try', 'try lid']);
  // 9 cm of each post are in the lid, and they are 80 cm high: over a tenth. Its own hinge is no excuse.
  refused(higher(-0.09, 'post'), /stuck in each other/, ['lid', 'post/0']);
  // Stone that only touches the arm from below goes along with it, and nothing bears it there.
  const pot = (y) => ({ ...ARM, pot: box([0.4, y, -0.05], [0.5, y + 0.1, 0.05]) });
  refused(pot(0.85), /hangs in the air/, ['pot'], LOOSE);
  assert.deepEqual(names(made(pot(1.05), LOOSE).objects[2].pieces), ['arm', 'pot']);
});

test('without `moves` there is one object, the whole model', () => {
  const { base, post } = LID, model = made({ base, post });
  objects(model, [['try', 'try', 'ground', [0, 0, 0], ['base', 'post/0', 'post/1'], 1011.52]]);
  assert.equal(model.objects[0].text, model.text);
  assert.deepEqual(model.joints, []);
});

test('the cart: four wheels outside its beams, all about the same axis', () => {
  const model = build(read('cart')), wheels = [[0.74, -0.6], [0.74, 0.6], [-0.74, -0.6], [-0.74, 0.6]];
  const stays = ['beam/0', 'beam/1', 'axle/0', 'axle/1', ...Array.from({ length: 9 }, (_, i) => `floor/${i}`), 'side/0', 'side/1', 'pole'];
  // A wheel: pi * 0.35^2 * 0.08 * 560.
  objects(model, [['cart', 'cart', 'loose', [0, 0, 0], stays, 104.05], ...wheels.map(([x, z], i) => [`cart wheel/${i}`, `cart_wheel_${i}`, 'loose', [x, 0.35, z], [`wheel/${i}`], 17.241])]);
  joints(model, wheels.map(([x, z], i) => [`cart wheel/${i} hinge`, 'cart', `cart wheel/${i}`, [x, 0.35, z], [1, 0, 0]]));
  // Nails: 4 of axles and beams, 18 under the floor, 18 on it, 4 at the pole. And 8 seams.
  assert.deepEqual(model.objects.map((o) => o.fastenings.length), [52, 0, 0, 0, 0]);
});

test('the gate: one wing on two hinges', () => {
  const model = build(read('gate')), at = [-0.735, 0.3, -0.15], limits = [0, 100];
  const wing = ['stile', 'end', 'rail/0', 'rail/1', 'rail/2', ...Array.from({ length: 12 }, (_, i) => `board/${i}`)];
  objects(model, [['gate', 'gate', 'ground', [0, 0, 0], ['post/0', 'post/1'], 675], ['gate stile', 'gate_stile', 'loose', at, wing, 36.72]]);
  joints(model, [['gate stile hinge 1', 'gate', 'gate stile', at, UP, limits], ['gate stile hinge 2', 'gate', 'gate stile', [-0.735, 1.1, -0.15], UP, limits]]);
  // 6 ends of rails, 36 boards on rails, 11 seams.
  assert.deepEqual(model.objects.map((o) => o.fastenings.length), [2, 53]);
});

test('cooked: a file for each object, and a scenario with all of them, the same bytes twice', async (t) => {
  const first = folder(t), again = folder(t);
  for (const out of [first, again]) await cookPieces(source('cart'), out);
  const { objects: all, joints: hinges } = build(read('cart')), files = readdirSync(first).sort();
  for (const { file: called } of all) for (const end of ['glb', 'pieces.ron', 'model.ron']) assert.ok(files.includes(`${called}.${end}`), `no ${called}.${end} in ${files}`);
  for (const { file: called, text } of all) assert.equal(readFileSync(join(first, `${called}.pieces.ron`), 'utf8'), text);
  const scenario = readFileSync(join(first, 'cart.scenario.ron'), 'utf8');
  assert.equal(readFileSync(join(again, 'cart.scenario.ron'), 'utf8'), scenario);
  for (const name of [...names(all), ...names(hinges)]) assert.ok(scenario.includes(`name: "${name}"`), `${name} isn't in the scenario`);
});

// The engine keeps a hinge with the piece nearest to it, see `nearest` in crates/eng-sim/src/snapping.rs.
test('a hinge sits nearest to the pieces it is on, or it would go with another when something comes off', () => {
  const at = [[0.22, 0.3, 0.1], [0.22, 1.1, 0.1]];
  const gate = (more = {}) => ({
    post: box([0, 0, 0], [0.2, 1.5, 0.2]),
    stile: stick([0.3, 0.1, 0.1], [0.3, 1.4, 0.1], 0.1, 0.05, { moves: { hinge_on: 'post', at, axis: UP } }),
    ...more,
  });
  assert.equal(made(gate()).joints.length, 2);
  // 2 cm of stone between the post and the upper hinge, and a board that hangs on the stile round the lower one.
  refused(gate({ bracket: box([0.2, 1, 0], [0.215, 1.2, 0.2]) }), /nearer to the hinge at \[0\.22, 1\.1, 0\.1\]/, ['stile', 'bracket', 'post']);
  refused(gate({ board: stick([0.21, 0.3, 0.135], [0.6, 0.3, 0.135], 0.08, 0.02, {}) }), /nearer to the hinge at \[0\.22, 0\.3, 0\.1\]/, ['stile', 'board']);
});
