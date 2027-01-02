// What is drawn of pieces. Written before the code: the answers come from the README and the plan, worked out by hand.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { checkDrawn, draw } from '../src/draw.mjs';
import { build, lay } from '../src/pieces.mjs';
import { glbJson } from '../src/read.mjs';
import { dot, folder, meets, normal, refused, sub } from './helpers.mjs';

const repo = (path) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
const library = repo('assets/surfaces');
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
const stone = { of: 'stone', look: 'stone' }, oak = { of: 'oak', look: 'spar' };
/** From corner to corner. */
const box = ([x, y, z], [X, Y, Z], more = stone) => ({ block: [[x, y], [X, y], [X, Y], [x, Y]], at: [0, 0, (z + Z) / 2], thick: Z - z, ...more });
const wall = (long, rows) => ({ stone: { courses: { path: [[0, 0], [long, 0]], rows, stone: [0.6, 0.246], gap: 0.004 }, thick: 0.3, ...stone } });
/** Five courses of four stones. Joints half a stone apart. */
const SMALL = wall(2.412, 5);
function drawn(text, more = {}) {
  const { pieces, stands } = lay(text);
  return { pieces, ...draw(pieces, { stands, library, ...more }) };
}

const shuffled = (number) => ((number * 40503) % 65536 + 0.5) / 65536;
/** What a level leaves out is narrower than this, by step. It begins where that is two dots of a picture 1,440 high. */
const LEFT_OUT = [0, 0.006, 0.044, 0.11], height = (across, wide) => Math.min(20, (2 * across) / (1440 * wide));
const BACK = new Map(Array.from({ length: 65536 }, (_, n) => [Math.fround(shuffled(n)), n]));
/**
 * The triangles of some nodes: three corners each, with their normals, texture places and wear (0.5 is plain), which
 * piece they are, and in a hidden node which one covers them.
 */
function triangles(document, names) {
  const nodes = new Map(document.getRoot().listNodes().filter((n) => n.getMesh()).map((n) => [n.getName(), n]));
  return names.flatMap((name) => {
    assert.ok(nodes.has(name), `no node ${name}, only ${[...nodes.keys()]}`);
    const at = nodes.get(name).getWorldMatrix(), place = ([x, y, z], w = 1) => [0, 1, 2].map((i) => at[i] * x + at[4 + i] * y + at[8 + i] * z + at[12 + i] * w);
    return nodes.get(name).getMesh().listPrimitives().flatMap((primitive) => {
      const places = primitive.getAttribute('POSITION'), normals = primitive.getAttribute('NORMAL'), uv = primitive.getAttribute('TEXCOORD_0'), uv2 = primitive.getAttribute('TEXCOORD_1'), index = primitive.getIndices();
      const both = primitive.getMaterial()?.getDoubleSided() ?? false, count = (index ?? places).getCount() / 3;
      return Array.from({ length: count }, (_, t) => {
        const own = [0, 1, 2].map((c) => (index ? index.getScalar(3 * t + c) : 3 * t + c)), marks = own.map((i) => uv2.getElement(i, [0, 0]));
        const numbers = marks.map(([x]) => BACK.get(x));
        assert.ok(numbers[0] !== undefined && numbers.every((n) => n === numbers[0]), `${name}, triangle ${t} is of ${numbers}`);
        return {
          p: own.map((i) => place(places.getElement(i, [0, 0, 0]))),
          get n() { return own.map((i) => place(normals.getElement(i, [0, 0, 0]), 0)); }, get uv() { return own.map((i) => uv.getElement(i, [0, 0])); },
          wear: marks.map(([, y]) => y), look: name.split('_')[0], number: numbers[0], cover: name.includes('_hidden_') ? BACK.get(marks[0][1]) : undefined, both,
        };
      });
    });
  });
}
const visible = (model, level) => triangles(model.document, model.levels[level]);
const hidden = (model, level) => triangles(model.document, model.document.getRoot().listNodes().map((n) => n.getName()).filter((n) => n.endsWith(`_hidden_LOD${level}`)));

/** Square metres of what looks exactly this way. */
const facing = (list, way) => list.map(normal).filter((n) => dot(n, way) > 0.999 * Math.hypot(...n)).reduce((sum, n) => sum + Math.hypot(...n) / 2, 0);
/** From corner to corner, also if turned by quarters: the second stretch of a wall runs along Z. */
const boxes = (pieces) => pieces.map(({ solid: [{ box: { at, half, turn: [x, y, z, w] } }] }, number) => {
  const axes = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]];
  const reach = axes.map((axis) => axis.reduce((sum, v, i) => sum + Math.abs(v) * half[i], 0));
  return { number, low: sub(at, reach), high: at.map((v, i) => v + reach[i]) };
});
const within = ({ low, high }, p, more) => p.every((v, i) => v > low[i] - more && v < high[i] + more);

test('every corner gives its piece back, whatever its number', () => {
  // By hand: 1 -> 40,503; 2 -> 81,006 - 65,536; 3 -> 121,509 - 65,536.
  assert.deepEqual([0, 1, 2, 3].map((n) => shuffled(n) * 65536 - 0.5), [0, 40503, 15470, 55973]);
  assert.equal(BACK.size, 65536);
  const model = drawn(file(SMALL)), solids = boxes(model.pieces);
  for (const level of model.levels.keys()) {
    const list = visible(model, level);
    assert.deepEqual([...new Set(list.map((t) => t.number))].sort((a, b) => a - b), solids.map((s) => s.number));
    for (const { p, number } of list) for (const corner of p) assert.ok(within(solids[number], corner, 0.02), `${corner} isn't at stone/${number}`);
    for (const { number, cover } of hidden(model, level)) assert.ok(solids[number] && solids[cover] && number !== cover, `${number} under ${cover}`);
  }
});

test('melted or a node for each piece: the same triangles, the same corners', () => {
  const text = file({ ...SMALL, post: box([0, 0, 1], [0.2, 1, 1.2], oak) }), one = drawn(text), each = drawn(text, { melted: false });
  assert.deepEqual(one.triangles, each.triangles);
  assert.equal(one.levels.length, each.levels.length);
  assert.ok(each.levels[0].length >= each.pieces.length && each.draws[0] > one.draws[0]);
  const corners = (model, level) => [...new Set(visible(model, level).flatMap(({ p, number }) => p.map((c) => `${number}: ${c.map((v) => v.toFixed(5))}`)))].sort();
  for (const level of one.levels.keys()) {
    assert.equal(visible(one, level).length, one.triangles[level]);
    assert.deepEqual(corners(one, level), corners(each, level));
  }
});

test('as many draws as looks times regions, and no piece in two', () => {
  const committed = drawn(readFileSync(repo('tools/cooker/wall.build.json'), 'utf8'));
  assert.equal(committed.pieces.length, 199);
  // Nothing of a box gets simpler after step 2.
  assert.deepEqual(committed.levels, [['stone_0_LOD0'], ['stone_0_LOD1'], ['stone_0_LOD2']]);
  assert.deepEqual(committed.draws, [1, 1, 1]);
  const two = drawn(file({ ...SMALL, post: box([0, 0, 1], [0.2, 1, 1.2], oak) }));
  assert.deepEqual(two.levels.map((names) => names.toSorted()), [0, 1, 2].map((level) => [`spar_0_LOD${level}`, `stone_0_LOD${level}`]));

  const long = drawn(file(wall(30.2, 13)));
  // Halves of over 500 are still over 250.
  assert.ok(long.pieces.length > 600 && long.pieces.length <= 1000, `${long.pieces.length}`);
  for (const [level, names] of long.levels.entries()) {
    assert.deepEqual(names.toSorted(), [0, 1, 2, 3].map((region) => `stone_${region}_LOD${level}`));
    assert.equal(long.draws[level], 4);
    const home = new Map();
    for (const name of names) {
      const own = new Set(triangles(long.document, [name]).map((t) => t.number));
      assert.ok(own.size <= 250, `${name} has ${own.size}`);
      for (const number of own) assert.ok(!home.has(number), `stone/${number} is in ${name} and ${home.get(number)}`), home.set(number, name);
      const under = name.replace('_LOD', '_hidden_LOD');
      for (const { number } of triangles(long.document, [under])) assert.ok(own.has(number), `stone/${number} is in ${under}, not in ${name}`);
    }
    assert.equal(home.size, long.pieces.length);
  }
});

test('what other pieces or the ground cover whole is hidden, and who covers it is known', () => {
  const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1], back = (way) => way.map((v) => -v);
  const low = box([-0.5, 0, -0.5], [0.5, 1, 0.5]), of = (list, number, cover) => list.filter((t) => t.number === number && (cover === undefined || t.cover === cover));
  // Level 0 has rounded edges, so its flat sides are a little smaller.
  const whole = (area, level, text) => assert.ok(area > (level ? 0.99 : 0.9) && area < 1.01, `${text}: ${area} m2 at level ${level}`);
  const none = (area, text) => assert.ok(area < 0.05, `${text}: ${area} m2`);
  const tower = drawn(file({ low, high: box([-0.5, 1, -0.5], [0.5, 2, 0.5]) }));
  for (const level of [0, 1]) {
    const seen = visible(tower, level), under = hidden(tower, level);
    for (const number of [0, 1]) for (const way of [X, back(X), Z, back(Z)]) whole(facing(of(seen, number), way), level, `side ${way} of ${number}`);
    whole(facing(of(seen, 1), Y), level, 'the top of all');
    none(facing(of(seen, 0), Y), 'the top of the lower one is drawn');
    none(facing(of(seen, 1), back(Y)), 'the bottom of the upper one is drawn');
    none(facing(of(seen, 0), back(Y)), 'what stands on the ground is drawn');
    whole(facing(of(under, 0, 1), Y), level, 'hidden on the lower one');
    whole(facing(of(under, 1, 0), back(Y)), level, 'hidden under the upper one');
    for (const way of [X, back(X), Z, back(Z)]) none(facing(under, way), `hidden ${way}`);
  }
  // Half covered: drawn whole. The smaller one's bottom is covered whole.
  const half = drawn(file({ low, high: box([-0.5, 1, -0.5], [0, 2, 0.5]) }));
  for (const level of [0, 1]) {
    whole(facing(of(visible(half, level), 0), Y), level, 'the half covered top');
    none(facing(of(hidden(half, level), 0), Y), 'the half covered top is hidden');
    none(facing(of(visible(half, level), 1), back(Y)), 'the bottom of the small one is drawn');
  }
  const pair = drawn(file({ low, left: box([-0.5, 1, -0.5], [0, 2, 0.5]), right: box([0, 1, -0.5], [0.5, 2, 0.5]) }));
  for (const level of [0, 1]) {
    none(facing(of(visible(pair, level), 0), Y), 'the top under two is drawn');
    for (const cover of [1, 2]) whole(facing(of(hidden(pair, level), 0, cover), Y), level, `hidden under ${cover}`);
  }
  const loose = drawn(file({ low }, { stands: 'loose' }));
  whole(facing(visible(loose, 1), back(Y)), 1, 'the bottom of a loose cube');
});

test('no line gets through a seam, from either side', () => {
  const model = drawn(file(SMALL)), lists = model.levels.map((_, level) => visible(model, level)), solids = boxes(model.pieces), points = [];
  for (const { low, high } of solids) for (const part of [0, 0.3, 0.5, 0.8, 1]) {
    const [[left, bottom], [right, top]] = [low.map((v) => v - 0.002), high.map((v) => v + 0.002)];
    points.push([right, bottom + part * (top - bottom)], [left + part * (right - left), top]);
  }
  // 5 cm from the outline of the wall, 2.412 by 1.246 m.
  const inside = points.filter(([x, y]) => x > 0.05 && x < 2.362 && y > 0.05 && y < 1.196);
  assert.ok(inside.length > 100);
  for (const [x, y] of inside) for (const [dx, dy] of [[0, 0], [0.01, 0], [0, -0.01], [0.3, 0], [0, 0.3], [-0.2, 0.2]]) for (const z of [-1, 1]) {
    // At the seam where the wall begins, 0.15 from its middle.
    const way = [dx, dy, -z], from = [x - 0.5 * dx, y - 0.5 * dy, z * 0.65];
    for (const [level, list] of lists.entries()) assert.ok(meets(list, from, way).some((hit) => hit.front), `light at ${x}, ${y}, from z = ${z}, by ${dx}, ${dy}, level ${level}`);
  }
});

test('no line gets past the corners where stones meet, straight, slanting or as a camera sees them', () => {
  const model = drawn(file(SMALL)), FAR = [-0.006, -0.004, -0.002, -0.0005, 0.0005, 0.002, 0.004, 0.006];
  const corners = boxes(model.pieces).flatMap(({ low, high }) => [low[0], high[0]].flatMap((x) => [low[1], high[1]].map((y) => [x, y])))
    .filter(([x, y]) => x > 0.05 && x < 2.362 && y > 0.05 && y < 1.196);
  assert.ok(corners.length >= 50, `${corners.length}`);
  for (const level of model.levels.keys()) {
    const list = visible(model, level).map((t) => ({ ...t, low: [0, 1].map((i) => Math.min(...t.p.map((p) => p[i]))), high: [0, 1].map((i) => Math.max(...t.p.map((p) => p[i]))) }));
    for (const at of corners) {
      // What is near decides nearly always, and is quick to ask. All of it only if that is not enough.
      const near = list.filter((t) => at.every((v, i) => t.low[i] < v + 0.03 && t.high[i] > v - 0.03));
      for (const dx of FAR) for (const dy of FAR) for (const z of [-1, 1]) {
        const [x, y] = [at[0] + dx, at[1] + dy], eye = [0, 1.5, 1.2 * z], seam = [x, y, 0.15 * z];
        const lines = [[0, 0], [0.02, 0.01], [-0.01, 0.02], [0.05, -0.05]].map(([a, b]) => [[x - 0.5 * a, y - 0.5 * b, 0.65 * z], [a, b, -z]]);
        for (const [from, way] of [...lines, [eye, sub(seam, eye)]]) {
          const shut = (all) => meets(all, from, way).some((hit) => hit.front);
          assert.ok(shut(near) || shut(list), `light ${dx}, ${dy} from the corner ${at}, level ${level}, from ${from}`);
        }
      }
    }
  }
});

test('one stone taken out: the same clean hole at each level', () => {
  const model = drawn(file(SMALL)), solids = boxes(model.pieces);
  // A whole stone in the middle course.
  const gone = solids.filter((s) => Math.abs(s.low[1] - 0.5) < 0.01 && s.high[0] - s.low[0] > 0.5)
    .toSorted((a, b) => Math.abs(a.low[0] + a.high[0] - 2.412) - Math.abs(b.low[0] + b.high[0] - 2.412))[0];
  const rest = solids.filter((s) => s !== gone), middle = gone.low.map((v, i) => (v + gone.high[i]) / 2);
  const joints = rest.filter((s) => Math.abs(s.low[1] - gone.low[1]) < 0.3).flatMap((s) => [s.low[0], s.high[0]]);
  const edges = model.levels.map((_, level) => {
    const left = [...visible(model, level).filter((t) => t.number !== gone.number), ...hidden(model, level).filter((t) => t.cover === gone.number && t.number !== gone.number)];
    // Neither strips nor what closes the corners where seams cross reach into it: 1 mm at most.
    for (const { p, number } of left) {
      for (const at of [...p, [0, 1, 2].map((i) => (p[0][i] + p[1][i] + p[2][i]) / 3)]) assert.ok(!within(gone, at, -0.001), `stone/${number} is in the hole at ${at}, level ${level}`);
    }
    // From its middle, every way: one sees the outside of a stone that is there, or out of the hole.
    for (let i = 0; i < 1500; i++) {
      const y = 1 - (2 * i + 1) / 1500, r = Math.sqrt(1 - y * y), way = [r * Math.cos(2.4 * i), y, r * Math.sin(2.4 * i)];
      // Over 12 mm deep into another stone.
      const crosses = () => rest.some(({ low, high }) => {
        const ends = [0, 1, 2].map((n) => [(low[n] + 0.012 - middle[n]) / way[n], (high[n] - 0.012 - middle[n]) / way[n]].sort((a, b) => a - b));
        return Math.max(0, ...ends.map(([a]) => a)) < Math.min(...ends.map(([, b]) => b));
      });
      const [first] = meets(left, middle, way), text = `level ${level}, looking ${way}`;
      assert.ok(first || !crosses(), `a stone has no side: ${text}`);
      if (!first) continue;
      const at = middle.map((v, n) => v + first.far * way[n]);
      assert.ok(first.front, `one sees into a stone at ${at}: ${text}`);
      // The strip behind a seam reaches over its 4 mm and a little into both stones. Coarser sides end in the middle of it, give or take 1 mm.
      assert.ok(rest.some((s) => within(s, at, level ? 0.003 : 0.006)) && !rest.some((s) => within(s, at, -0.012)), `no side of a stone is at ${at}: ${text}`);
    }
    // The outline, 3 cm or more from corners and joints: from open to shut, straight from in front.
    const open = (x, y) => !meets(left, [x, y, -1], [0, 0, 1]).length, outline = [];
    const edge = (at, axis, sign) => {
      let [free, shut] = [0, (gone.high[axis] - gone.low[axis]) / 2 + 0.03];
      const place = (far) => at.map((v, i) => (i === axis ? v + sign * far : v));
      assert.ok(open(...at) && !open(...place(shut)), `${at}, level ${level}`);
      for (let n = 0; n < 16; n++) { const half = (free + shut) / 2; if (open(...place(half))) free = half; else shut = half; }
      const off = free - (gone.high[axis] - gone.low[axis]) / 2;
      assert.ok(Math.abs(off) <= 0.006, `level ${level}: the hole ends ${off} m from the stone, at ${place(free)}`);
      outline.push(off);
    };
    for (const y of [gone.low[1] + 0.03, middle[1], gone.high[1] - 0.03]) for (const sign of [-1, 1]) edge([middle[0], y], 0, sign);
    for (const part of [0.1, 0.3, 0.7, 0.9]) {
      const x = gone.low[0] + part * (gone.high[0] - gone.low[0]);
      if (joints.every((joint) => Math.abs(joint - x) > 0.03)) for (const sign of [-1, 1]) edge([x, middle[1]], 1, sign);
    }
    assert.ok(outline.length >= 10);
    return outline;
  });
  assert.equal(edges.length, 3);
  // Two dots, where level 1 takes over, are 6 mm.
  for (const coarse of edges.slice(1)) for (const [i, off] of edges[0].entries()) assert.ok(Math.abs(off - coarse[i]) <= 0.006, `edge ${i}: ${off} and ${coarse[i]}`);
});

/** Bolts of 5 cm and a block of 20 cm in front of a post, both 6 cm from its middle. */
const BOLT = { stick: [[0.56, 0.3, -0.15], [0.56, 0.3, -0.1]], wide: 0.05, thick: 0.05, look: 'iron', row: { count: 2, step: [0, 0.1, 0] } };
const BLOCK = { stick: [[0.56, 0.7, -0.3], [0.56, 0.7, -0.1]], wide: 0.2, thick: 0.2, look: 'copper' };
const POST = { stick: [[0.5, 0, 0], [0.5, 1, 0]], wide: 0.2, thick: 0.2, ...oak, row: { count: 2, step: [1, 0, 0] }, mirror: 'x' };

/** What `low` to `high` holds that none of the boxes does: is there anything? */
function bare(low, high, all, i = 0) {
  for (; i < all.length; i++) {
    const box = all[i];
    if (!low.every((v, k) => v < box.high[k] - 1e-9 && high[k] > box.low[k] + 1e-9)) continue;
    // Cut off what sticks out on each side of it, and ask the rest of the boxes about that.
    for (let k = 0; k < 3; k++) {
      if (low[k] < box.low[k] - 1e-9) { if (bare(low, high.with(k, box.low[k]), all, i + 1)) return true; low = low.with(k, box.low[k]); }
      if (high[k] > box.high[k] + 1e-9) { if (bare(low.with(k, box.high[k]), high, all, i + 1)) return true; high = high.with(k, box.high[k]); }
    }
    return false;
  }
  return true;
}
const halton = (i, base) => { let sum = 0, part = 1; for (; i; i = Math.floor(i / base)) sum += (i % base) * (part /= base); return sum; };

/**
 * Looks from outside at every place where the edges of two touching boxes cross or end, from 3 cm away, and gives the
 * lines that see nothing. What is right comes from the solids alone: grown by 2.5 mm they close their joints, and a line
 * that gets 7 mm deep into all of them together, past any rounded edge, has to meet something before it is out again.
 * Farther away a covered side is drawn across the whole seam. A line that begins behind it, in that stone, sees nothing
 * that anyone could see, so it doesn't count.
 */
function light(solids, lists, rays, spots = solids) {
  const grown = solids.map(({ low, high }) => ({ low: low.map((v) => v - 0.0025), high: high.map((v) => v + 0.0025) })), places = [], found = [];
  for (const [i, a] of spots.entries()) for (const b of spots.slice(i + 1)) {
    const low = a.low.map((v, k) => Math.max(v, b.low[k])), high = a.high.map((v, k) => Math.min(v, b.high[k])), apart = low.findIndex((v, k) => v > high[k]);
    if (low.some((v, k) => v > high[k] + 0.005) || low.filter((v, k) => v > high[k]).length !== 1) continue;
    const middle = (low[apart] + high[apart]) / 2;
    for (let n = 0; n < 4; n++) {
      const at = [0, 1, 2].map((k) => (k === apart ? middle : (k === (apart + 1) % 3 ? n & 1 : n & 2) ? high[k] : low[k]));
      if (at[1] > 0.01 && !places.some((p) => p.every((v, k) => Math.abs(v - at[k]) < 0.003))) places.push(at);
    }
  }
  const holds = (p) => ({ low, high }) => p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1] && p[2] > low[2] && p[2] < high[2];
  const near = (at, far) => ({ low, high }) => at.every((v, k) => low[k] < v + far && high[k] > v - far);
  const fast = lists.map((list) => list.filter((t) => Math.hypot(...normal(t)) > 1e-12).map(({ p, both, number }) => ({ p, both, number, e: sub(p[1], p[0]), f: sub(p[2], p[0]), low: [0, 1, 2].map((k) => Math.min(p[0][k], p[1][k], p[2][k])), high: [0, 1, 2].map((k) => Math.max(p[0][k], p[1][k], p[2][k])) })));
  // By the half metre they come near to, so that a place only has to look at its own.
  const cell = (v) => Math.floor(2 * v), cells = fast.map((list) => {
    const grid = new Map();
    for (const t of list) for (let x = cell(t.low[0] - 0.12); x <= cell(t.high[0] + 0.12); x++) for (let z = cell(t.low[2] - 0.12); z <= cell(t.high[2] + 0.12); z++) {
      const key = `${x} ${z}`;
      if (grid.has(key)) grid.get(key).push(t); else grid.set(key, [t]);
    }
    return grid;
  });
  // In what is drawn of a stone within a seam's width: on its way there the line came in by a front of it, and not out again.
  const buried = (list, from, way) => solids.some((solid) => {
    if (!within(solid, from, 0.005)) return false;
    const own = list.filter((t) => t.number === solid.number), before = along(from, way, -0.1);
    return own.some((t) => reaches(t, before, way, 0.1)) && !own.some((t) => reaches(t, from, way.map((v) => -v), 0.1));
  });
  let asked = 0;
  const kinds = new Set();
  for (const at of places) {
    const boxes = grown.filter(near(at, 0.12)), some = cells.map((grid) => (grid.get(`${cell(at[0])} ${cell(at[2])}`) ?? []).filter(near(at, 0.12))), last = [];
    const inside = (p) => boxes.some(holds(p));
    // From the sides that are open there.
    const ways = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0], [0, 1, 0]].filter((way) => [[0, 0], [0.012, 0.012], [-0.012, 0.012], [0.012, -0.012], [-0.012, -0.012]].some(([a, b]) => { const p = along(at, way, -0.02); p[way[0] ? 1 : 0] += a; p[way[2] ? 1 : 2] += b; return !inside(p); }));
    // Many places look alike. The first of each kind is asked ten times as much.
    const kind = boxes.map(({ low, high }) => [low, high].map((p) => p.map((v, k) => Math.round(1000 * Math.max(-0.05, Math.min(0.05, v - at[k])))))).sort().join(';'), times = kinds.has(kind) ? 1 : 10;
    kinds.add(kind);
    for (let i = 1; i <= times * rays * ways.length; i++) {
      const main = ways[i % ways.length], slant = i % 3 ? halton(i, 7) : 0, turn = 2 * Math.PI * halton(i, 11), j = main.findIndex(Boolean);
      const way = unit(main.map((v, k) => v || slant * (k === (j + 1) % 3 ? Math.cos(turn) : Math.sin(turn)))), aim = at.map((v, k) => v + 0.018 * (halton(i, [2, 3, 5][k]) - 0.5)), from = along(aim, way, -0.03);
      if (from[1] < 0.001 || inside(from)) continue;
      asked++;
      // Nearly all meet something at once, mostly what the one before met, and then nothing else has to be known.
      const open = some.flatMap((list, level) => {
        const key = 3 * (i % ways.length) + level, meets = (t) => reaches(t, from, way, 0.05);
        if (last[key] && meets(last[key])) return [];
        last[key] = list.find(meets);
        return last[key] ? [] : [level];
      });
      if (!open.length) continue;
      let deep = 0;
      for (let far = 0.0095; far < 0.08 && !deep; far += 0.003) {
        const p = along(from, way, far);
        if (inside(p) && !bare(p.map((v) => v - 0.0095), p.map((v) => v + 0.0095), boxes)) deep = far;
      }
      const dim = deep ? open.filter((level) => !some[level].some((t) => reaches(t, from, way, deep)) && !buried(some[level], from, way)) : [];
      if (!dim.length) continue;
      // A notch in a corner is not light yet, as long as something lies behind it before the line is out of the stones again.
      let out = deep;
      for (let box; (box = grown.find(holds(along(from, way, out))));) out = 1e-6 + Math.min(...way.map((w, k) => (w ? ((w > 0 ? box.high : box.low)[k] - from[k]) / w : Infinity)));
      for (const level of dim) if (!fast[level].some((t) => reaches(t, from, way, out))) found.push({ at, level, from, way });
    }
  }
  return { places, asked, found };
}
/** Whether a line from here meets the front of a triangle within `most` metres. */
function reaches({ p: [a], e, f, both }, [x, y, z], [i, j, l], most) {
  const hx = j * f[2] - l * f[1], hy = l * f[0] - i * f[2], hz = i * f[1] - j * f[0], k = e[0] * hx + e[1] * hy + e[2] * hz;
  if (both ? Math.abs(k) < 1e-14 : k < 1e-14) return false;
  const sx = x - a[0], sy = y - a[1], sz = z - a[2], u = (sx * hx + sy * hy + sz * hz) / k;
  if (u < -1e-9 || u > 1 + 1e-9) return false;
  const qx = sy * e[2] - sz * e[1], qy = sz * e[0] - sx * e[2], qz = sx * e[1] - sy * e[0], v = (i * qx + j * qy + l * qz) / k, far = (f[0] * qx + f[1] * qy + f[2] * qz) / k;
  return v >= -1e-9 && u + v <= 1 + 1e-9 && far > 0 && far <= most;
}
function dark({ places, asked, found }, text, least) {
  assert.ok(places.length >= least && asked > 20 * places.length, `${text}: ${places.length} places, ${asked} lines`);
  const mm = (p) => p.map((v) => v.toFixed(4)).join(', '), spots = Map.groupBy(found, ({ at, level }) => `level ${level}, at ${mm(at)}`);
  assert.ok(!found.length, `${text}: light at ${spots.size} places.\n${[...spots].map(([spot, [{ from, way }, ...more]]) => `${spot}: from ${mm(from)} towards ${mm(way)}, and ${more.length} more`).join('\n')}`);
}
const levelsOf = (model, gone) => model.levels.map((_, level) => (gone === undefined ? visible(model, level) : [...visible(model, level).filter((t) => t.number !== gone), ...hidden(model, level).filter((t) => t.cover === gone && t.number !== gone)]));

test('no light at any crossing of the real wall, nor past a stone taken out but through its hole', async (t) => {
  const model = drawn(readFileSync(repo('tools/cooker/wall.build.json'), 'utf8')), solids = boxes(model.pieces);
  assert.equal(model.levels.length, 3);
  await t.test('whole', () => dark(light(solids, levelsOf(model), 60), 'the wall', 500));
  // At the corner of the wall, in the middle of it, beside the door and over it.
  const nearest = (at) => solids.toSorted((a, b) => Math.hypot(...sub(a.low.map((v, k) => (v + a.high[k]) / 2), at)) - Math.hypot(...sub(b.low.map((v, k) => (v + b.high[k]) / 2), at)))[0];
  for (const [name, at] of [['corner', [3.45, 1.1, 0]], ['middle', [-0.8, 1.1, 0]], ['door', [-2.5, 1.1, 0]], ['lintel', [-1.95, 2.1, 0]], ['window', [0.1, 1.4, 0]]]) {
    const gone = nearest(at), rest = solids.filter((s) => s !== gone), round = rest.filter((s) => s.low.every((v, k) => v < gone.high[k] + 0.006 && s.high[k] > gone.low[k] - 0.006));
    await t.test(`without stone/${gone.number}, ${name}`, () => dark(light(rest, levelsOf(model, gone.number), 60, round), `without stone/${gone.number}`, 6));
  }
});

test('no light at the crossings of small things: a corner with a lintel, and blocks that cover each other in part', async (t) => {
  const corner = { stone: { courses: { path: [[0, 0], [2.1, 0], [2.1, 1.5]], rows: 5, stone: [0.6, 0.246], gap: 0.004, openings: [{ name: 'door', stretch: 0, from: 0.6, to: 1.2, rows: [0, 3] }] }, thick: 0.3, ...stone } };
  // As sticks, which are boxes. From corner to corner.
  const beam = ([x, y, z], [X, Y, Z]) => ({ stick: [[(x + X) / 2, (y + Y) / 2, z], [(x + X) / 2, (y + Y) / 2, Z]], wide: X - x, thick: Y - y, ...stone }), low = beam([0, 0, 0], [1, 0.5, 0.5]);
  for (const [name, pieces] of Object.entries({
    corner, over: { low, high: beam([0.5, 0.504, 0.2], [1.5, 1, 0.7]) }, beside: { low, other: beam([1.004, 0.2, 0.2], [2, 0.8, 0.8]) },
    flush: { low, high: beam([0.5, 0.504, 0], [1.5, 1, 0.5]) },
  })) await t.test(name, () => { const model = drawn(file(pieces)); dark(light(boxes(model.pieces), levelsOf(model), 60), name, name === 'corner' ? 60 : 4); });
});

test('trim is only drawn, with the number of its piece, and goes where that goes', () => {
  const text = file({ post: { ...POST, trim: [BOLT, BLOCK] } }), plain = file({ post: POST }), made = build(text), without = build(plain);
  assert.deepEqual([made.text, made.mass, made.fastenings], [without.text, without.mass, without.fastenings]);
  assert.deepEqual(made.pieces.map((p) => p.solid), without.pieces.map((p) => p.solid));
  const model = drawn(text);
  // 5 cm is more than 4.4 and less than 11. 20 cm is always drawn.
  assert.deepEqual(model.levels.map((names) => names.toSorted()), [...[0, 1, 2].map((level) => ['copper', 'iron', 'spar'].map((look) => `${look}_0_LOD${level}`)), ['copper_0_LOD3', 'spar_0_LOD3']]);
  assert.deepEqual(model.draws, [3, 3, 3, 2]);
  const spans = (names, [y, Y, z, Z], wide) => {
    const list = triangles(model.document, names);
    for (const [number, x] of [0.56, 1.56, -0.56, -1.56].entries()) {
      const all = list.filter((t) => t.number === number).flatMap((t) => t.p), found = [0, 1, 2].flatMap((i) => [Math.min(...all.map((p) => p[i])), Math.max(...all.map((p) => p[i]))]);
      const wanted = [x - wide / 2, x + wide / 2, y, Y, z, Z];
      assert.ok(found.every((v, i) => Math.abs(v - wanted[i]) < 1e-3), `${names} of post/${number}: ${found}, not ${wanted}`);
    }
  };
  for (const level of [0, 1, 2]) spans([`iron_0_LOD${level}`], [0.275, 0.425, -0.15, -0.1], 0.05);
  for (const level of [0, 1, 2, 3]) spans([`copper_0_LOD${level}`], [0.6, 0.8, -0.3, -0.1], 0.2);
});

const SKEW = [2 / 3, 2 / 3, 1 / 3], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const along = (at, way, far) => at.map((v, i) => v + way[i] * far), unit = (v) => v.map((c) => c / Math.hypot(...v));
/** Bolts of 5, 30 and 80 mm, so many that every step is worth it: what is asked of four steps needs them all. */
const MANY = [0.005, 0.03, 0.08].map((wide, i) => ({ turned: [[0, wide / 2], [0.01, wide / 2]], at: [-5, i, 0], along: [0, 0, 1], look: 'slate', row: { count: 10, step: [0, 0, 0.1] } }));
const FOUR = (pieces) => drawn(file({ ...pieces, rack: { stick: [[-5, -1, 0], [-5, -0.5, 0]], wide: 0.2, thick: 0.2, ...oak, trim: MANY } }, { stands: 'loose' }));

test('trim goes by its own width: the middle one of its three sizes', () => {
  // All are 1 m apart, on a post far below. Flat heads, a strip, and spokes of 60 cm, upright and slanting.
  const shapes = [
    (at, wide) => ({ stick: [at, along(at, [0, 0, 1], wide / 8)], wide, thick: wide }),
    (at, wide) => ({ stick: [at, along(at, SKEW, wide / 8)], wide, thick: 1.5 * wide }),
    (at, wide) => ({ turned: [[0, wide / 2], [wide / 8, wide / 2]], at, along: [0, 0, 1] }),
    (at, wide) => ({ turned: [[0, wide / 2], [wide / 8, wide / 2]], at, along: SKEW }),
    (at, wide) => ({ stick: [at, along(at, [0, 1, 0], 0.6)], wide, thick: wide }),
    (at, wide) => ({ stick: [at, along(at, SKEW, 0.6)], wide, thick: wide }),
    (at, wide) => ({ stick: [at, along(at, SKEW, 0.6)], wide: wide / 4, thick: wide }),
    (at, wide) => ({ turned: [[0, wide / 2], [0.6, wide / 2]], at, along: SKEW }),
    (at, wide) => ({ block: [[0, 0], [0.6, 0], [0.6, wide], [0, wide]], thick: wide / 8, at, along: SKEW }),
  ];
  const all = LEFT_OUT.slice(1).flatMap((limit) => [0.96, 1.04].flatMap((part) => shapes.map((shape, kind) => ({ shape, kind, wide: part * limit }))));
  const model = FOUR({ post: { stick: [[0, -3, 0], [0, -2, 0]], wide: 0.2, thick: 0.2, ...oak, trim: all.map(({ shape, wide }, i) => ({ ...shape([i, 0, 0], wide), look: 'iron' })) } });
  assert.equal(model.levels.length, 4);
  for (const [step, limit] of LEFT_OUT.entries()) {
    const there = new Set(visible(model, step).filter((t) => t.look === 'iron').map((t) => Math.floor(t.p[0][0] + 0.2)));
    for (const [i, { kind, wide }] of all.entries()) assert.equal(there.has(i), wide >= limit, `shape ${kind}, ${wide} m wide, at step ${step}`);
  }
});

test('pieces are drawn at every step, however thin', () => {
  const model = FOUR({ peg: { stick: [[0, 0, 0], [0, 0.5, 0]], wide: 0.005, thick: 0.005, ...oak }, pin: { turned: [[0, 0.002], [0.5, 0.002]], at: [1, 0, 0], along: [0, 1, 0], ...oak } });
  for (const level of [0, 1, 2, 3]) assert.deepEqual([...new Set(visible(model, level).map((t) => t.number))].sort(), [0, 1, 2]);
});

test('turned pieces get fewer sides, but none moves by more than its step leaves out', () => {
  const radii = [0.01, 0.03, 0.05, 0.1, 0.2, 0.4, 0.7, 0.9, 1.5, 3];
  const model = FOUR(Object.fromEntries(radii.map((r, i) => [`drum${i}`, { turned: [[0, r], [0.5, r / 2], [1, r]], at: [10 * i, 0, 0], along: [0, 1, 0], ...oak }])));
  assert.equal(model.levels.length, 4);
  const lists = model.levels.map((_, level) => visible(model, level));
  for (const [i, r] of radii.entries()) {
    const own = lists.map((list) => list.filter((t) => t.number === i));
    for (const step of [1, 2, 3]) assert.ok(own[step].length <= own[step - 1].length, `radius ${r}: ${own.map((list) => list.length)}`);
    for (let n = 0; n < 97; n++) for (const [up, wide] of [[0.1, 0.9 * r], [0.49, 0.51 * r]]) {
      const way = [Math.cos((n * 2 * Math.PI) / 97), 0, Math.sin((n * 2 * Math.PI) / 97)];
      const edge = own.map((list) => meets(list, [10 * i, up, 0], way).at(-1)?.far);
      for (const [step, limit] of LEFT_OUT.entries()) {
        const text = `radius ${r}, step ${step}, ${up} m up: ${edge}, round would be ${wide}`;
        assert.ok(Math.abs(edge[step] - edge[0]) <= limit + 1e-5, text);
        // Its solid has 16 sides, and what is drawn stays within 2 cm of that: round is only for what is less than 2 m wide.
        if (r < 1) assert.ok(Math.abs(edge[step] - wide) <= Math.max(limit, 0.006) + 1e-5, text);
      }
    }
  }
  const { triangles: count } = drawn(file({ drum: { turned: [[0, 0.4], [1, 0.4]], at: [0, 0, 0], along: [0, 1, 0], ...oak } }));
  assert.ok(count.length >= 3 && count[2] <= 0.5 * count[0], `${count}`);
});

test('a step that saves less than a tenth is no level', () => {
  // At step 2 each box is its 12 triangles. The last step takes one of them out of ten, or out of eleven.
  const bolt = { stick: [[0.5, 0, 0], [0.5, 0.08, 0]], wide: 0.08, thick: 0.08, look: 'iron' };
  const posts = (count) => drawn(file({ post: { ...box([0, 0, 0], [0.2, 1, 0.2], oak), trim: [bolt] }, more: { ...box([0, 0, 2], [0.2, 1, 2.2], oak), row: { count: count - 1, step: [0, 0, 2] } } }, { stands: 'loose' }));
  const ten = posts(9), eleven = posts(10);
  assert.deepEqual([ten.triangles.slice(2), eleven.triangles.slice(2)], [[120, 108], [132]]);
  assert.deepEqual([ten.levels[3], eleven.levels.length], [['spar_0_LOD3'], 3]);
  for (const { triangles: count, levels } of [ten, eleven, drawn(file(SMALL)), FOUR({})]) {
    for (const [level, names] of levels.entries()) {
      assert.ok(!level || count[level] <= 0.9 * count[level - 1], `${count}`);
      assert.ok(names.every((name) => name.endsWith(`_LOD${level}`)), `${names}`);
    }
  }
});

/** What is drawn on a side at a point: its normal and wear there, worked out between the corners. */
function there(list, at, side) {
  for (const t of list) {
    const n = normal(t), size = Math.hypot(...n);
    if (dot(n, side) < 0.9999 * size || Math.abs(dot(sub(at, t.p[0]), side)) > 1e-4) continue;
    const share = [0, 1, 2].map((i) => dot(cross(sub(t.p[(i + 1) % 3], at), sub(t.p[(i + 2) % 3], at)), n) / size ** 2);
    if (share.some((v) => v < -1e-6)) continue;
    const mix = (values) => share.reduce((sum, v, i) => sum + v * values[i], 0);
    return { normal: unit([0, 1, 2].map((i) => mix(t.n.map((v) => v[i])))), wear: mix(t.wear) };
  }
  return assert.fail(`nothing is drawn at ${at}, facing ${side}`);
}

test('dark seams and worn edges are coloured and lit as round at step 1, and plain at step 2', async (t) => {
  const model = drawn(file(SMALL)), solids = boxes(model.pieces), lists = [1, 2].map((level) => visible(model, level)), close = (a, b) => Math.hypot(...sub(a, b)) < 1e-3;
  const plainly = [];
  let seams = 0, edges = 0;
  for (const { low, high } of solids) for (const z of [-1, 1]) {
    const side = [0, 0, z], middle = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, 0.15 * z];
    for (const list of lists) {
      const { normal: n, wear } = there(list, middle, side);
      assert.ok(close(n, side) && Math.abs(wear - 0.5) < 1e-3, `the middle of a stone: ${n}, ${wear}`);
    }
    for (const [axis, sign] of [[0, -1], [0, 1], [1, -1], [1, 1]]) {
      const end = (sign < 0 ? low : high)[axis], out = [0, 1, 2].map((i) => (i === axis ? sign : 0));
      if (axis === 1 && end < 0.001) continue; // It stands on the ground.
      const free = axis ? end > 1.24 : end < 0.005 || end > 2.407;
      // A seam's middle is 2 mm further. Half a millimetre before the end, away from corners.
      const at = middle.map((v, i) => (i === axis ? end + sign * (free ? -0.0005 : 0.0015) : v)), text = `${free ? 'edge' : 'seam'} at ${at}`;
      const [round, plain] = lists.map((list) => there(list, at, side));
      if (free) edges++; else seams++;
      assert.ok(free ? round.wear > 0.55 : round.wear < 0.45, `${text}: ${round.wear}`);
      const lit = dot(round.normal, out) > 0.1 && dot(round.normal, side) > 0.1;
      if (!free) assert.ok(lit, `${text} is lit as ${round.normal}`);
      else if (!lit) plainly.push(`${text} is lit as ${round.normal}`);
      assert.ok(close(plain.normal, side) && Math.abs(plain.wear - 0.5) < 1e-3, `${text} at step 2: ${plain.normal}, ${plain.wear}`);
    }
  }
  assert.ok(seams > 60 && edges >= 20, `${seams}, ${edges}`);
  for (const { p, n, wear, ...more } of lists[1]) assert.ok(wear.every((v) => Math.abs(v - 0.5) < 1e-3) && n.every((one) => close(one, unit(normal({ p, ...more })))), `${p}: ${wear}, ${n}`);
  await t.test('free edges are lit as round too', () => assert.ok(!plainly.length, `${plainly.length} of ${edges}: ${plainly[0]}`));
});

/** Sticks and blocks, upright and slanting, turned pieces and trim, in every kind of surface: without boards, with one, with many, grain by u and by v. */
const KIT = {
  post: { stick: [[0, 0, 0], [0, 1, 0]], wide: 0.2, thick: 0.15, ...oak, trim: [BOLT, { ...BOLT, stick: [[0, 1.2, 0], [0.2, 1.4, 0.1]], look: 'rope' }] },
  slant: { stick: [[2, 0, 0], along([2, 0, 0], SKEW, 1.5)], wide: 0.2, thick: 0.05, of: 'oak', look: 'deck' },
  broad: { stick: [[4, 0, 0], [4, 0, 2]], wide: 0.5, thick: 0.05, of: 'oak', look: 'deck' },
  slab: { block: [[0, 0], [0.8, 0], [1, 0.5], [0.3, 0.7]], at: [6, 0, 0], thick: 0.2, along: SKEW, ...stone },
  drum: { turned: [[0, 0.3], [1, 0.3]], at: [8, 0, 0], along: [0, 1, 0], ...oak },
  cone: { turned: [[0, 0.4], [1, 0.2]], at: [10, 0, 0], along: SKEW, of: 'stone', look: 'stone' },
};
let drawnKit;
const kitDrawn = () => (drawnKit ??= FOUR(KIT));

test('normals: one long, out of the front, along the side on what is flat, round on what is turned', async (test) => {
  for (const model of [drawn(file(SMALL)), kitDrawn()]) for (const level of model.levels.keys()) {
    for (const t of [...visible(model, level), ...hidden(model, level)]) {
      const front = normal(t), size = Math.hypot(...front);
      for (const n of t.n) {
        assert.ok(Math.abs(Math.hypot(...n) - 1) < 1e-4, `${n} at ${t.p}, level ${level}`);
        assert.ok(size < 1e-10 || dot(n, front) > 0.01 * size, `${n} at ${t.p}, level ${level}, whose front looks ${unit(front)}`);
      }
    }
  }
  const model = kitDrawn(), parts = Object.keys(KIT);
  for (const level of model.levels.keys()) {
    const all = visible(model, level), of = (name) => all.filter((t) => t.number === parts.indexOf(name) && t.look === KIT[name].look);
    const flat = (name, at, side) => {
      const { normal: n } = there(of(name), at, side);
      assert.ok(Math.hypot(...sub(n, side)) < 1e-3, `${name} at ${at}, level ${level}: ${n}, not ${side}`);
    };
    for (const sign of [-1, 1]) {
      flat('post', [sign * 0.1, 0.5, 0], [sign, 0, 0]);
      flat('post', [0, 0.5, sign * 0.075], [0, 0, sign]);
      flat('broad', [4.1, sign * 0.025, 0.7], [0, sign, 0]);
      const way = SKEW.map((v) => sign * v);
      flat('slant', along([2, 0, 0], SKEW, sign < 0 ? 0 : 1.5), way);
      flat('drum', [8, sign < 0 ? 0 : 1, 0.01], [0, sign, 0]);
      flat('cone', along([10, 0, 0], SKEW, sign < 0 ? 0 : 1), way);
    }
  }
  // The long sides of turned pieces, at their corners. A cone that gets 20 cm narrower in 1 m looks that much ahead.
  for (const [name, axis, from, ahead] of [['drum', [0, 1, 0], [8, 0, 0], 0], ['cone', SKEW, [10, 0, 0], 0.2]]) for (const level of model.levels.keys()) {
    await test.test(`${name}, level ${level}`, () => {
      const up = (p) => dot(sub(p, from), axis), long = visible(model, level).filter((t) => t.number === parts.indexOf(name) && Math.max(...t.p.map(up)) - Math.min(...t.p.map(up)) > 0.5);
      assert.ok(long.length >= 6, `${long.length}`);
      for (const { p, n } of long) for (const [i, corner] of p.entries()) {
        const wanted = unit(along(unit(along(sub(corner, from), axis, -up(corner))), axis, ahead));
        assert.ok(dot(n[i], wanted) > 0.999, `${n[i]}, not ${wanted}, at ${corner}`);
      }
    });
  }
});

/** Which way a texture coordinate grows on a triangle, and how much for each metre. */
function grows({ p: [a, b, c], uv }, axis) {
  const e = sub(b, a), f = sub(c, a), n = cross(e, f), [u, v] = [uv[1][axis] - uv[0][axis], uv[2][axis] - uv[0][axis]], one = cross(f, n), two = cross(n, e);
  return one.map((value, i) => (u * value + v * two[i]) / dot(n, n));
}

test('texture places: the right size on flat sides, grain along the piece, never a smear', () => {
  const area = ({ uv: [a, b, c] }) => Math.abs((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
  const surface = Object.fromEntries(['stone', 'spar', 'deck', 'iron', 'rope', 'slate'].map((name) => [name, JSON.parse(readFileSync(join(library, `${name}.surface.json`), 'utf8'))]));
  const wall = drawn(file(SMALL)), kit = kitDrawn(), parts = Object.keys(KIT), is = (a, b) => Math.abs(a - b) < 0.01;
  for (const model of [wall, kit]) for (const level of model.levels.keys()) for (const t of [...visible(model, level), ...hidden(model, level)]) {
    assert.ok(t.uv.flat().every(Number.isFinite), `${t.uv} at ${t.p}`);
    const size = Math.hypot(...normal(t));
    // The most squeezed is a plank of 50 cm on a board of 28.
    if (size > 1e-7) assert.ok((area(t) * surface[t.look].size ** 2) / size > 0.3, `${t.look}, level ${level}: ${t.uv} at ${t.p}`);
  }
  const real = (t, text) => {
    const [u, v] = [0, 1].map((axis) => grows(t, axis).map((value) => value * surface[t.look].size));
    assert.ok(is(Math.hypot(...u), 1) && is(Math.hypot(...v), 1) && is(dot(u, v), 0), `${text}: ${u} and ${v} at ${t.p}`);
  };
  for (const level of wall.levels.keys()) {
    const front = visible(wall, level).filter((t) => t.p.every((p) => Math.abs(p[2] + 0.15) < 1e-5));
    assert.ok(front.length >= 2 * wall.pieces.length);
    for (const t of front) real(t, `stone, level ${level}`);
  }
  for (const level of kit.levels.keys()) for (const [name, axis, across] of [['post', [0, 1, 0]], ['slant', SKEW], ['broad', [0, 0, 1], 'x']]) {
    const { grain, boards, size } = surface[KIT[name].look], run = grain === 'u' ? 0 : 1;
    // Its long flat sides, without what is rounded.
    const list = visible(kit, level).filter((t) => t.number === parts.indexOf(name) && t.look === KIT[name].look && Math.abs(dot(unit(normal(t)), axis)) < 1e-4)
      .filter((t, _, all) => facing(all, unit(normal(t))) > 0.02);
    assert.ok(list.length >= 8, `${name}: ${list.length}`);
    for (const t of list) {
      const text = `${name}, level ${level}`, far = dot(grows(t, run), axis) * size, other = grows(t, 1 - run);
      assert.ok(is(Math.abs(far), 1) && is(Math.hypot(...grows(t, run)) * size, 1), `${text}: the grain runs ${grows(t, run)}, ${far} times as long`);
      assert.ok(Math.abs(dot(unit(other), axis)) < 0.01, `${text}: across the grain is ${other}`);
      if (!across) real(t, text);
      const shown = t.uv.map((uv) => uv[1 - run]);
      assert.ok(boards.length === 1 || boards.some(([from, to]) => shown.every((v) => v > from - 1e-3 && v < to + 1e-3)), `${text} shows ${shown}, more than one board`);
    }
    if (!across) continue;
    // 50 cm on a board of 28.2 cm: squeezed to nearly all of it, not to less.
    const top = list.filter((t) => Math.abs(normal(t)[1]) > 0.99 * Math.hypot(...normal(t)));
    for (const t of top) { const wide = Math.hypot(...grows(t, 1 - run)) * size; assert.ok(wide > 0.5 && wide < 0.282 / 0.5 + 0.01, `${name}, level ${level}: ${wide}`); }
  }
});

test('trim that says what it may not is refused', () => {
  const tried = (trim) => () => lay(file({ post: { ...POST, trim: [trim] } }));
  tried(BOLT)();
  refused(() => lay(file({ stone: { ...SMALL.stone, trim: [BOLT] } })), 'stone', /trim/);
  const { look, ...bare } = BOLT;
  for (const [trim, words] of [[{ ...BOLT, of: 'oak' }, /\bof\b/], [{ ...BOLT, mirror: 'x' }, /mirror/], [{ ...BOLT, grain: [0, 1, 0] }, /grain/],
    [bare, /look/], [{ ...BOLT, wide: -1 }, /wide/], [{ ...BOLT, block: [[0, 0], [1, 0], [0, 1]] }, /stick|block|shape/],
    [{ ...SMALL.stone, of: undefined }, /courses/]]) refused(tried(trim), 'post', words);
});

test('checkDrawn: closed, the right way out, and where its solid is', () => {
  const [{ solid }] = lay(file({ cube: { stick: [[0, 0.5, -0.5], [0, 0.5, 0.5]], wide: 1, thick: 1, ...oak } })).pieces;
  // Bits 1, 2 and 4 of a corner are X, Y and Z. Counter-clockwise, seen from outside.
  const SIDES = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
  const index = SIDES.flatMap(([a, b, c, d]) => [a, b, c, a, c, d]);
  const p = (more) => [0, 1, 2, 3, 4, 5, 6, 7].flatMap((n) => [1, 2, 4].map((bit, i) => (n & bit ? 0.5 + more : -0.5 - more) + (i === 1 ? 0.5 : 0)));
  const check = (mesh) => checkDrawn(mesh, solid, 'cube');
  // Corners of its own for each side, as it is drawn.
  const at = p(0), flat = { p: index.flatMap((i) => at.slice(3 * i, 3 * i + 3)), index: index.map((_, i) => i) };
  for (const fine of [flat, ...[0, 0.01, -0.01].map((more) => ({ p: p(more), index }))]) check(fine);
  for (const mesh of [{ p: at, index: index.toReversed() }, { p: at, index: index.slice(3) }, { p: flat.p, index: flat.index.slice(0, -3) }]) {
    refused(() => check(mesh), 'cube', /not a closed shape/);
  }
  for (const more of [0.03, -0.03]) refused(() => check({ p: p(more), index }), 'cube', /isn't where its solid is/);
});

test('from the command line: same bytes twice, when levels change, and what costs too much', (t) => {
  const out = folder(t);
  const cook = (pieces, most, into) => {
    const source = join(out, 'source.build.json');
    writeFileSync(source, file(pieces, { expect: { most } }));
    return spawnSync(process.execPath, [repo('tools/cooker/cook.mjs'), source, '--out', join(out, into)], { encoding: 'utf8' });
  };
  // Drawn, it is 1 by 1 by 1.2 m, in two looks. The last step leaves out the bolt of 8 cm.
  const bolt = { stick: [[0.3, 0.5, -0.6], [0.3, 0.5, -0.5]], wide: 0.08, thick: 0.08, look: 'copper' };
  const pieces = { cube: { ...box([-0.5, 0, -0.5], [0.5, 1, 0.5]), trim: [{ ...BLOCK, stick: [[0, 0.5, -0.7], [0, 0.5, -0.5]] }, bolt] } };
  const fine = (run) => assert.equal(run.status, 0, run.stderr);
  for (const into of ['first', 'again']) fine(cook(pieces, { triangles: 100000, draws: 2 }, into));
  const made = readdirSync(join(out, 'first')).sort();
  for (const name of ['try.glb', 'try.astc.glb', 'try.model.ron', 'try.pieces.ron']) assert.ok(made.includes(name), `${made}`);
  assert.deepEqual(readdirSync(join(out, 'again')).sort(), made);
  for (const name of made) assert.ok(readFileSync(join(out, 'first', name)).equals(readFileSync(join(out, 'again', name))), `${name} differs`);

  const manifest = (into) => {
    const text = readFileSync(join(out, into, 'try.model.ron'), 'utf8');
    assert.match(text, /\bpieces:\s*"try\.pieces\.ron"/);
    const levels = text.matchAll(/nodes:\s*\[([^\]]*)\],\s*min_screen_height:\s*([\d.]+)/g);
    return [...levels].map(([, nodes, height]) => ({ nodes: nodes.match(/[\w-]+/g), height: Number(height) }));
  };
  const lods = manifest('first'), across = Math.hypot(1, 1, 1.2);
  assert.deepEqual(lods.map((l) => l.nodes.toSorted()), [0, 1, 2, 3].map((level) => [`copper_0_LOD${level}`, `stone_0_LOD${level}`]));
  const heights = (into, wanted) => {
    const found = manifest(into).map((l) => l.height);
    assert.ok(found.length === wanted.length && found.every((v, i) => Math.abs(v - wanted[i]) <= 0.005 * wanted[i]), `${found}, not ${wanted}`);
  };
  // By hand, 1.855 m across: 0.429, 0.0586 and 0.0234 of the picture's height, then always.
  heights('first', [...LEFT_OUT.slice(1).map((wide) => height(across, wide)), 0]);
  const nodes = glbJson(readFileSync(join(out, 'first', 'try.glb'))).nodes.map((n) => n.name);
  for (const name of lods.flatMap((l) => l.nodes)) assert.ok(nodes.includes(name), `${name} isn't in the file`);

  // 200 m across would give 46, but 20 is the most. Then 6.31. The last step saves nothing, so there is none.
  fine(cook({ slab: box([-100, 0, -0.5], [100, 1, 0.5]) }, {}, 'long'));
  heights('long', [20, 400 / (1440 * 0.044), 0]);
  // A hundred bolts of 3 cm, 11.9 m from end to end: whichever steps are worth it, they go where 4.4 cm are two dots.
  fine(cook({ post: { ...box([0, 0, 0], [0.2, 1, 0.2], oak), trim: [{ stick: [[0.5, 0.5, 0.1], [0.5, 0.53, 0.1]], wide: 0.03, thick: 0.03, look: 'iron', row: { count: 100, step: [0.115, 0, 0] } }] } }, {}, 'bolts'));
  const bolts = manifest('bolts'), last = bolts.findLastIndex((l) => l.nodes.some((name) => name.startsWith('iron'))), wanted = height(Math.hypot(0.5 + 99 * 0.115 + 0.015, 1, 0.2), 0.044);
  for (const [level, { nodes: names }] of bolts.entries()) for (const name of names) assert.ok(name.endsWith(`_0_LOD${level}`), `${name} at level ${level}`);
  assert.ok(last < bolts.length - 1 && Math.abs(bolts[last].height - wanted) <= 0.005 * wanted, `${JSON.stringify(bolts)}, not ${wanted}`);

  const dear = [{ triangles: 10 }, { draws: 1 }].map((most) => cook(pieces, most, 'refused'));
  for (const { status, stderr } of dear) assert.ok(status && /\bcosts\b/.test(stderr), `${status}: ${stderr}`);
});
