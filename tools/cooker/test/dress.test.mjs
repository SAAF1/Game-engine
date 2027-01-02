// Craft and age. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { draw } from '../src/draw.mjs';
import { build, lay } from '../src/pieces.mjs';
import { newIO } from '../src/read.mjs';
import { dress } from '../src/dress.mjs';
import { refused } from './helpers.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url));
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
/** So many posts, a metre apart, the first one's middle at [0, 0.5, z]. */
const posts = (count, more = {}, z = 0) => ({ stick: [[0, 0, z], [0, 1, z]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar', ...(count > 1 && { row: { count, step: [1, 0, 0] } }), ...more });
const wall = (long, rows, more = {}) => ({ courses: { path: [[0, 0], [long, 0]], rows, stone: [0.6, 0.246], gap: 0.004 }, thick: 0.3, of: 'stone', look: 'stone', ...more });
function dressed(text) {
  const { pieces } = lay(text), list = dress(text, pieces);
  assert.equal(list.length, pieces.length);
  return list.map((one, i) => ({ ...one, piece: pieces[i] }));
}
const loads = (list) => [...new Set(list.map((d) => d.load))];
/** Each load's shade, in the order in which the list comes to them. All of a load have to share it. */
function shades(list) {
  const found = new Map();
  for (const { load, shade } of list) {
    assert.ok(Number.isInteger(shade) && shade >= 0 && shade <= 255, `shade ${shade}`);
    assert.equal(shade, found.get(load) ?? shade, `${load} has two shades`);
    found.set(load, shade);
  }
  return found;
}

const CRAFT = { machine: 0, trade: 128, rough: 255 }, AGE = { new: 0, used: 85, weathered: 170, ruin: 255 };
test('each word has its byte, and nothing said is trade and used', () => {
  for (const [word, byte] of Object.entries(CRAFT)) for (const d of dressed(file({ post: posts(3) }, { craft: word }))) assert.deepEqual([d.craft, d.age], [byte, 85], word);
  for (const [word, byte] of Object.entries(AGE)) for (const d of dressed(file({ post: posts(3, { age: word }) }))) assert.deepEqual([d.craft, d.age], [128, byte], word);
  for (const d of dressed(file({ post: posts(3) }))) assert.deepEqual([d.craft, d.age], [128, 85]);
});

test("an entry's word counts before the model's, each of the two by itself", () => {
  const list = dressed(file({ a: posts(2), b: posts(2, { craft: 'machine' }, 2), c: posts(2, { age: 'new' }, 4), d: posts(2, { craft: 'trade', age: 'used' }, 6) }, { craft: 'rough', age: 'ruin' }));
  const hand = { a: [255, 255], b: [0, 255], c: [255, 0], d: [128, 85] };
  for (const d of list) assert.deepEqual([d.craft, d.age], hand[d.piece.entry], d.piece.name);
});

test('as many loads as the text says, none of them empty or shared by two entries', () => {
  // Pieces, settings, loads by hand.
  const hand = [
    [1, {}, 1], [7, {}, 1], [8, {}, 2], [24, {}, 2], [48, {}, 2], [49, {}, 3], [72, {}, 3], [73, {}, 4],
    [8, { craft: 'machine' }, 1], [24, { craft: 'machine' }, 1], [25, { craft: 'machine' }, 2], [8, { craft: 'rough' }, 2],
    [100, { load: 30 }, 4], [90, { load: 30 }, 3], [7, { load: 1 }, 7], [7, { load: 3 }, 3], [7, { load: 1000 }, 1], [20, { load: 1000 }, 2], [20, { load: 1000, craft: 'machine' }, 1],
  ];
  for (const [count, more, want] of hand) {
    const found = loads(dressed(file({ post: posts(count, more) })));
    assert.equal(found.length, want, `${count} pieces, ${JSON.stringify(more)}`);
    for (const load of found) assert.match(load, /^post\/\d+$/);
  }
  assert.equal(loads(dressed(file({ post: posts(20) }, { craft: 'machine' }))).length, 1, "the model's craft counts too");
  assert.equal(loads(dressed(file({ post: posts(20, { craft: 'trade' }) }, { craft: 'machine' }))).length, 2, "but not before the entry's");
  const two = dressed(file({ a: posts(10), b: posts(10, {}, 2) }));
  for (const d of two) assert.ok(d.load.startsWith(`${d.piece.entry}/`), `${d.piece.name} is of ${d.load}`);
  assert.equal(loads(two).length, 4);
});

/** The same dice each time. */
const dice = (seed) => () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;
test('a load lies together', () => {
  for (const name of ['try', 'tower', 'barn']) {
    const text = file({ stone: wall(12, 10, { load: 25 }) }, { name }), list = dressed(text), number = new Map(list.map((d, i) => [d.piece.name, i]));
    const sides = build(text).fastenings.filter((f) => f.b !== 'ground').map((f) => [number.get(f.a), number.get(f.b)]);
    assert.ok(sides.length > 2 * list.length, 'a stone has about six neighbours');
    const share = (of) => sides.filter(([a, b]) => of[a] === of[b]).length / sides.length;
    const own = list.map((d) => d.load), roll = dice(7), mixed = [];
    for (let round = 0; round < 200; round++) {
      const deck = [...own];
      for (let i = deck.length - 1; i > 0; i--) deck.push(...deck.splice(Math.floor(roll() * (i + 1)), 1));
      mixed.push(share(deck));
    }
    // About nine loads: shuffled, one pair in nine is alike. In a round patch of 25 about seven in ten are, and a ragged border costs some.
    const mean = mixed.reduce((sum, v) => sum + v) / mixed.length;
    assert.ok(share(own) > 3 * mean && share(own) > Math.max(...mixed), `${name}: ${share(own)} alike, ${mean} if shuffled`);
  }
});

test('the shades of an entry are all over the range, no two alike, in no order', () => {
  for (const count of [3, 10, 33, 64]) {
    const found = [...shades(dressed(file({ post: posts(count, { load: 1 }) }))).values()], sorted = [...found].sort((a, b) => a - b);
    assert.equal(new Set(found).size, count, `${count} loads share a shade`);
    if (count < 10) continue;
    // Dice would leave a hole of over four shares among 64.
    const holes = [...sorted, 255].map((v, i) => v - (sorted[i - 1] ?? 0));
    assert.ok(Math.max(...holes) <= (3 * 256) / count, `${count} loads leave a hole of ${Math.max(...holes)}`);
    // Along the row it goes up and down: neither a ramp nor nearly one.
    const up = found.slice(1).filter((v, i) => v > found[i]).length / (count - 1);
    assert.ok(up > 0.15 && up < 0.85, `${count} loads: ${up} of the steps go up`);
  }
  for (const name of ['try', 'tower', 'barn', 'gate', 'hut']) for (const entry of ['post', 'stone', 'beam']) {
    const [a, b, ...more] = shades(dressed(file({ [entry]: posts(12) }, { name }))).values();
    assert.ok(more.length === 0 && Math.abs(a - b) >= 80, `${name}, ${entry}: ${a} and ${b}`);
  }
});

test('a repair is a load of its own and a step younger', () => {
  const near = (from, to) => ({ at: [(from + to) / 2, 0.5, 0], within: (to - from) / 2 + 0.1 });
  for (const [age, byte] of [['new', 0], ['used', 0], ['weathered', 85], ['ruin', 170]]) {
    // The second reaches 3 to 6, but 3 and 4 belong to the first.
    const list = dressed(file({ post: posts(12, { craft: 'rough' }) }, { age, repairs: [near(2, 4), near(3, 6)] }));
    list.forEach((d, i) => {
      const repair = i >= 2 && i <= 4 ? 0 : i === 5 || i === 6 ? 1 : undefined;
      if (repair === undefined) assert.match(d.load, /^post\/\d+$/);
      else assert.equal(d.load, `post/repair ${repair}`);
      assert.deepEqual([d.craft, d.age], [255, repair === undefined ? AGE[age] : byte], `${age}, post/${i}`);
    });
    assert.equal(new Set(shades(list).values()).size, loads(list).length, 'a repair has the shade of another load');
  }
  const both = dressed(file({ a: posts(4, { age: 'ruin' }), b: posts(4, {}, 0.5) }, { repairs: [{ at: [0, 0.5, 0.25], within: 0.4 }] }));
  const hit = both.filter((d) => d.load.includes('repair'));
  assert.deepEqual(hit.map((d) => [d.piece.name, d.load, d.age]), [['a/0', 'a/repair 0', 170], ['b/0', 'b/repair 0', 0]]);
  // Its middle counts, not its nearest end.
  refused(() => dressed(file({ post: posts(4) }, { repairs: [{ at: [0, 1, 0], within: 0.4 }] })), 'repairs/0 reaches no piece', /./);
  refused(() => dressed(file({ post: posts(4) }, { repairs: [near(0, 1), { at: [0, 50, 0], within: 1 }] })), 'repairs/1 reaches no piece', /./);
});

test('the same text gives the same, another name deals other loads', () => {
  const text = (name) => file({ stone: wall(12, 10) }, { name }), plain = (list) => list.map(({ piece, ...rest }) => rest);
  assert.deepEqual(plain(dressed(text('try'))), plain(dressed(text('try'))));
  // Who lies with whom, whatever the loads are called.
  const together = (list) => { const first = new Map(); return list.map((d, i) => { if (!first.has(d.load)) first.set(d.load, i); return first.get(d.load); }); };
  assert.notDeepEqual(together(dressed(text('try'))), together(dressed(text('tower'))));
});

test('a mistake is refused, and so is a setting in the wrong place', () => {
  const entry = (more) => () => dressed(file({ post: posts(4, more) })), model = (more) => () => dressed(file({ post: posts(4) }, more));
  for (const craft of ['neat', 'Rough', '', 1]) { refused(entry({ craft }), 'post', /craft/); refused(model({ craft }), 'craft', /./); }
  for (const age of ['old', 'NEW', '', 85]) { refused(entry({ age }), 'post', /age/); refused(model({ age }), 'age', /./); }
  for (const load of [0, -3, 1.5, '24']) refused(entry({ load }), 'post', /load/);
  refused(model({ load: 24 }), 'load', /./);
  const good = { at: [0, 0.5, 0], within: 0.5 };
  model({ repairs: [good] })();
  refused(entry({ repairs: [good] }), 'post', /repairs/);
  for (const bad of [good, 'all', [{ at: good.at }], [{ within: 1 }], [{ ...good, within: -1 }], [{ ...good, within: 'wide' }], [{ ...good, at: [0, 0] }], [{ ...good, at: [0, 'x', 0] }], [{ ...good, age: 'new' }], ['post']]) refused(model({ repairs: bad }), 'repairs', /./);
});

const TRIM = [{ turned: [[0, 0.06], [0.03, 0.06]], at: [3, 0.5, 1.05], along: [0, 0, 1], look: 'iron' }];
/** A wall, and a post beside it with a bolt. With `said`, all that can be said of craft and age. */
const model = (said) => file({ stone: wall(2.412, 5, said && { load: 6 }), post: { stick: [[3, 0, 1], [3, 1, 1]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar', trim: TRIM, ...(said && { craft: 'machine', age: 'ruin' }) } },
  said && { craft: 'rough', age: 'weathered', repairs: [{ at: [0.3, 0.123, 0], within: 0.35 }] });

test('solids, fastenings and weights stay', () => {
  const [plain, said] = [model(false), model(true)].map((text) => build(text));
  for (const key of ['fastenings', 'mass', 'text', 'joints']) assert.deepEqual(said[key], plain[key], key);
  assert.deepEqual(said.pieces.map((p) => [p.name, p.solid]), plain.pieces.map((p) => [p.name, p.solid]));
  assert.deepEqual(said.objects.map((o) => [o.name, o.mass, o.text]), plain.objects.map((o) => [o.name, o.mass, o.text]));
});

const NUMBER = new Map(Array.from({ length: 65536 }, (_, n) => [Math.fround((((n * 40503) % 65536) + 0.5) / 65536), n]));
function painted(text, bare = false) {
  const { pieces, stands } = lay(text), list = bare ? undefined : dress(text, pieces);
  return { pieces, list, ...draw(pieces, { stands, library, ...(list && { dress: list }) }) };
}
/** Every corner has the bytes that `want` gives for its piece. Returns the pieces seen in nodes called so. */
function bytes(document, want) {
  const seen = { hidden: new Set(), shown: new Set(), iron: new Set() };
  for (const node of document.getRoot().listNodes()) for (const primitive of node.getMesh()?.listPrimitives() ?? []) {
    const color = primitive.getAttribute('COLOR_0'), uv2 = primitive.getAttribute('TEXCOORD_1'), name = node.getName();
    assert.ok(color, `${name} has no COLOR_0`);
    assert.ok(color.getType() === 'VEC4' && color.getNormalized() && color.getArray() instanceof Uint8Array, `${name}: four normalised bytes`);
    assert.equal(color.getCount(), uv2.getCount());
    for (let i = 0; i < color.getCount(); i++) {
      const number = NUMBER.get(uv2.getElement(i, [0, 0])[0]), found = [...color.getArray().subarray(4 * i, 4 * i + 4)];
      if (String(found) !== String(want(number))) assert.fail(`${name}, corner ${i} of piece ${number}: ${found}, not ${want(number)}`);
      seen[name.includes('_hidden_') ? 'hidden' : 'shown'].add(number);
      if (name.startsWith('iron_')) seen.iron.add(number);
    }
  }
  return seen;
}

test('in the picture each piece has one colour, in every level, hidden or not, its trim too', async () => {
  const one = painted(model(true)), bare = painted(model(false), true), post = one.pieces.findIndex((p) => p.name === 'post');
  assert.ok(one.levels.length > 1, 'more levels than one, or this shows little');
  const seen = bytes(one.document, (n) => [one.list[n].shade, one.list[n].age, one.list[n].craft, 0]);
  assert.equal(seen.shown.size, one.pieces.length);
  assert.ok(seen.hidden.size > 10, 'stones in a wall hide each other');
  assert.deepEqual([...seen.iron], [post]);
  assert.deepEqual([one.list[post].age, one.list[post].craft], [255, 0]);
  // Nobody said anything: the defaults, and the middle shade.
  bytes(bare.document, () => [128, 85, 128, 0]);
  assert.deepEqual([one.triangles, one.draws], [bare.triangles, bare.draws]);
  const io = await newIO(), [a, b] = [await io.writeBinary(one.document), await io.writeBinary(painted(model(true)).document)];
  assert.ok(Buffer.from(a).equals(Buffer.from(b)), 'drawn twice, two answers');
});
