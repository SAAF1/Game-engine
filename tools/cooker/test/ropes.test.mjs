// Free things, and ropes between objects. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build } from '../src/pieces.mjs';
import { refused as refusedBy } from './helpers.mjs';

const made = (pieces, more) => build(JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more }));
const near = (a, b, what) => assert.ok(a?.length === b.length && a.every((v, i) => Math.abs(v - b[i]) <= 2e-4), `${what}: ${a}, not ${b}`);
const about = (a, b, what) => assert.ok(Math.abs(a - b) <= 2e-3 * Math.abs(b), `${what}: ${a}, not ${b}`);
const names = (list) => list.map((each) => each.name);

const stone = { of: 'stone', look: 'stone' }, UP = [0, 1, 0];
/** From corner to corner. */
const box = ([x, y, z], [X, Y, Z], more) => ({ block: [[x, y], [X, y], [X, Y], [x, Y]], at: [0, 0, (z + Z) / 2], thick: Z - z, ...stone, ...more });
const stick = (from, to, wide, thick, more) => ({ stick: [from, to], wide, thick, of: 'oak', look: 'spar', ...more });
/** Every one of `named` is in the message, and so are the words. */
function refused(pieces, words, named, more) {
  for (const name of named) refusedBy(() => made(pieces, more), name, words);
}
/** Each rope: name, a, b, at, to, longest, and what tears it if the file says so. Nothing else is in it. */
function ropes(list, expected) {
  assert.deepEqual(list.map(({ name, kind, a, b }) => [name, kind, a, b]), expected.map(([name, a, b]) => [name, 'rope', a, b]));
  for (const [i, [name, , , at, to, longest, tears = {}]] of expected.entries()) {
    const { name: _, kind, a, b, at: from, to: until, longest: most, ...rest } = list[i];
    near(from, at, `${name}, at`);
    near(until, to, `${name}, to`);
    about(most, longest, `${name}, longest`);
    assert.deepEqual(rest, tears, name);
  }
}

/** Two posts on a base with a door on the left one, a mast with its yard that only stands, and a pot that only lies there. */
const CAMP = {
  base: box([-1, 0, -0.5], [1, 0.2, 0.5]),
  post: stick([-0.8, 0.2, 0], [-0.8, 1.4, 0], 0.1, 0.1, { mirror: 'x' }),
  door: stick([-0.7, 0.4, 0], [-0.7, 1.2, 0], 0.1, 0.05, { moves: { hinge_on: 'post', at: [[-0.75, 0.5, 0]], axis: UP } }),
  mast: stick([2, 0, 0], [2, 2, 0], 0.1, 0.1, { moves: 'free' }),
  yard: stick([1.7, 1.3, 0.1], [2.3, 1.3, 0.1], 0.1, 0.1),
  pot: box([0, 0.2, -0.05], [0.1, 0.3, 0.05], { moves: 'free' }),
};
const PART = [{ a: 'pot', b: 'base', by: 'nothing' }];
/** 2 m out and 1.5 m up, so 2.5 m long. */
const STAY = { ends: [['mast', [2.05, 1.5, 0]], ['ground', [4.05, 0, 0]]] };
const camp = (ropes) => made(CAMP, { held: PART, ropes });
const stay = (more) => camp({ stay: { ...STAY, ...more } });
const ends = (...list) => ({ ends: list });

test('free: an object with what is nailed to it, on the ground or loose, and never moved', () => {
  const { objects, joints } = made(CAMP, { held: PART });
  // 1000 + 2 * 8.64, then 2.88, 14.4 + 4.32, and 2.5 for a litre of stone.
  const expected = [
    ['try', 'try', 'ground', [0, 0, 0], ['base', 'post/0', 'post/1'], 1017.28], ['try door', 'try_door', 'loose', [-0.75, 0.5, 0], ['door'], 2.88],
    ['try mast', 'try_mast', 'ground', [0, 0, 0], ['mast', 'yard'], 18.72], ['try pot', 'try_pot', 'loose', [0, 0, 0], ['pot'], 2.5],
  ];
  assert.deepEqual(objects.map((o) => [o.name, o.file, o.stands, names(o.pieces)]), expected.map(([name, file, stands, , pieces]) => [name, file, stands, pieces]));
  expected.forEach(([name, , , origin, , mass], i) => {
    near(objects[i].origin, origin, `${name}, origin`);
    about(objects[i].mass, mass, `${name}, kg`);
  });
  near(objects[2].pieces[0].solid[0].box.at, [2, 1, 0], 'mast');
  const held = objects[2].fastenings.toSorted((f, g) => f.at[1] - g.at[1]);
  assert.deepEqual(held.map(({ a, b, by }) => [a, b, by]), [['mast', 'ground', 'weight'], ['mast', 'yard', 'iron nail']]);
  near(held[0].at, [2, 0, 0], 'mast on the ground');
  near(held[1].at, [2, 1.3, 0.05], 'yard on the mast');
  assert.deepEqual(objects[3].fastenings, []);
  assert.deepEqual(names(joints), ['try door hinge']);
});

test('free, and yet held by something that stays: refused until `held` parts them', () => {
  refused(CAMP, /hold|fasten|lead/i, ['pot', 'base']);
  // Now the yard is nailed to the right post as well.
  const long = { ...CAMP, yard: { ...CAMP.yard, stick: [[0.7, 1.3, 0.1], [2.3, 1.3, 0.1]] } };
  refused(long, /hold|fasten|lead/i, ['yard', 'post/1'], { held: PART });
  assert.deepEqual(names(made(long, { held: [...PART, { a: 'yard', b: 'post/1', by: 'nothing' }] }).objects[2].pieces), ['mast', 'yard']);
});

test('free: something has to stay, and no other word will do', () => {
  const { mast, base } = CAMP, { moves, ...stands } = mast;
  made({ mast: stands });
  refused({ mast }, /free/, ['mast']);
  refused({ base, mast: { ...mast, moves: 'freely' } }, /moves/, ['mast', 'freely']);
  const wall = { courses: { path: [[3, 0], [6, 0]], rows: 2, stone: [0.6, 0.3], gap: 0.004 }, thick: 0.3, ...stone };
  made({ base, wall });
  refused({ base, wall: { ...wall, moves: 'free' } }, /moves/, ['wall']);
});

test('ropes: after the hinges, each end seen from its own object, and tight unless told', () => {
  const list = {
    stay: { ...STAY, pull: 12000, gives: 0.05 },
    line: { ...ends(['door', [-0.65, 0.8, 0]], ['mast', [1.95, 0.8, 0]]), longest: 3 },
    // 1.05 m and 1.4 m.
    guy: { ...ends(['ground', [2, 0, -1.1]], ['mast', [2, 1.4, -0.05]]), pull: 9000 },
  };
  const { joints, objects } = camp(list);
  assert.equal(joints[0].name, 'try door hinge');
  ropes(joints.slice(1), [
    ['try stay', 'try mast', 'ground', [2.05, 1.5, 0], [4.05, 0, 0], 2.5, { strength: { pull: 12000 }, gives: 0.05 }],
    ['try line', 'try door', 'try mast', [0.1, 0.3, 0], [1.95, 0.8, 0], 3],
    ['try guy', 'ground', 'try mast', [2, 0, -1.1], [2, 1.4, -0.05], 1.75, { strength: { pull: 9000 } }],
  ]);
  // They are no pieces and weigh nothing.
  const without = made(CAMP, { held: PART }).objects;
  assert.deepEqual(objects.map((o) => [o.text, o.mass]), without.map((o) => [o.text, o.mass]));
});

test('ropes in a row and in the mirror: first the row, then all of it again', () => {
  const raft = box([-1, 0, 2.5], [1, 0.2, 3.5], { moves: 'free' });
  const tie = { ...ends(['raft', [1, 0.15, 2.75]], ['ground', [1.2, 0, 2.75]]), row: { count: 2, step: [0, 0, 0.5] }, mirror: 'x' };
  const one = (i, x, z) => [`try tie/${i}`, 'try raft', 'ground', [x, 0.15, z], [x * 1.2, 0, z], 0.25];
  ropes(made({ base: CAMP.base, raft }, { ropes: { tie } }).joints, [one(0, 1, 2.75), one(1, 1, 3.25), one(2, -1, 2.75), one(3, -1, 3.25)]);
});

test('an end on an entry: the piece whose solid is nearest, and the first of two alike', () => {
  const { base } = CAMP, bar = box([-2, 0, 3], [2, 0.1, 3.1], { row: { count: 2, step: [2, 0, 1] }, moves: 'free' });
  // The end of bar/0, though the middle of bar/1 is nearer. The next rope of the row is at the end of bar/1.
  const tie = { ...ends(['bar', [2, 0.1, 3.05]], ['ground', [2, 0, 2]]), row: { count: 2, step: [2, 0, 1] } };
  const own = ends(['bar/1', [1, 0.1, 4.05]], ['ground', [1, 0, 5]]);
  assert.deepEqual(made({ base, bar }, { ropes: { tie, own } }).joints.map((j) => [j.name, j.a]), [['try tie/0', 'try bar/0'], ['try tie/1', 'try bar/1'], ['try own', 'try bar/1']]);

  // Two bars 6 mm apart, each on a hinge, and a place half-way between them.
  const twin = box([-1, 1, 0.003], [1, 1.1, 0.103], { mirror: 'z', moves: { hinge_on: 'base', at: [[0, 1, 0]], axis: UP } });
  const on = (name) => made({ base, twin }, { ropes: { tie: ends([name, [0.5, 1.1, 0]], ['ground', [0.5, 0, 2]]) } }).joints.at(-1);
  assert.deepEqual([on('twin').a, on('twin/1').a], ['try twin/0', 'try twin/1']);
  near(on('twin').at, [0.5, 0.1, 0], 'seen from the hinge');
});

test('a place lies in the solid or up to 5 mm from it', () => {
  const at = (x) => stay(ends(['mast', [x, 1.5, 0]], STAY.ends[1]));
  for (const x of [2, 2.054]) near(at(x).joints.at(-1).at, [x, 1.5, 0], `at ${x}`);
  refusedBy(() => at(2.056), 'stay', /mast/);
  // The message says how far.
  refusedBy(() => at(2.3), 'stay', /0?\.25\b|\b25 cm|\b250 mm/);
  refusedBy(() => stay(ends(STAY.ends[0], ['ground', [4.05, 0.25, 0]])), 'stay', /0?\.25\b|\b25 cm|\b250 mm/);
});

test('both ends on one object, or on the ground, is refused', () => {
  const both = (...list) => refusedBy(() => stay(ends(...list)), 'stay', /object|both/i);
  both(['post/0', [-0.8, 1.4, 0]], ['post/1', [0.8, 1.4, 0]]);
  both(['mast', [2, 2, 0]], ['yard', [2.3, 1.3, 0.1]]);
  refusedBy(() => stay(ends(['ground', [3, 0, 0]], STAY.ends[1])), 'stay', /object|both|ground/i);
});

test('a rope from the ground to what stands on it for good is refused: neither end can move', () => {
  const peg = ['ground', [0.8, 0, -1.1]], post = ['post', [0.8, 1.4, -0.05]];
  for (const list of [[peg, post], [post, peg]]) {
    // The message names the rope and the object.
    refusedBy(() => camp({ guy: ends(...list) }), 'guy', /\btry\b/);
    refusedBy(() => camp({ guy: ends(...list) }), 'guy', /\bmove/);
  }
});

test('a rope holds nothing up', () => {
  const lamp = (y) => [{ ...CAMP, lamp: box([0.4, y, -0.05], [0.5, y + 0.1, 0.05]) }, { held: PART, ropes: { stay: ends(['mast', [1.95, 1.5, 0]], ['lamp', [0.5, y + 0.1, 0]]) } }];
  assert.equal(made(...lamp(0.2)).joints.at(-1).b, 'try');
  const [pieces, more] = lamp(1);
  refused(pieces, /hangs in the air/, ['lamp'], more);
});

test('a rope that is written down wrongly is refused with its name', () => {
  const wrong = (more, words) => refusedBy(() => stay(more), 'stay', words), [top, peg] = STAY.ends;
  stay({ longest: 2.6, pull: 12000, gives: 1 });
  for (const longest of [2.4, -3, 'long']) wrong({ longest }, /longest/);
  for (const pull of [-1, 'much']) wrong({ pull }, /pull/);
  for (const gives of [0, -0.1, 1.1, 'some']) wrong({ pull: 12000, gives }, /gives/);
  wrong({ gives: 0.03 }, /gives.*pull|pull.*gives/s);
  wrong({ slack: 1 }, /slack/);
  for (const list of [undefined, [], [top], [top, peg, peg]]) wrong({ ends: list }, /ends/);
  wrong(ends(['pillar', top[1]], peg), /pillar/);
  wrong(ends(['post/2', top[1]], peg), /post\/2/);
});
