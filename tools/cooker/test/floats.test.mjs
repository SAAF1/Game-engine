// What floats, and how deep. Written before the code: the answers come from the README, worked out by hand.
// Archimedes: a thing sinks in until the sea that it pushes aside weighs as much as it does.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build } from '../src/pieces.mjs';
import { refused } from './helpers.mjs';

const SEA = 1025, PINE = 510, OAK = 720, STONE = 2500, STEEL = 7850;
const wood = (of) => ({ of, look: 'spar' }), stone = { of: 'stone', look: 'stone' };
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'loose', floats: true, pieces, ...more });
const glue = (...pairs) => ({ held: pairs.map(([a, b]) => ({ a, b, by: 'glue', pull: 1e5, slide: 1e5 })) });
const close = (found, want, room, what) => assert.ok(Math.abs(found - want) <= room, `${what}: ${found}, not ${want}`);

/** Metres. What the README allows the level. Where the sea comes in may be as far off as a gap that counts as shut. */
const LEVEL = 0.01, ENTRY = 0.02;
const sum = (list, of) => list.reduce((all, each) => all + of(each), 0);
/** What one column, or all, push aside with the sea at `y`, in m3. */
const under = ({ bottom, height, area }, y) => area * Math.min(Math.max(y - bottom[1], 0), height);
const pushed = ({ columns }, y) => sum(columns, (c) => under(c, y));
/** How much of the sea's face the columns take up at `y`, in m2. */
const cut = ({ columns }, y) => sum(columns.filter(({ bottom, height }) => bottom[1] < y && y < bottom[1] + height), (c) => c.area);
/** The middle of what is pushed aside, along X and Z. */
const middle = (float) => [0, 2].map((k) => sum(float.columns, (c) => c.bottom[k] * under(c, float.level)) / pushed(float, float.level));

/** Builds it, and holds it against the weight, the level and the entry that were worked out by hand. */
function afloat(text, { mass, level, entry = null }) {
  const out = build(text), { float } = out;
  close(out.mass, mass, 0.001 * mass, 'mass');
  close(float.level, level, LEVEL, 'level');
  close(pushed(float, float.level), mass / SEA, (0.01 * mass) / SEA, 'pushed aside');
  if (entry === null) assert.equal(float.entry, null);
  else close(float.entry, entry, ENTRY, 'entry');
  return { ...out, float };
}

/**
 * A box of oak boards, 4 cm thick: 1 m wide, 0.5 high and `long`, its underside at y = 0. `right` is how high its side towards +X goes,
 * `gap` a slit right across the middle of its floor, `hole` one in that side, 0.4 m long, from y = 0.25 to 0.35.
 */
function box({ long = 2, right = 0.5, gap = 0, hole = false, lid = false, more = {}, held = [] } = {}) {
  const end = long / 2, side = (x, from, to, a = -end, b = end) => ({ stick: [[x, (from + to) / 2, a], [x, (from + to) / 2, b]], wide: 0.04, thick: to - from, ...wood('oak') });
  const flat = (y, a, b) => ({ stick: [[0, y, a], [0, y, b]], wide: 1, thick: 0.04, ...wood('oak') });
  const floors = gap ? { floor: flat(0.02, -end, -gap / 2), floor2: flat(0.02, gap / 2, end) } : { floor: flat(0.02, -end, end) };
  const rights = hole ? { right: side(0.48, 0.04, 0.25), fore: side(0.48, 0.25, 0.35, -end, -0.2), aft: side(0.48, 0.25, 0.35, 0.2, end), top: side(0.48, 0.35, 0.5) } : { right: side(0.48, 0.04, right) };
  const across = (z) => ({ stick: [[-0.46, 0.27, z], [0.46, 0.27, z]], wide: 0.04, thick: 0.46, ...wood('oak') });
  const pieces = { ...floors, left: side(-0.48, 0.04, 0.5), ...rights, bow: across(-end + 0.02), stern: across(end - 0.02), ...(lid && { lid: flat(0.52, -end, end) }), ...more };
  const pairs = [['left', 'floor'], ['right', 'floor'], ['bow', 'floor'], ['stern', gap ? 'floor2' : 'floor'], ['left', 'bow'], ['left', 'stern'], ['right', 'bow'], ['right', 'stern'], ...held];
  if (gap) pairs.push(['left', 'floor2'], ['right', 'floor2']);
  if (hole) pairs.push(['right', 'fore'], ['right', 'aft'], ['fore', 'top'], ['aft', 'top']);
  if (lid) pairs.push(['lid', 'left'], ['lid', 'right']);
  const { held: glued } = glue(...pairs);
  if (gap && gap <= 0.02) glued.push({ a: 'floor', b: 'floor2', by: 'nothing' });
  return file(pieces, { held: glued });
}
/** In m3: floor, two sides and two ends. */
const BOX = 2 * 0.04 + 2 * 2 * 0.04 * 0.46 + 2 * 0.92 * 0.04 * 0.46;
/** A stone of 160 kg on the floor. It lies where it is dry, so it pushes nothing aside. */
const load = (x = 0, z = 0) => ({ more: { load: { stick: [[x, 0.24, z - 0.2], [x, 0.24, z + 0.2]], wide: 0.4, thick: 0.4, ...stone } }, held: [['load', 'floor']] });
const LOAD = 0.4 ** 3 * STONE;
/** With it the box weighs 295 kg and pushes 0.288 m3 aside on 2 m2: 14.4 cm. */
const LOADED = { mass: BOX * OAK + LOAD, level: (BOX * OAK + LOAD) / SEA / 2 };

test('a beam lies as deep as its weight against the sea, and says so', () => {
  const beam = { stick: [[0, 0.1, -0.5], [0, 0.1, 1.5]], wide: 0.2, thick: 0.2, ...wood('pine') };
  // 510 / 1025 of its 20 cm.
  const { float, said } = afloat(file({ beam }), { mass: 0.08 * PINE, level: (0.2 * PINE) / SEA });
  close(cut(float, float.level), 0.4, 0.02, 'area');
  const { bow, stern, count } = float.slices;
  close(bow, -0.5, 0.02, 'bow');
  close(stern, 1.5, 0.02, 'stern');
  assert.ok(Number.isInteger(count) && count > 0, `${count} slices`);
  const words = said.join('\n'), [, level] = /floats at y = (-?\d+(?:\.\d+)?)/.exec(words) ?? [];
  assert.ok(level, `nothing about floating in "${words}"`);
  close(Number(level), float.level, 0.00051, 'said');
  assert.doesNotMatch(words, /the sea comes in/);
  assert.ok(!build(file({ beam }, { floats: undefined })).float, 'nobody asked for it');
});

test('the sea stands between the logs of a raft', () => {
  const log = { stick: [[-0.6, 0.1, -1.5], [-0.6, 0.1, 1.5]], wide: 0.2, thick: 0.2, row: { count: 5, step: [0.3, 0, 0] }, ...wood('pine') };
  const bar = { stick: [[-0.7, 0.25, -1], [0.7, 0.25, -1]], wide: 0.1, thick: 0.1, mirror: 'z', ...wood('pine') };
  // Five logs of 0.6 m2, and two bars on top that stay dry.
  const mass = (5 * 0.12 + 2 * 0.014) * PINE;
  const { float } = afloat(file({ log, bar }, glue(['log', 'bar'])), { mass, level: mass / SEA / 3 });
  close(cut(float, float.level), 3, 0.15, 'area');
});

test('an open box keeps its air dry up to the rail', () => {
  const { float, said } = afloat(box(load()), { ...LOADED, entry: 0.5 });
  close(cut(float, float.level), 2, 0.1, 'area');
  // Up to the rail it is as good as solid: 1 m3. A centimetre off over 2 m2 is 0.02 m3.
  close(pushed(float, 1), 1, 0.02, 'all it can push aside');
  const [, level, entry] = /floats at y = ([\d.]+), and the sea comes in at y = ([\d.]+)/.exec(said.join('\n')) ?? [];
  close(Number(level), float.level, 0.00051, 'said');
  close(Number(entry), float.entry, 0.00051, 'said of the sea');
});

test('the lowest side is where the sea comes in', () => {
  const mass = LOADED.mass - 2 * 0.04 * 0.15 * OAK;
  const { float } = afloat(box({ ...load(), right: 0.35 }), { mass, level: mass / SEA / 2, entry: 0.35 });
  // All of it up to 0.35, then only the wood of the other side and the two ends.
  close(pushed(float, 1), 2 * 0.35 + 0.15 * (2 * 0.04 + 2 * 0.92 * 0.04), 0.02, 'all it can push aside');
});

test('through a hole in the side it comes in at its lower edge', () => {
  const mass = LOADED.mass - 0.4 * 0.1 * 0.04 * OAK;
  afloat(box({ ...load(), hole: true }), { mass, level: mass / SEA / 2, entry: 0.25 });
});

test('with a hole in the floor only the wood counts', () => {
  const floor = 1.8 * 0.04, walls = 2 * 2 * 0.04 + 2 * 0.92 * 0.04, mass = (BOX - 0.2 * 0.04) * OAK;
  // The floor is all under, and the walls as far as they have to: 0.27 m.
  const { float } = afloat(box({ gap: 0.2 }), { mass, level: 0.04 + (mass / SEA - floor) / walls });
  close(pushed(float, 1), mass / OAK, 0.02, 'all it can push aside');
});

test('a box with a lid is dry all through', () => {
  const mass = (BOX + 0.08) * OAK + LOAD;
  // 0.344 m3, more than its wood and stone take up: full of water it would sink.
  const { float, said } = afloat(box({ ...load(), lid: true }), { mass, level: mass / SEA / 2 });
  close(pushed(float, 1), 2 * 0.54, 0.02, 'all it can push aside');
  assert.doesNotMatch(said.join('\n'), /the sea comes in/);
});

test('the sea goes between two decks', () => {
  const deck = { stick: [[0, 0.05, -1], [0, 0.05, 1]], wide: 1, thick: 0.1, row: { count: 2, step: [0, 0.5, 0] }, ...wood('oak') };
  const post = (z) => ({ stick: [[0.4, 0.1, z], [0.4, 0.5, z]], wide: 0.1, thick: 0.1, mirror: 'x', ...wood('oak') });
  const mass = (2 * 0.2 + 4 * 0.004) * OAK;
  // 0.292 m3: the lower deck, the posts, and 3.8 cm of the upper deck.
  const { float } = afloat(file({ deck, fore: post(-0.8), aft: post(0.8) }, glue(['deck', 'fore'], ['deck', 'aft'])), { mass, level: 0.5 + (mass / SEA - 0.216) / 2 });
  close(pushed(float, 0.3), 0.2 + 0.04 * 0.2, 0.02, 'under y = 0.3');
  close(cut(float, 0.3), 0.04, 0.04, 'the posts alone');
});

test('a V of planks', () => {
  // Inside it goes up by 45 degrees from a keel 6 cm wide, and a stone that fits lies at the bottom.
  const plank = { skin: { sections: [-1, 1].map((z) => [[0.03, 0, z], [0.53, 0.5, z]]), strips: 4, long: 3 }, thick: 0.02, mirror: 'x', ...wood('pine') };
  const shape = (high) => [[-0.03, 0], [0.03, 0], [0.03 + high, high], [-0.03 - high, high]];
  const pieces = {
    plank, keel: { stick: [[0, -0.015, -1], [0, -0.015, 1]], wide: 0.06, thick: 0.03, ...wood('pine') },
    end: { block: shape(0.5), thick: 0.04, at: [0, 0, -0.98], mirror: 'z', ...wood('pine') }, load: { block: shape(0.1), thick: 1.6, at: [0, 0, 0], ...stone },
  };
  const skin = 2 * 2 * 0.02 * 0.5 * Math.SQRT2, ends = 2 * 0.04 * 0.28, keel = 2 * 0.06 * 0.03;
  const mass = (skin + ends + keel) * PINE + 1.6 * 0.016 * STONE;
  // Outside, half as wide as y + w, with w = 0.03 + 0.02 * sqrt 2, from 1.4 cm under y = 0 where the planks end. There the keel lies between them,
  // and reaches 3 cm down. So the cross-section is (level + w)^2 - (w - d)^2 + 0.06 * (0.03 - d), less the two corners beside the keel.
  const w = 0.03 + 0.02 * Math.SQRT2, d = 0.02 / Math.SQRT2, section = mass / SEA / 2;
  const level = Math.sqrt(section + (w - d) ** 2 - 0.06 * (0.03 - d) + d * d) - w;
  close(level, 0.172, 0.001, 'by hand');
  afloat(file(pieces, glue(['plank', 'end'], ['keel', 'end'], ['load', 'plank'], ['load', 'keel'])), { mass, level, entry: 0.5 });
});

test('the columns are where the thing is, not where its weight is', () => {
  const far = afloat(box(load(0.2, 0.6)), { ...LOADED, entry: 0.5 });
  middle(far.float).forEach((found, k) => close(found, 0, 0.02, `middle ${k}`));
  // An L of 1 m2 around [0, -0.5] and 0.4 m2 around [0.3, 0.5].
  const slab = (x, wide, a, b) => ({ stick: [[x, 0.1, a], [x, 0.1, b]], wide, thick: 0.2, ...wood('pine') });
  const { float } = afloat(file({ broad: slab(0, 1, -1, 0), slim: slab(0.3, 0.4, 0, 1) }, glue(['broad', 'slim'])), { mass: 0.28 * PINE, level: (0.2 * PINE) / SEA });
  [0.12 / 1.4, -0.3 / 1.4].forEach((want, k) => close(middle(float)[k], want, 0.02, `middle ${k}`));
});

test('a seam is shut, a gap is not', () => {
  const plain = BOX * OAK;
  afloat(box({ gap: 0.015 }), { mass: plain - 0.015 * 0.04 * OAK, level: plain / SEA / 2, entry: 0.5 });
  assert.equal(build(box({ gap: 0.05 })).float.entry, null);
  // 6 m long, 4 cm count as shut.
  const long = (6 * 0.04 + 2 * 6 * 0.04 * 0.46 + 2 * 0.92 * 0.04 * 0.46) * OAK;
  afloat(box({ long: 6, gap: 0.03 }), { mass: long - 0.03 * 0.04 * OAK, level: long / SEA / 6, entry: 0.5 });
  assert.equal(build(box({ long: 6, gap: 0.1 })).float.entry, null);
});

test('what moves by itself weighs, but has no columns', () => {
  const raft = { stick: [[0, 0.1, -1], [0, 0.1, 1]], wide: 1, thick: 0.2, ...wood('pine') };
  const rock = { stick: [[0, 0.3, -0.1], [0, 0.3, 0.1]], wide: 0.2, thick: 0.2, ...stone, moves: 'free' };
  const { float } = build(file({ raft, rock }, { held: [{ a: 'raft', b: 'rock', by: 'nothing' }] }));
  // 204 kg and 20 kg on 2 m2.
  close(float.level, (0.4 * PINE + 0.008 * STONE) / SEA / 2, LEVEL, 'level');
  assert.ok(float.columns.every(({ bottom, height }) => bottom[1] + height <= 0.21), 'a column in the rock');
});

test('refused: what stands on the ground, what sinks, and another word than true', () => {
  const beam = (of) => ({ beam: { stick: [[0, 0.1, -1], [0, 0.1, 1]], wide: 0.2, thick: 0.2, ...of } });
  refused(() => build(file(beam(wood('pine')), { stands: 'ground' })), 'ground', /ground/);
  refused(() => build(file(beam(stone))), 'sinks', /sinks/);
  // 1005 kg of steel and 135 of oak, in a box that pushes 1025 aside up to its rail.
  const steel = { load: { stick: [[0, 0.24, -0.4], [0, 0.24, 0.4]], wide: 0.4, thick: 0.4, of: 'mild-steel', look: 'iron' } };
  assert.ok(0.128 * STEEL + BOX * OAK > SEA);
  refused(() => build(box({ more: steel, held: [['load', 'floor']] })), 'sinks', /sinks/);
  for (const floats of [false, 1, 'yes']) refused(() => build(file(beam(wood('pine')), { floats })), 'floats', /floats/);
});
