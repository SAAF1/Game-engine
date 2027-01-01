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
const BACK = new Map(Array.from({ length: 65536 }, (_, n) => [Math.fround(shuffled(n)), n]));
/** The triangles of some nodes: three corners each, which piece they are, and in a hidden node which one covers them. */
function triangles(document, names) {
  const nodes = new Map(document.getRoot().listNodes().filter((n) => n.getMesh()).map((n) => [n.getName(), n]));
  return names.flatMap((name) => {
    assert.ok(nodes.has(name), `no node ${name}, only ${[...nodes.keys()]}`);
    const at = nodes.get(name).getWorldMatrix(), place = ([x, y, z]) => [0, 1, 2].map((i) => at[i] * x + at[4 + i] * y + at[8 + i] * z + at[12 + i]);
    return nodes.get(name).getMesh().listPrimitives().flatMap((primitive) => {
      const places = primitive.getAttribute('POSITION'), uv2 = primitive.getAttribute('TEXCOORD_1'), index = primitive.getIndices();
      const both = primitive.getMaterial()?.getDoubleSided() ?? false, count = (index ?? places).getCount() / 3;
      return Array.from({ length: count }, (_, t) => {
        const own = [0, 1, 2].map((c) => (index ? index.getScalar(3 * t + c) : 3 * t + c)), marks = own.map((i) => uv2.getElement(i, [0, 0]));
        const numbers = marks.map(([x]) => BACK.get(x));
        assert.ok(numbers[0] !== undefined && numbers.every((n) => n === numbers[0]), `${name}, triangle ${t} is of ${numbers}`);
        return { p: own.map((i) => place(places.getElement(i, [0, 0, 0]))), number: numbers[0], cover: name.includes('_hidden_') ? BACK.get(marks[0][1]) : undefined, both };
      });
    });
  });
}
const visible = (model, level) => triangles(model.document, model.levels[level]);
const hidden = (model, level) => triangles(model.document, model.document.getRoot().listNodes().map((n) => n.getName()).filter((n) => n.endsWith(`_hidden_LOD${level}`)));

/** Square metres of what looks exactly this way. */
const facing = (list, way) => list.map(normal).filter((n) => dot(n, way) > 0.999 * Math.hypot(...n)).reduce((sum, n) => sum + Math.hypot(...n) / 2, 0);
const boxes = (pieces) => pieces.map(({ solid: [{ box: { at, half } }] }, number) => ({ number, low: sub(at, half), high: at.map((v, i) => v + half[i]) }));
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
  // Nothing of a box gets simpler at level 2, so there is none.
  assert.deepEqual(committed.levels, [['stone_0_LOD0'], ['stone_0_LOD1']]);
  assert.deepEqual(committed.draws, [1, 1]);
  const two = drawn(file({ ...SMALL, post: box([0, 0, 1], [0.2, 1, 1.2], oak) }));
  assert.deepEqual(two.levels.map((names) => names.toSorted()), [['spar_0_LOD0', 'stone_0_LOD0'], ['spar_0_LOD1', 'stone_0_LOD1']]);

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
  const model = drawn(file(SMALL)), list = visible(model, 0), solids = boxes(model.pieces), points = [];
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
    assert.ok(meets(list, from, way).some((hit) => hit.front), `light at ${x}, ${y}, from z = ${z}, by ${dx}, ${dy}`);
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
    for (const { p, number } of left) {
      for (const at of [...p, [0, 1, 2].map((i) => (p[0][i] + p[1][i] + p[2][i]) / 3)]) assert.ok(!within(gone, at, -0.006), `stone/${number} is in the hole at ${at}, level ${level}`);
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
      assert.ok(rest.some((s) => within(s, at, 0.006)) && !rest.some((s) => within(s, at, -0.012)), `no side of a stone is at ${at}: ${text}`);
    }
    // The outline, 3 cm or more from corners and joints: from open to shut, straight from in front.
    const open = (x, y) => !meets(left, [x, y, -1], [0, 0, 1]).length, outline = [];
    const edge = (at, axis, sign) => {
      let [free, shut] = [0, (gone.high[axis] - gone.low[axis]) / 2 + 0.03];
      const place = (far) => at.map((v, i) => (i === axis ? v + sign * far : v));
      assert.ok(open(...at) && !open(...place(shut)), `${at}, level ${level}`);
      for (let n = 0; n < 12; n++) { const half = (free + shut) / 2; if (open(...place(half))) free = half; else shut = half; }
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
  // A pixel, where level 1 takes over, is 6 mm.
  for (const [i, off] of edges[0].entries()) assert.ok(Math.abs(off - edges[1][i]) <= 0.006, `edge ${i}: ${off} and ${edges[1][i]}`);
});

/** Bolts of 5 cm and a block of 20 cm in front of a post, both 6 cm from its middle. */
const BOLT = { stick: [[0.56, 0.3, -0.15], [0.56, 0.3, -0.1]], wide: 0.05, thick: 0.05, look: 'iron', row: { count: 2, step: [0, 0.1, 0] } };
const BLOCK = { stick: [[0.56, 0.7, -0.3], [0.56, 0.7, -0.1]], wide: 0.2, thick: 0.2, look: 'copper' };
const POST = { stick: [[0.5, 0, 0], [0.5, 1, 0]], wide: 0.2, thick: 0.2, ...oak, row: { count: 2, step: [1, 0, 0] }, mirror: 'x' };

test('trim is only drawn, with the number of its piece, and goes where that goes', () => {
  const text = file({ post: { ...POST, trim: [BOLT, BLOCK] } }), plain = file({ post: POST }), made = build(text), without = build(plain);
  assert.deepEqual([made.text, made.mass, made.fastenings], [without.text, without.mass, without.fastenings]);
  assert.deepEqual(made.pieces.map((p) => p.solid), without.pieces.map((p) => p.solid));
  const model = drawn(text);
  // By size: all, then what has 11 cm or more, then none.
  assert.deepEqual(model.levels.map((names) => names.toSorted()), [['copper_0_LOD0', 'iron_0_LOD0', 'spar_0_LOD0'], ['copper_0_LOD1', 'spar_0_LOD1'], ['spar_0_LOD2']]);
  assert.deepEqual(model.draws, [3, 2, 1]);
  const spans = (names, [y, Y, z, Z], wide) => {
    const list = triangles(model.document, names);
    for (const [number, x] of [0.56, 1.56, -0.56, -1.56].entries()) {
      const all = list.filter((t) => t.number === number).flatMap((t) => t.p), found = [0, 1, 2].flatMap((i) => [Math.min(...all.map((p) => p[i])), Math.max(...all.map((p) => p[i]))]);
      const wanted = [x - wide / 2, x + wide / 2, y, Y, z, Z];
      assert.ok(found.every((v, i) => Math.abs(v - wanted[i]) < 1e-3), `${names} of post/${number}: ${found}, not ${wanted}`);
    }
  };
  spans(['iron_0_LOD0'], [0.275, 0.425, -0.15, -0.1], 0.05);
  for (const level of [0, 1]) spans([`copper_0_LOD${level}`], [0.6, 0.8, -0.3, -0.1], 0.2);
});

test('a round thing has fewer sides at level 2', () => {
  const { triangles: count } = drawn(file({ drum: { turned: [[0, 0.4], [1, 0.4]], at: [0, 0, 0], along: [0, 1, 0], ...oak } }));
  assert.ok(count.length === 3 && count[0] >= count[1] && count[2] <= 0.9 * count[1], `${count}`);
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
  // Drawn, it is 1 by 1 by 1.2 m, in two looks.
  const pieces = { cube: { ...box([-0.5, 0, -0.5], [0.5, 1, 0.5]), trim: [{ ...BLOCK, stick: [[0, 0.5, -0.7], [0, 0.5, -0.5]] }] } };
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
  assert.deepEqual(lods.map((l) => l.nodes.toSorted()), [['copper_0_LOD0', 'stone_0_LOD0'], ['copper_0_LOD1', 'stone_0_LOD1'], ['stone_0_LOD2']]);
  // Twice R is the whole diagonal: 0.286 and 0.0156 of the picture's height, then always.
  for (const [i, height] of [across / (1080 * 0.006), across / (1080 * 0.11), 0].entries()) assert.ok(Math.abs(lods[i].height - height) <= 0.01 * height, `${lods[i].height}, not ${height}`);
  const nodes = glbJson(readFileSync(join(out, 'first', 'try.glb'))).nodes.map((n) => n.name);
  for (const name of lods.flatMap((l) => l.nodes)) assert.ok(nodes.includes(name), `${name} isn't in the file`);

  // 200 m across would give 31, but 20 is the most. There is no level 2, so level 1 goes on.
  fine(cook({ slab: box([-100, 0, -0.5], [100, 1, 0.5]) }, {}, 'long'));
  assert.deepEqual(manifest('long').map((l) => l.height), [20, 0]);

  const dear = [{ triangles: 10 }, { draws: 1 }].map((most) => cook(pieces, most, 'refused'));
  for (const { status, stderr } of dear) assert.ok(status && /\bcosts\b/.test(stderr), `${status}: ${stderr}`);
});
