// Lumps cut into chunks. Written before the code: the answers come from the README, worked out by hand.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bodyOf } from '../src/checks.mjs';
import { build, lay } from '../src/pieces.mjs';
import { shared } from '../src/solids.mjs';
import { dot, refused, sub } from './helpers.mjs';

const STONE = { of: 'stone', look: 'stone' }, OAK = { of: 'oak', look: 'spar' };
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
/** One entry, `rock` unless told. `more` goes beside the lump. */
const rock = (lump, into, more = {}, name = 'rock') => ({ [name]: { lump: { ...lump, into }, ...STONE, ...more } });
const chunks = (...of) => lay(file(rock(...of))).pieces;
const sum = (list, of) => list.reduce((all, each) => all + of(each), 0);
const same = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room * want, `${what}: ${found}, not ${want}`);

/** The corners of a box: x changes first, then y, then z. And its twelve faces, counter-clockwise from outside. */
const box = ([x, y, z], [X, Y, Z]) => [z, Z].flatMap((c) => [y, Y].flatMap((b) => [x, X].map((a) => [a, b, c])));
const split = (quads) => quads.flatMap(([a, b, c, d]) => [[a, b, c], [a, c, d]]);
const SIDES = split([[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]]);
const turnedRound = (faces) => faces.map((face) => face.toReversed());
const CUBE = { corners: box([0, 0, 0], [1, 1, 1]) };
/** The README's own. A sixth of the box that its three edges from [0, 0, 0] span: 1 * 1 * 0.8 / 6. */
const README = { corners: [[0, 0, 0], [1, 0, 0], [0, 0, 1], [0.2, 0.8, 0.2]], faces: [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]] };
/** Lumps without dents, and their m3. */
const WHOLE = {
  cube: [CUBE, 1],
  'box by faces': [{ corners: box([-1, 0, 2], [1, 0.5, 3]), faces: SIDES }, 1],
  'a corner inside is none': [{ corners: [[0.4, 0.5, 0.6], ...CUBE.corners] }, 1],
  readme: [README, 0.8 / 6],
  // Two pyramids on a square of 2 m2, each 1 high.
  'double pyramid': [{ corners: [[1, 1, 0], [-1, 1, 0], [0, 2, 0], [0, 0, 0], [0, 1, 1], [0, 1, -1]] }, 4 / 3],
  'long and thin': [{ corners: box([0, 0, 0], [4, 0.1, 0.1]) }, 0.04],
  flat: [{ corners: box([0, 0, 0], [3, 0.05, 3]) }, 0.45],
};

/** An angle from above: 2 m each way, its arms 0.5 wide and 0.5 thick. */
const OUTLINE = [[0, 0], [2, 0], [2, 0.5], [0.5, 0.5], [0.5, 2], [0, 2]];
const CAP = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
const ANGLE = {
  corners: [0, 0.5].flatMap((z) => OUTLINE.map(([x, y]) => [x, y, z])),
  faces: [...turnedRound(CAP), ...CAP.map((face) => face.map((i) => i + 6)), ...split(OUTLINE.map((_, i) => [i, (i + 1) % 6, (i + 1) % 6 + 6, i + 6]))],
};
/** A cube whose top goes down to one place in its middle, `deep` below the rim. That takes deep / 3 m3. */
const dented = (deep) => ({ corners: [...CUBE.corners, [0.5, 1 - deep, 0.5]], faces: [...SIDES.filter((face) => !face.every((i) => [2, 3, 6, 7].includes(i))), [2, 6, 8], [6, 7, 8], [7, 3, 8], [3, 2, 8]] });

/** Half the sum of these is the area of a flat outline, pointing out of it. */
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const square = (ring) => ring.slice(2).reduce((all, p, i) => cross(sub(ring[i + 1], ring[0]), sub(p, ring[0])).map((v, k) => all[k] + v / 2), [0, 0, 0]);
/** m2 all round a piece. */
const skin = (body) => sum(body.parts, ({ faces }) => sum(faces, ({ ring }) => Math.hypot(...square(ring))));

test('the chunks together are as large as the lump, by corners alone or with faces', () => {
  for (const [name, [lump, volume]] of Object.entries(WHOLE)) {
    same(bodyOf({ solid: [{ hull: lump.corners }] }).volume, volume, 1e-9, `${name}, by hand`);
    for (const into of [1, 2, 14]) {
      const list = chunks(lump, into);
      assert.deepEqual(list.map((p) => p.name), into === 1 ? ['rock'] : list.map((_, i) => `rock/${i}`));
      assert.equal(list.length, into, name);
      for (const { entry, grain, of, look } of list) assert.deepEqual([entry, grain, of, look], ['rock', null, 'stone', 'stone']);
      same(sum(list, (p) => bodyOf(p).volume), volume, 1e-6, `${name} into ${into}`);
    }
  }
});

test('each chunk is one closed hull inside the lump, and no two share any of it', () => {
  for (const [name, [lump, volume]] of Object.entries(WHOLE)) {
    const list = chunks(lump, 14), bodies = list.map(bodyOf), [{ faces }] = bodyOf({ solid: [{ hull: lump.corners }] }).parts;
    list.forEach(({ solid, name: chunk }, i) => {
      assert.ok(solid.length === 1 && solid[0].hull?.length >= 4, `${name}, ${chunk}: not one hull`);
      for (const p of solid[0].hull) for (const { n, d } of faces) assert.ok(dot(n, p) <= d + 1e-6, `${name}, ${chunk}: ${p} is outside`);
      // What closes round something looks as far to one side as to the other.
      const open = bodies[i].parts[0].faces.map(({ ring }) => square(ring)).reduce((a, b) => a.map((v, k) => v + b[k]));
      assert.ok(Math.hypot(...open) < 1e-5, `${name}, ${chunk}: open by ${open} m2`);
    });
    const twice = sum(bodies, (a) => sum(bodies.slice(bodies.indexOf(a) + 1), (b) => shared(a.parts[0], b.parts[0])));
    assert.ok(twice <= 1e-6 * volume, `${name}: ${twice} m3 belong to two chunks`);
  }
});

test('no chunk is under a fifth or over three times the average', () => {
  const sized = (list, volume, what) => {
    for (const piece of list) {
      const share = bodyOf(piece).volume / (volume / list.length);
      assert.ok(share >= 0.2 - 1e-6 && share <= 3 + 1e-6, `${what}, ${piece.name}: ${share} of the average`);
    }
  };
  for (const [name, [lump, volume]] of Object.entries(WHOLE)) for (const into of [2, 3, 7, 50]) {
    for (const entry of ['rock', 'stump']) sized(chunks(lump, into, {}, entry), volume, `${name} into ${into}, ${entry}`);
    for (const grain of [[1, 0, 0], [0, 1, 0]]) sized(chunks(lump, into, { grain, ...OAK }), volume, `${name} into ${into}, grain ${grain}`);
  }
});

test('from 1 to 1000 chunks, in whole numbers', () => {
  const most = chunks(CUBE, 1000), volumes = most.map((p) => bodyOf(p).volume);
  assert.equal(most.length, 1000);
  same(sum(volumes, (v) => v), 1, 1e-6, 'a thousand');
  assert.ok(Math.min(...volumes) >= 0.0002 - 1e-9 && Math.max(...volumes) <= 0.003 + 1e-9, `${Math.min(...volumes)} to ${Math.max(...volumes)}`);
  for (const into of [0, -3, 1001, 2.5, '4', null]) refused(() => chunks(CUBE, into), 'rock', /into/);
});

test('the same text gives the same chunks, and another name others', () => {
  const solids = (list, entry) => list.filter((p) => p.entry === entry).map((p) => p.solid);
  const two = file({ ...rock(README, 14), ...rock(README, 14, {}, 'stump') }), list = lay(two).pieces;
  assert.deepEqual(lay(two).pieces, list);
  assert.notDeepEqual(solids(list, 'stump'), solids(list, 'rock'));
  // As sets too: not the same chunks in another order.
  const reach = (entry) => solids(list, entry).map((solid) => bodyOf({ solid })).map(({ low, high }) => [...low, ...high]);
  const stump = reach('stump');
  assert.ok(reach('rock').some((a) => !stump.some((b) => a.every((v, k) => Math.abs(v - b[k]) < 1e-6))), 'each chunk of the one is in the other');
});

test('with a grain they are about three times as long along it as across', () => {
  const cube = { corners: box([0, 0, 0], [2, 2, 2]) }, r = Math.SQRT1_2;
  const long = (list, way) => sum(list, ({ solid: [{ hull }] }) => { const at = hull.map((p) => dot(p, way)); return Math.max(...at) - Math.min(...at); }) / list.length;
  const ratio = (list, [along, ...across]) => (2 * long(list, along)) / sum(across, (way) => long(list, way));
  const UP = [[0, 1, 0], [1, 0, 0], [0, 0, 1]], SLANT = [[r, 0, r], [0, 1, 0], [r, 0, -r]];
  for (const ways of [UP, SLANT]) {
    const list = chunks(cube, 300, { ...OAK, grain: ways[0] }), found = ratio(list, ways);
    for (const { grain } of list) assert.ok(Math.abs(dot(grain, ways[0])) > 1 - 1e-9, `grain ${grain}`);
    assert.ok(found > 2 && found < 4.5, `${found} times as long along ${ways[0]}`);
  }
  const plain = ratio(chunks(cube, 300), UP);
  assert.ok(plain > 0.67 && plain < 1.5, `without grain ${plain}`);
});

test('what is no closed solid is refused, each with its word', () => {
  const cube = (faces, corners = CUBE.corners) => () => chunks({ corners, faces }, 4);
  chunks({ ...CUBE, faces: SIDES }, 4);
  refused(cube(SIDES.slice(1)), 'rock', /\bopen\b/);
  refused(cube(SIDES.filter((face) => !face.every((i) => [2, 3, 6, 7].includes(i)))), 'rock', /\bopen\b/);
  refused(cube([SIDES[0].toReversed(), ...SIDES.slice(1)]), 'rock', /\bopen\b/);
  refused(cube([...SIDES, SIDES[0]]), 'rock', /\bopen\b/);
  refused(cube(turnedRound(SIDES)), 'rock', /inside out/);
  refused(() => chunks({ ...README, faces: turnedRound(README.faces) }, 1), 'rock', /inside out/);
  // A wall 0.2 thick round a closed room: 1 - 0.216 m3. Three cuts can't get round that.
  const room = turnedRound(SIDES).map((face) => face.map((i) => i + 8)), corners = [...CUBE.corners, ...box([0.2, 0.2, 0.2], [0.8, 0.8, 0.8])];
  for (const into of [1, 4]) refused(() => chunks({ corners, faces: [...SIDES, ...room] }, into), 'rock', /hollow or dented/);
  for (const list of [CUBE.corners.slice(0, 3), CUBE.corners.slice(0, 4)]) refused(() => chunks({ corners: list }, 4), 'rock', /corner|plane|flat/);
  refused(cube([...SIDES.slice(1), [0, 4, 9]]), 'rock', /face/);
});

test('a dent may add a twentieth, and more chunks follow it better', () => {
  // The hull is the whole cube: 1 / (1 - 0.1 / 3) is 3.4% more, 1 / (1 - 0.2 / 3) is 7.1% more.
  same(sum(chunks(dented(0.1), 1), (p) => bodyOf(p).volume), 1, 1e-6, 'one hull over the dent');
  refused(() => chunks(dented(0.2), 1), 'rock', /hollow or dented/);
  // Cut, they can only reach over less of it.
  const few = sum(chunks(dented(0.1), 5), (p) => bodyOf(p).volume);
  assert.ok(few >= (1 - 0.1 / 3) * (1 - 1e-6) && few <= 1 + 1e-6, `${few} m3`);
  // The angle has 1.75 * 0.5 m3, its hull 2.875 * 0.5. Of many chunks only those at the inner edge reach over.
  refused(() => chunks(ANGLE, 1), 'rock', /hollow or dented/);
  const many = chunks(ANGLE, 300), all = sum(many, (p) => bodyOf(p).volume);
  assert.equal(many.length, 300);
  assert.ok(all >= 0.875 * (1 - 1e-6) && all <= 0.875 * 1.05, `${all} m3`);
});

test('`moves` and `trim` go with one chunk only', () => {
  const post = { post: { stick: [[5, 0, 0], [5, 1, 0]], wide: 0.1, thick: 0.1, ...OAK } };
  const MORE = { moves: { moves: 'free' }, trim: { trim: [{ stick: [[0.5, 1, 0.5], [0.5, 1.1, 0.5]], wide: 0.02, thick: 0.02, look: 'iron' }] } };
  for (const [word, more] of Object.entries(MORE)) {
    const text = (into) => file({ ...post, ...rock(CUBE, into, more) });
    assert.deepEqual(lay(text(1)).pieces.map((p) => p.name), ['post', 'rock']);
    assert.equal(build(text(1)).objects.length, word === 'moves' ? 2 : 1);
    for (const into of [2, 14]) refused(() => lay(text(into)), 'rock', new RegExp(word));
  }
  assert.equal(lay(file(rock(CUBE, 1, MORE.trim))).pieces[0].trim.length, 1);
});

/** N for each m2, by hand: 0.8 of 10 MPa for stone, of 100 MPa for oak, and a twentieth of that beside its grain. */
const BEARS = { stone: 8e6, oak: 80e6, beside: 4e6 };
function bears({ pull, slide, area }, each, what) {
  same(pull, each * area, 1e-6, `${what}, pulled`);
  same(slide, each * area, 1e-6, `${what}, slid`);
}
test('the chunks hold each other by `itself`, as strong as the material and the way of its grain', () => {
  const inside = (made) => made.fastenings.filter((f) => f.b !== 'ground');
  // Whatever is cut shows on both sides of the cut, so the skins of the chunks tell how many m2 that were.
  const cuts = (made, whole) => (sum(made.pieces, (p) => skin(bodyOf(p))) - whole) / 2;
  for (const into of [2, 14]) {
    const made = build(file(rock(CUBE, into))), all = inside(made);
    for (const f of all) { assert.equal(f.by, 'itself'); bears(f, BEARS.stone, `${f.a} on ${f.b}`); }
    same(sum(all, (f) => f.area), cuts(made, 6), 0.03, `m2 cut for ${into}`);
  }
  // A cube needs cuts beside its grain to give long chunks, and a thin stick many across its grain to give short ones.
  const found = new Set();
  for (const [[lump], into, grain] of [[WHOLE.cube, 20, [0, 1, 0]], [WHOLE['long and thin'], 60, [1, 0, 0]]]) {
    for (const f of inside(build(file(rock(lump, into, { ...OAK, grain }))))) {
      assert.equal(f.by, 'itself');
      // `toward` is the way through the cut: along the grain it cuts the fibres, over 45 degrees from it it lies beside them.
      const along = Math.abs(dot(f.toward, grain));
      if (Math.abs(along - Math.SQRT1_2) < 1e-6) continue;
      found.add(along > Math.SQRT1_2);
      bears(f, along > Math.SQRT1_2 ? BEARS.oak : BEARS.beside, `${f.a} on ${f.b}, ${along} along the grain`);
    }
  }
  assert.equal(found.size, 2, 'cuts along and across the grain');
});

test('copies in a row go on counting and hold each other by the table, and the mirror turns them over', () => {
  const made = build(file(rock(CUBE, 6, { row: { count: 2, step: [1, 0, 0] } }))), bodies = made.pieces.map(bodyOf);
  assert.deepEqual(made.pieces.map((p) => p.name), Array.from({ length: 12 }, (_, i) => `rock/${i}`));
  // A copy is the same thing a step further.
  for (let i = 0; i < 6; i++) for (const side of ['low', 'high']) bodies[i][side].forEach((v, k) => assert.ok(Math.abs(bodies[i + 6][side][k] - v - (k ? 0 : 1)) < 1e-6, `rock/${i + 6} isn't where rock/${i} says`));
  const copy = (name) => Number(name.split('/')[1]) >= 6, between = made.fastenings.filter((f) => f.b !== 'ground' && copy(f.a) !== copy(f.b));
  for (const f of between) {
    assert.equal(f.by, 'mortar');
    same(f.pull, 80000 * f.area, 1e-6, 'pulled');
    same(f.slide, 110000 * f.area, 1e-6, 'slid');
  }
  same(sum(between, (f) => f.area), 1, 0.03, 'm2 between the two');
  for (const f of made.fastenings) if (f.b !== 'ground' && copy(f.a) === copy(f.b)) assert.equal(f.by, 'itself');
  const both = chunks(README, 5, { mirror: 'x' }).map(bodyOf);
  assert.equal(both.length, 10);
  for (let i = 0; i < 5; i++) assert.ok(Math.abs(both[i].low[0] + both[i + 5].high[0]) < 1e-6 && Math.abs(both[i].volume - both[i + 5].volume) < 1e-9, `rock/${i + 5} isn't rock/${i} in the mirror`);
});

test('a stone of 14 chunks stands on the ground, and `held` overrules what holds it', () => {
  for (const name of ['rock', 'stump', 'boulder']) for (const [lump, volume] of [WHOLE.readme, WHOLE.cube]) {
    const made = build(file(rock(lump, 14, {}, name)));
    assert.equal(made.pieces.length, 14);
    // 2500 kg/m3.
    same(made.mass, 2500 * volume, 1e-6, 'kg');
    assert.ok(made.fastenings.some((f) => f.b === 'ground' && f.by === 'mortar'), 'nothing on the ground');
  }
  const held = [{ a: 'rock', b: 'rock', by: 'cracked', pull: 2e6, slide: 3e6 }], all = build(file(rock(CUBE, 14), { held })).fastenings.filter((f) => f.b !== 'ground');
  assert.ok(all.length >= 13, `${all.length} fastenings can't hold 14 chunks`);
  for (const f of all) assert.deepEqual([f.by, f.pull, f.slide], ['cracked', 2e6, 3e6]);
});
