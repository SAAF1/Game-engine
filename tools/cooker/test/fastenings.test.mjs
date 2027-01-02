// What holds the pieces, and what is refused. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { build, lay } from '../src/pieces.mjs';
import { CookError } from '../src/read.mjs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** Metres. Room for rounding in the file. */
const NEAR = 2e-4;
const near = (a, b, room = NEAR) => a.every((v, i) => Math.abs(v - b[i]) <= room);
const about = (a, b, part = 5e-3) => Math.abs(a - b) <= part * Math.abs(b) + 1e-9;
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
const made = (pieces, more) => build(file(pieces, more));

const stone = { of: 'stone', look: 'stone' }, oak = { of: 'oak', look: 'spar' }, pine = { of: 'pine', look: 'spar' };
/** From corner to corner. */
const box = ([x, y, z], [X, Y, Z], more = stone) => ({ block: [[x, y], [X, y], [X, Y], [x, Y]], at: [0, 0, (z + Z) / 2], thick: Z - z, ...more });
const stick = (from, to, wide, thick, more = oak) => ({ stick: [from, to], wide, thick, ...more });

/** All faces between two pieces, each seen from `a`. */
const faces = ({ fastenings }, a, b) => fastenings.flatMap((f) => (f.a === a && f.b === b ? [f]
  : f.a === b && f.b === a ? [{ ...f, a, b, toward: f.toward.map((v) => -v) }] : []));
function same(f, [a, b, by, at, toward, area, pull, slide], { place = NEAR, way = 2e-3 } = {}) {
  const pair = `${a} on ${b}: ${JSON.stringify(f)}`;
  assert.equal(f.by, by, pair);
  assert.ok(near(f.at, at, place), `${pair}, not at ${at}`);
  assert.ok(near(f.toward, toward, way), `${pair}, not toward ${toward}`);
  assert.ok(about(f.area, area), `${pair}, not ${area} m2`);
  assert.ok(about(f.pull, pull) && about(f.slide, slide), `${pair}, not ${pull} and ${slide} N`);
}
/** The one face between two pieces. */
function one(model, expected, room) {
  const found = faces(model, expected[0], expected[1]);
  assert.equal(found.length, 1, `${expected[0]} on ${expected[1]}: ${JSON.stringify(found)}`);
  same(found[0], expected, room);
}
const none = (model, a, b) => assert.deepEqual(faces(model, a, b), []);
function refused(text, words, names = []) {
  assert.throws(() => build(text), (error) => {
    assert.ok(error instanceof CookError, `${words}: ${error.stack}`);
    assert.match(error.message, words);
    for (const name of names) assert.ok(error.message.includes(name), `"${error.message}" doesn't name ${name}`);
    return true;
  }, `${words}: not refused`);
}

/** Area of a round piece's end where it touches, for radius 1: 16 corners on the circle, so 16 / 2 * sin(22.5 deg). */
const ROUND = 3.0614675;
const UP = [0, 1, 0], DOWN = [0, -1, 0];

const SMALL = {
  slab: box([-1, 0, -0.5], [1, 0.2, 0.5]),
  rock: box([-1, 0.204, -0.5], [-0.6, 0.504, -0.1]),
  post: { ...stick([0, 0.2, -0.3], [0, 1.2, -0.3], 0.1, 0.1), row: { count: 2, step: [0, 0, 0.6] } },
  beam: stick([0, 1.25, -0.45], [0, 1.25, 0.45], 0.1, 0.1),
  prop: stick([0.7, 0.2, -0.1], [0.7, 1.3, -0.1], 0.1, 0.1),
  // 3 mm between the two.
  floor: { ...stick([-0.5, 1.32, -0.1], [0.5, 1.32, -0.1], 0.2, 0.04), row: { count: 2, step: [0, 0, 0.203] } },
  // End to end with floor/0, 2 mm from it, and only corner to corner with floor/1.
  more: stick([0.502, 1.32, -0.1], [0.9, 1.32, -0.1], 0.2, 0.04),
  drum: { turned: [[0, 0.1], [0.4, 0.1]], at: [-0.3, 0.2, 0.3], along: UP, ...pine },
  // Falls 3 on 4, from [0.3, 0.5] to [0.7, 0.2]. The tile lies on it from 0.1 to 0.4 of its 0.5 m.
  wedge: { block: [[0, 0], [0.4, 0], [0, 0.3]], at: [0.3, 0.2, 0.3], thick: 0.2, ...stone },
  tile: stick([0.392, 0.456, 0.3], [0.632, 0.276, 0.3], 0.1, 0.04),
};
const HOLDS = [
  ['slab', 'ground', 'mortar', [0, 0, 0], DOWN, 2, 160000, 220000],
  ['slab', 'rock', 'mortar', [-0.8, 0.202, -0.3], UP, 0.16, 12800, 17600],
  ['slab', 'post/0', 'weight', [0, 0.2, -0.3], UP, 0.01, 0, 0],
  ['slab', 'post/1', 'weight', [0, 0.2, 0.3], UP, 0.01, 0, 0],
  ['slab', 'prop', 'weight', [0.7, 0.2, -0.1], UP, 0.01, 0, 0],
  ['slab', 'drum', 'weight', [-0.3, 0.2, 0.3], UP, ROUND * 0.01, 0, 0],
  ['slab', 'wedge', 'mortar', [0.5, 0.2, 0.3], UP, 0.08, 6400, 8800],
  ['post/0', 'beam', 'iron nail', [0, 1.2, -0.3], UP, 0.01, 1000, 1600],
  ['post/1', 'beam', 'iron nail', [0, 1.2, 0.3], UP, 0.01, 1000, 1600],
  ['beam', 'floor/0', 'iron nail', [0, 1.3, -0.1], UP, 0.02, 1000, 1600],
  ['beam', 'floor/1', 'iron nail', [0, 1.3, 0.103], UP, 0.02, 1000, 1600],
  ['prop', 'more', 'iron nail', [0.7, 1.3, -0.1], UP, 0.01, 1000, 1600],
  ['floor/0', 'floor/1', 'seam', [0, 1.32, 0.0015], [0, 0, 1], 0.04, 4, 4],
  ['wedge', 'tile', 'weight', [0.5, 0.35, 0.3], [0.6, 0.8, 0], 0.03, 0, 0],
];

test('a small model: every fastening, nothing extra, nothing missing', () => {
  const model = made(SMALL);
  for (const expected of HOLDS) one(model, expected);
  const pairs = (list) => list.map(([a, b]) => [a, b].sort().join(' on ')).sort();
  assert.deepEqual(pairs(model.fastenings.map((f) => [f.a, f.b])), pairs(HOLDS));
  // Slab 1000, rock 120, posts 14.4, beam 6.48, prop 7.92, floor 11.52, more 2.292, drum 6.409 (pi * 0.1^2 * 0.4 * 510), wedge 30, tile 0.864.
  assert.ok(about(model.mass, 1199.885, 1e-3), `${model.mass} kg`);
  // "2 floor, each on 1 beam, by iron nail", in whatever words.
  assert.ok(model.said.some((line) => ['2', 'floor', 'beam', 'iron nail'].every((word) => line.includes(word))), model.said.join('\n'));
});

test('cooked twice it is the same text, and that holds the fastenings', () => {
  const { text, fastenings } = made(SMALL);
  assert.equal(made(SMALL).text, text);
  const written = text.slice(text.search(/\bfastenings:/));
  const all = (pattern) => [...written.matchAll(pattern)].map((m) => m[1]);
  assert.deepEqual(all(/\ba:\s*"([^"]*)"/g), fastenings.map((f) => f.a));
  assert.deepEqual(all(/\bb:\s*"([^"]*)"/g), fastenings.map((f) => f.b));
  assert.deepEqual(all(/\bby:\s*"([^"]*)"/g), fastenings.map((f) => f.by));
  for (const word of ['area', 'pull', 'slide']) {
    const numbers = all(new RegExp(`\\b${word}:\\s*([-+.\\de]+)`, 'g')).map(Number);
    assert.equal(numbers.length, HOLDS.length, word);
    for (const [i, n] of numbers.entries()) assert.ok(about(n, fastenings[i][word]), `${word} ${n}, not ${fastenings[i][word]}`);
  }
  for (const word of ['at', 'toward']) {
    const places = all(new RegExp(`\\b${word}:\\s*\\(([^)]*)\\)`, 'g')).map((t) => t.split(',').map(Number));
    assert.equal(places.length, HOLDS.length, word);
    for (const [i, p] of places.entries()) assert.ok(near(p, fastenings[i][word]), `${word} ${p}, not ${fastenings[i][word]}`);
  }
});

test('faces: what lies askew, a little apart, or tilted', () => {
  const low = box([0, 0, -0.25], [1, 0.2, 0.25]);
  // Together from 0.7 to 1 along X and from -0.05 to 0.25 along Z.
  one(made({ low, high: box([0.7, 0.2, -0.05], [1.7, 0.4, 0.45]) }), ['low', 'high', 'mortar', [0.85, 0.2, 0.1], UP, 0.09, 7200, 9900]);
  // 4 mm apart touch, and so do 5 mm exactly. `at` is half-way.
  for (const apart of [0.004, 0.005]) {
    one(made({ low, high: box([0, 0.2 + apart, -0.25], [1, 0.4, 0.25]) }), ['low', 'high', 'mortar', [0.5, 0.2 + apart / 2, 0], UP, 0.5, 40000, 55000]);
    one(made({ low, next: box([1 + apart, 0, -0.25], [2, 0.1, 0.25]) }), ['low', 'next', 'mortar', [1 + apart / 2, 0.05, 0], [1, 0, 0], 0.05, 4000, 5500]);
  }
  // The underside rises 1 cm on 1 m, so half of it is at most 5 mm up: 0.5 x 0.4 m, 1.25 mm high in the middle.
  const tilted = { block: [[0, 0], [1, 0.01], [1, 0.3], [0, 0.3]], at: [0, 0.2, 0], thick: 0.4, ...stone };
  one(made({ low, tilted }), ['low', 'tilted', 'mortar', [0.25, 0.20125, 0], UP, 0.2, 16000, 22000], { place: 1.5e-3, way: 0.011 });
});

test('faces: too small, or only corner to corner', () => {
  // Side by side, 0.1 m high and a sliver wide: 0.2 cm2 is no face, 0.5 cm2 is one.
  const beside = (wide) => made({ left: box([0, 0, 0], [1, 0.1, 0.1]), right: box([1, 0, 0.1 - wide], [2, 0.1, 0.3]) });
  none(beside(0.0002), 'left', 'right');
  assert.equal(faces(beside(0.0005), 'left', 'right').length, 1);
  const stairs = made({ low: box([0, 0, 0], [1, 0.2, 0.5]), high: box([1, 0.2, 0], [2, 0.4, 0.5]), under: box([1.5, 0, 0], [2.5, 0.2, 0.5]) });
  none(stairs, 'low', 'high');
  none(stairs, 'low', 'under');
  one(stairs, ['under', 'high', 'mortar', [1.75, 0.2, 0.25], UP, 0.25, 20000, 27500]);
});

test('faces: two solids of one piece in one plane are one face', () => {
  // The mast lies along X, 1 m thick to its corners, and one of its corners is right below. So its sides lean by 11.25
  // degrees, are 0.39 m wide, and their middles are 0.9808 m from the axis. The chock holds 0.2 m of one side, from
  // 0.5 to 1.5 along X: half under the first stretch, half under the second.
  const s = Math.sin(Math.PI / 16), c = Math.cos(Math.PI / 16), y = 1.3 - c * c, z = c * s;
  const chock = { block: [[-z - 0.1 * c, 0], [-z + 0.1 * c, 0], [-z + 0.1 * c, y - 0.1 * s], [-z - 0.1 * c, y + 0.1 * s]], at: [1, 0, 0], along: [1, 0, 0], thick: 1, ...stone };
  const mast = { turned: [[0, 1], [1, 1], [2, 1]], at: [0, 1.3, 0], along: [1, 0, 0], ...pine };
  one(made({ chock, mast }), ['chock', 'mast', 'weight', [1, y, z], [0, c, -s], 0.2, 0, 0]);
});

test('the ground holds only what stands on it', () => {
  const pieces = { low: box([0, 0.004, 0], [1, 0.2, 0.5]), plank: stick([0, 0.22, 0.25], [1, 0.22, 0.25], 0.2, 0.04), log: stick([0, 0.05, 2], [1, 0.05, 2], 0.2, 0.1) };
  const model = made(pieces);
  one(model, ['low', 'ground', 'mortar', [0.5, 0.002, 0.25], DOWN, 0.5, 40000, 55000]);
  one(model, ['log', 'ground', 'weight', [0.5, 0, 2], DOWN, 0.2, 0, 0]);
  none(model, 'plank', 'ground');
  const loose = made({ low: pieces.low, high: box([0, 0.2, 0], [1, 0.4, 0.5]) }, { stands: 'loose' });
  assert.equal(loose.stands, 'loose');
  assert.equal(loose.fastenings.length, 1);
  one(loose, ['low', 'high', 'mortar', [0.5, 0.2, 0.25], UP, 0.5, 40000, 55000]);
});

test('what a face means goes by the material and its grain', () => {
  const turned = (degrees) => ({ ...oak, grain: [Math.cos(degrees * Math.PI / 180), 0, Math.sin(degrees * Math.PI / 180)] });
  const upright = { ...pine, grain: UP }, steel = { of: 'mild-steel', look: 'iron' };
  for (const [low, high, by, pull, slide] of [
    [turned(0), turned(90), 'iron nail', 1000, 1600],
    [turned(0), turned(50), 'iron nail', 1000, 1600],
    [turned(0), turned(40), 'seam', 40, 40],
    // Grain has no front and back.
    [turned(0), turned(180), 'seam', 40, 40],
    [turned(0), turned(130), 'iron nail', 1000, 1600],
    [turned(0), upright, 'iron nail', 1000, 1600],
    [upright, upright, 'weight', 0, 0],
    [turned(0), oak, 'weight', 0, 0],
    [turned(0), stone, 'weight', 0, 0],
    [stone, turned(0), 'weight', 0, 0],
    [steel, turned(0), 'weight', 0, 0],
    [steel, stone, 'weight', 0, 0],
  ]) one(made({ low: box([0, 0, 0], [1, 0.2, 0.4], low), high: box([0, 0.2, 0], [1, 0.4, 0.4], high) }), ['low', 'high', by, [0.5, 0.2, 0.2], UP, 0.4, pull, slide]);
  const ends = made({ one: stick([0, 0.05, 0], [1, 0.05, 0], 0.1, 0.1), two: stick([1, 0.05, 0], [2, 0.05, 0], 0.1, 0.1) });
  assert.deepEqual(ends.fastenings.map((f) => [f.a, f.b]), [['one', 'ground'], ['two', 'ground']]);
});

/** Two posts of 0.1 by 0.1 and a beam on both: each of its two faces is 0.01 m2. */
const STAND = { post: { ...stick([0, 0, 0], [0, 1, 0], 0.1, 0.1), row: { count: 2, step: [1, 0, 0] } }, beam: stick([-0.05, 1.05, 0], [1.05, 1.05, 0], 0.1, 0.1) };

test('held: later lines overrule earlier ones, and those the table', () => {
  const holds = (held, ...expected) => {
    const model = made(STAND, { held });
    const found = [['post/0', 'beam'], ['post/1', 'beam'], ['post/0', 'ground'], ['post/1', 'ground']]
      .map(([a, b]) => faces(model, a, b).map((f) => [f.by, f.pull, f.slide]));
    for (const [i, list] of found.entries()) {
      const at = `${JSON.stringify(held)}, face ${i}: ${JSON.stringify(list)}`;
      assert.equal(list.length, expected[i] ? 1 : 0, at);
      if (expected[i]) assert.ok(list[0][0] === expected[i][0] && about(list[0][1], expected[i][1]) && about(list[0][2], expected[i][2]), at);
    }
  };
  const nail = ['iron nail', 1000, 1600], lies = ['weight', 0, 0];
  holds([], nail, nail, lies, lies);
  holds([{ a: 'post', b: 'beam', by: 'iron nail', count: 3 }], ['iron nail', 1500, 2400], ['iron nail', 1500, 2400], lies, lies);
  holds([{ a: 'beam', b: 'post/1', by: 'peg' }], nail, ['peg', 1000, 5000], lies, lies);
  holds([{ a: 'beam', b: 'post/1', by: 'peg', count: 2 }], nail, ['peg', 2000, 10000], lies, lies);
  holds([{ a: 'post/0', b: 'beam', by: 'mortar' }], ['mortar', 800, 1100], nail, lies, lies);
  holds([{ a: 'post', b: 'ground', by: 'dug in', pull: 2000, slide: 9000 }], nail, nail, ['dug in', 2000, 9000], ['dug in', 2000, 9000]);
  holds([{ a: 'post/0', b: 'beam', by: 'nothing' }], null, nail, lies, lies);
  const all = { a: 'post', b: 'beam', by: 'peg' }, last = { a: 'post/1', b: 'beam', by: 'weight' };
  holds([all, last], ['peg', 1000, 5000], lies, lies, lies);
  holds([last, all], ['peg', 1000, 5000], ['peg', 1000, 5000], lies, lies);
  holds([{ ...all, by: 'nothing' }, { ...all, a: 'post/0' }], ['peg', 1000, 5000], null, lies, lies);
  // Between the pieces of one entry.
  const floor = { ...stick([0, 0.02, 0], [1, 0.02, 0], 0.2, 0.04), row: { count: 3, step: [0, 0, 0.2] } };
  const pegged = made({ floor }, { held: [{ a: 'floor', b: 'floor', by: 'peg' }] });
  for (const [i, z] of [[0, 0.1], [1, 0.3]]) one(pegged, [`floor/${i}`, `floor/${i + 1}`, 'peg', [0.5, 0.02, z], [0, 0, 1], 0.04, 1000, 5000]);
  one(pegged, ['floor/0', 'ground', 'weight', [0.5, 0, 0], DOWN, 0.2, 0, 0]);
});

test('held: refused where nothing matches, or a word or number is wrong', () => {
  const fine = { a: 'post', b: 'beam', by: 'dug in', pull: 1, slide: 1 };
  const without = (line, word) => Object.fromEntries(Object.entries(line).filter(([key]) => key !== word));
  made(STAND, { held: [fine] });
  for (const [line, words] of [
    [{ a: 'post/0', b: 'post/1', by: 'peg' }, /post\/0[^]*post\/1/],
    [{ a: 'beam', b: 'ground', by: 'peg' }, /beam[^]*ground/],
    [{ ...fine, a: 'post/2' }, /post\/2/],
    [{ ...fine, b: 'baem' }, /baem/],
    [{ ...fine, puls: 1 }, /puls/],
    [without(fine, 'b'), /\bb\b/],
    [without(fine, 'by'), /\bby\b/],
    [without(fine, 'pull'), /pull/],
    [without(fine, 'slide'), /slide/],
    [{ ...fine, pull: -1 }, /pull/],
    [{ ...fine, slide: '1' }, /slide/],
    [{ a: 'post', b: 'beam', by: 'peg', count: 0 }, /count/],
    [{ a: 'post', b: 'beam', by: 'peg', count: 1.5 }, /count/],
    [{ a: 'post', b: 'beam', by: 'peg', let_in: 'yes' }, /let_in/],
  ]) refused(file(STAND, { held: [line] }), words);
  refused(file(STAND, { held: fine }), /held/);
});

test('held: what is let in may be stuck, and `nothing` allows a gap', () => {
  const { pieces } = JSON.parse(read('broken/stuck-tenon.build.json'));
  const pegged = faces(made(pieces, { held: [{ a: 'rail', b: 'post', by: 'peg', let_in: true }] }), 'rail', 'post');
  assert.ok(pegged.length > 0);
  for (const f of pegged) assert.deepEqual([f.by, f.pull, f.slide], ['peg', 1000, 5000]);
  refused(file(pieces, { held: [{ a: 'rail', b: 'post', by: 'peg' }] }), /stuck in each other/, ['rail', 'post']);
  const apart = JSON.parse(read('broken/gap.build.json')).pieces;
  none(made(apart, { held: [{ a: 'left', b: 'right', by: 'nothing' }] }), 'left', 'right');
});

test('the wall: each stone is held as a simple reckoning for boxes says', () => {
  const text = read('../wall.build.json'), model = build(text);
  const stones = lay(text).pieces.map(({ name, solid: [{ box: { at, turn: [x, y, z, w], half } }] }) => {
    // Only quarter turns about Y here: then X and Z change places.
    assert.ok(Math.abs(x) + Math.abs(z) < 1e-6 && (Math.abs(y) < 1e-6 || Math.abs(Math.abs(y) - Math.abs(w)) < 1e-6), name);
    const h = Math.abs(y) < 1e-6 ? half : [half[2], half[1], half[0]];
    return { name, low: at.map((v, i) => v - h[i]), high: at.map((v, i) => v + h[i]) };
  });
  const expected = [], unit = (axis, sign) => [0, 1, 2].map((i) => (i === axis ? sign : 0));
  const add = (a, b, at, toward, area) => expected.push([a, b, 'mortar', at, toward, area, 80000 * area, 110000 * area]);
  for (const [i, a] of stones.entries()) {
    const wide = a.high.map((v, n) => v - a.low[n]), middle = a.high.map((v, n) => (v + a.low[n]) / 2);
    if (a.low[1] < 0.005) add(a.name, 'ground', [middle[0], a.low[1] / 2, middle[2]], DOWN, wide[0] * wide[2]);
    for (const b of stones.slice(i + 1)) {
      const from = a.low.map((v, n) => Math.max(v, b.low[n])), to = a.high.map((v, n) => Math.min(v, b.high[n])), both = to.map((v, n) => v - from[n]);
      for (const axis of [0, 1, 2]) {
        const [u, v] = [0, 1, 2].filter((n) => n !== axis), area = both[u] * both[v];
        if (both[u] <= 0 || both[v] <= 0 || area < 0.25e-4 || both[axis] > 1e-6 || both[axis] < -0.005 - 1e-9) continue;
        add(a.name, b.name, from.map((c, n) => (c + to[n]) / 2), unit(axis, a.low[axis] < b.low[axis] ? 1 : -1), area);
      }
    }
  }
  // Three neighbours or more for most of them.
  assert.ok(expected.length > 2 * stones.length, `${expected.length} for ${stones.length} stones`);
  for (const e of expected) one(model, e);
  assert.equal(model.fastenings.length, expected.length);
  const volume = stones.reduce((sum, { low, high }) => sum + high.map((v, i) => v - low[i]).reduce((p, q) => p * q), 0);
  assert.ok(about(model.mass, volume * 2500, 1e-3), `${model.mass} kg, not ${volume * 2500}`);
});

/** Each small broken model: the words and names of its message, and the one change that mends it. */
const BROKEN = {
  count: [/\bcount\b/, ['post'], ['pieces.post.row.count', 4]],
  size: [/\bsize\b/, [], ['pieces.plank.stick.1.0', 1]],
  weighs: [/\bweighs\b/, [], ['pieces.bale.of', 'pine']],
  stuck: [/stuck in each other/, ['stone', 'pebble'], ['pieces.pebble.at.0', 1]],
  'stuck-tenon': [/stuck in each other/, ['post', 'rail'], ['held', [{ a: 'rail', b: 'post', by: 'peg', let_in: true }]]],
  gap: [/\bgap\b/, ['left', 'right'], ['pieces.right.at.0', 0]],
  'gap-ground': [/\bgap\b/, ['leg', 'ground'], ['pieces.leg.stick.0.1', 0]],
  hangs: [/hangs in the air/, ['stone'], ['pieces.stone.at.1', 0.2]],
  'hangs-seam': [/hangs in the air/, ['floor/1'], ['pieces.beam.stick.1.2', 0.3]],
  'hangs-under': [/hangs in the air/, ['lump'], ['pieces.lump.stick.0.1', 0]],
  'hangs-nails': [/hangs in the air/, ['load'], ['held', [{ a: 'load', b: 'beam', by: 'iron nail', count: 4 }]]],
  'hangs-loose': [/hangs in the air/, ['small/'], ['pieces.small.at.0', 0]],
  closed: [/not closed/, [], ['pieces.lid.wide', 0.5]],
  'closed-hole': [/not closed/, [], ['pieces.patch.stick.1.1', 0.5]],
  'closed-loose': [/not closed/, [], ['stands', 'ground']],
  costs: [/\bcosts\b/, [], ['pieces.post.row.count', 2]],
  'costs-fastenings': [/\bcosts\b/, [], ['pieces.post.row.count', 2]],
  'costs-bytes': [/\bcosts\b/, [], ['expect.most.bytes', 100000]],
};
function changed(text, path, value) {
  const model = JSON.parse(text), steps = path.split('.'), last = steps.pop();
  steps.reduce((part, step) => part[step], model)[last] = value;
  return JSON.stringify(model);
}
test('every small broken model is refused for its one fault, and passes without it', async (t) => {
  assert.deepEqual(readdirSync(new URL('broken/', import.meta.url)).sort(), Object.keys(BROKEN).map((name) => `${name}.build.json`).sort());
  for (const [name, [words, names, [path, value]]] of Object.entries(BROKEN)) {
    await t.test(name, () => {
      const text = read(`broken/${name}.build.json`);
      refused(text, words, names);
      // Where, how much or how many.
      refused(text, /\d/);
      build(changed(text, path, value));
    });
  }
});

test('only the first kind of fault is told', () => {
  const model = {
    name: 'try', stands: 'ground',
    pieces: {
      sound: { ...box([0, 0, 0], [1, 1, 1]), row: { count: 2, step: [0, 0, 8] } },
      stuck: box([0.5, 0, 0], [1.5, 1, 1]),
      apart: { ...box([3, 0, 0], [4, 1, 1]), row: { count: 2, step: [1.012, 0, 0] } },
      high: box([0, 3, 0], [1, 4, 1]),
    },
    expect: { count: { sound: 3 }, size: [[20, 30], [20, 30], [20, 30]], closed: { from: [[7, 5, 5]], openings: [] }, most: { pieces: 1 } },
  };
  for (const [words, part, name] of [
    [/\bcount\b/, 'expect', 'count'], [/\bsize\b/, 'expect', 'size'], [/stuck in each other/, 'pieces', 'stuck'], [/\bgap\b/, 'pieces', 'apart'],
    [/hangs in the air/, 'pieces', 'high'], [/not closed/, 'expect', 'closed'], [/\bcosts\b/, 'expect', 'most'],
  ]) {
    refused(JSON.stringify(model), words);
    delete model[part][name];
  }
  build(JSON.stringify(model));
});

test('size, weight, count and cost: one number, or from least to most', () => {
  const post = { ...stick([0, 0, 0], [0, 1, 0], 0.1, 0.1), row: { count: 3, step: [1, 0, 0] } };
  // Three of 0.01 m3, 720 kg/m3.
  const good = { count: { post: [3, 4] }, mass: [21.5, 21.7], size: [[2.05, 2.15], [0.95, 1.05], [0.05, 0.15]], most: { pieces: 3, fastenings: 3, bytes: 100000 } };
  made({ post }, { expect: good });
  made({ post }, { expect: { count: { post: 3 } } });
  made({ post }, { expect: {} });
  for (const [expect, words] of [
    [{ count: { post: [4, 5] } }, /\bcount\b/], [{ count: { post: [1, 2] } }, /\bcount\b/], [{ count: { post: 2 } }, /\bcount\b/],
    [{ mass: [21.7, 30] }, /\bweighs\b/], [{ mass: [10, 21.5] }, /\bweighs\b/],
    [{ size: [[2.05, 2.15], [1.05, 2], [0.05, 0.15]] }, /\bsize\b/], [{ size: [[2.05, 2.15], [0.95, 1.05], [0.01, 0.05]] }, /\bsize\b/],
    [{ cuont: { post: 3 } }, /cuont/], [{ most: { peices: 3 } }, /peices/],
  ]) refused(file({ post }, { expect }), words);
});

test('weight, also of a turned piece', () => {
  // A real cylinder of 1 m with radius 0.2. Then 1 m down to 0.1, with 16 sides: (A + a + sqrt(A a)) / 3 of its length.
  const spar = { turned: [[0, 0.2], [1, 0.2], [2, 0.1]], at: [0, 0, 0], along: UP, ...oak };
  const kg = 720 * (Math.PI * 0.04 + ROUND * (0.04 + 0.01 + 0.02) / 3);
  assert.ok(Math.abs(kg - 141.911) < 0.01);
  const { mass } = made({ spar, stone: box([2, 0, 0], [3, 1, 0.5]) });
  assert.ok(about(mass, 1250 + kg, 1e-3), `${mass} kg`);
});

test('stuck from a tenth on, a gap from 5 to 20 mm', () => {
  const two = (x) => file({ left: box([0, 0, 0], [1, 0.5, 0.5]), right: box([x, 0, 0], [x + 1, 0.5, 0.5]) });
  for (const x of [0.95, 0.91, 1, 1.004, 1.021, 1.5]) build(two(x));
  for (const x of [0.89, 0.5, 0]) refused(two(x), /stuck in each other/, ['left', 'right']);
  for (const x of [1.006, 1.019]) refused(two(x), /\bgap\b/, ['left', 'right']);
});

const steel = { of: 'mild-steel', look: 'iron' };

test('what lies between two pieces parts them', () => {
  // Posts to 1 m, a board of 15 mm on them, and on that a beam across.
  const post = stick([0, 0, 0], [0, 1, 0], 0.1, 0.1), beam = stick([-0.5, 1.065, 0], [0.5, 1.065, 0], 0.1, 0.1);
  const board = stick([0, 1.0075, -0.2], [0, 1.0075, 0.2], 0.1, 0.015);
  refused(file({ post, beam }), /a gap of 15 mm/, ['post', 'beam']);
  const held = made({ post, board, beam });
  none(held, 'post', 'beam');
  one(held, ['post', 'board', 'iron nail', [0, 1, 0], UP, 0.01, 1000, 1600]);
  one(held, ['board', 'beam', 'iron nail', [0, 1.015, 0], UP, 0.01, 1000, 1600]);
  // A narrower one does as well. One beside the two doesn't.
  none(made({ post, board: { ...board, wide: 0.04 }, beam }), 'post', 'beam');
  refused(file({ post, board: stick([-0.3, 1.0075, -0.2], [-0.3, 1.0075, 0.2], 0.1, 0.015), beam }), /a gap of 15 mm/, ['post', 'beam']);
  // Two boards, each thin enough that one alone would leave a gap to the far side.
  const low = { ...stick([0, 1.00375, -0.2], [0, 1.00375, 0.2], 0.1, 0.0075) }, high = { ...stick([0, 1.01125, -0.2], [0, 1.01125, 0.2], 0.1, 0.0075) };
  none(made({ post, low, high, beam }), 'post', 'beam');
  refused(file({ post, low, beam }), /a gap of 7.5 mm/, ['low', 'beam']);
});

test('no fastening goes straight through a thin plate', () => {
  const below = box([0, 0, 0], [0.4, 0.3, 0.4]), above = box([0, 0.304, 0], [0.4, 0.6, 0.4]), plate = (x) => box([0, 0.3, 0], [x, 0.304, 0.4], steel);
  const all = made({ below, plate: plate(0.4), above });
  none(all, 'below', 'above');
  one(all, ['below', 'plate', 'weight', [0.2, 0.3, 0.2], UP, 0.16, 0, 0]);
  // Beside a smaller one there is mortar where there is no plate.
  one(made({ below, plate: plate(0.1), above }), ['below', 'above', 'mortar', [0.25, 0.302, 0.2], UP, 0.12, 9600, 13200]);
  // So it is on the ground.
  const lifted = made({ plate: box([0, 0, 0], [0.4, 0.004, 0.4], steel), stone: box([0, 0.004, 0], [0.4, 0.3, 0.4]) });
  none(lifted, 'stone', 'ground');
});

test('a face of exactly 5 by 5 mm counts, wherever it lies', () => {
  for (const x of [0, 0.1, 0.3, 0.7, 1.1]) for (const z of [0, 0.3, 0.9]) {
    const model = made({ one: box([x, 0, z], [x + 0.2, 0.2, z + 0.2]), other: box([x + 0.195, 0, z + 0.2], [x + 0.395, 0.005, z + 0.4]) });
    assert.equal(faces(model, 'one', 'other').length, 1, `at ${x}, ${z}`);
    none(made({ one: box([x, 0, z], [x + 0.2, 0.2, z + 0.2]), other: box([x + 0.1951, 0, z + 0.2], [x + 0.395, 0.0049, z + 0.4]) }), 'one', 'other');
  }
});

test('edge over edge, crossing: as far apart as the edges are', () => {
  // Square beams that stand on an edge, 0.1 m from the middle to each edge, one over the other.
  const edge = (y, along) => ({ block: [[0, -0.1], [0.1, 0], [0, 0.1], [-0.1, 0]], at: [0, y, 0], along, thick: 1, ...stone });
  const two = (apart, more) => file({ low: edge(0.1, [0, 0, 1]), high: edge(0.3 + apart, [1, 0, 0]) }, more);
  refused(two(0.01), /a gap of 10 mm/, ['low', 'high']);
  // Where |x| + |z| <= 5 mm they are at most 5 mm apart: 50 mm2.
  const on = build(two(0));
  one(on, ['low', 'high', 'mortar', [0, 0.2, 0], UP, 5e-5, 4, 5.5]);
});

test('a loose thing is held only by what bears the lighter part', () => {
  // Two planks side by side, 2 m long: 0.06 m2 of seam bears 6 N, and each weighs 0.018 m3 of pine.
  const plank = { ...stick([0, 0, -1], [0, 0, 1], 0.3, 0.03, pine), row: { count: 2, step: [0.3, 0, 0] } }, loose = { stands: 'loose' };
  refused(file({ plank }, loose), /hangs in the air/, ['plank/1']);
  // A batten across, nailed to both.
  made({ plank, batten: stick([-0.1, 0.03, 0], [0.4, 0.03, 0], 0.1, 0.03, pine) }, loose);
});

test('what holds a piece up: mortar at its side, nails from above, a slope that looks up enough', () => {
  const tower = box([0, 0, 0], [0.5, 2, 0.5]);
  // 312 kg at 0.25 m2 of mortar. Then a second stone out from the first.
  made({ tower, out: box([0.5, 1, 0], [1, 1.5, 0.5]), further: box([1, 1, 0], [1.5, 1.5, 0.5]) });
  // Falls `high` on `wide`, so it looks up by 37 degrees, then by 23.
  const leaning = (wide, high) => {
    const long = Math.hypot(wide, high), [x, y] = [wide / 2 + 0.02 * high / long, high / 2 + 0.02 * wide / long], [dx, dy] = [0.1 * wide / long, 0.1 * high / long];
    return file({ wedge: { block: [[0, 0], [wide, 0], [0, high]], at: [0, 0, 0], thick: 0.2, ...stone }, tile: stick([x - dx, y + dy, 0], [x + dx, y - dy, 0], 0.1, 0.04) });
  };
  assert.equal(faces(build(leaning(0.3, 0.4)), 'wedge', 'tile').length, 1);
  refused(leaning(0.25, 0.6), /hangs in the air/, ['tile']);
});

test('closed: 4 mm is shut, and a named opening may be open', () => {
  const text = read('broken/closed.build.json');
  build(changed(text, 'pieces.lid.wide', 0.496));
  const slot = { name: 'slot', from: [-0.03, 0.49, -0.51], to: [0.03, 0.61, 0.51] };
  build(changed(text, 'expect.closed.openings', [slot]));
  refused(changed(text, 'expect.closed.openings', [{ ...slot, from: [0.2, 0.49, -0.51], to: [0.3, 0.61, 0.51] }]), /not closed/);
  // A hut whose front is a wall in courses, 1.016 m high, with a window in it.
  const hut = {
    front: { courses: { path: [[0, 0], [2, 0]], rows: 5, stone: [0.4, 0.2], gap: 0.004, openings: [{ name: 'window', stretch: 0, from: 0.8, to: 1.2, rows: [2, 3] }] }, thick: 0.2, ...stone },
    left: box([0, 0, 0.1], [0.2, 1.016, 1.5]), right: box([1.8, 0, 0.1], [2, 1.016, 1.5]), back: box([0.2, 0, 1.3], [1.8, 1.016, 1.5]),
    roof: box([0, 1.016, -0.1], [2, 1.2, 1.5]),
  };
  const expect = { closed: { from: [[1, 0.5, 0.7]], openings: [] } };
  made(hut, { expect });
  const { back, ...open } = hut;
  refused(file(open, { expect }), /not closed/);
});
