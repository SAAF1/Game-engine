// No sea is drawn inside a thing that floats: the room that stays dry is written as one closed shape, turned outwards.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { build } from '../src/pieces.mjs';

const oak = { of: 'oak', look: 'spar' };
const board = (from, to, wide, thick) => ({ stick: [from, to], wide, thick, ...oak });
const thing = (pieces, held = []) => JSON.stringify({ name: 'try', stands: 'loose', floats: true, pieces, held: held.map(([a, b]) => ({ a, b, by: 'glue', pull: 1e5, slide: 1e5 })) });

/** In m3, after making sure that every edge has its other half, so that there is no hole in it. */
function room({ vertices, triangles }) {
  const edges = new Map();
  let all = 0;
  for (const three of triangles) {
    const [p, q, r] = three.map((i) => vertices[i]);
    all += (p[0] * (q[1] * r[2] - q[2] * r[1]) + p[1] * (q[2] * r[0] - q[0] * r[2]) + p[2] * (q[0] * r[1] - q[1] * r[0])) / 6;
    three.forEach((a, i) => edges.set(`${a} ${three[(i + 1) % 3]}`, (edges.get(`${a} ${three[(i + 1) % 3]}`) ?? 0) + 1));
  }
  for (const [edge, times] of edges) assert.equal(edges.get(edge.split(' ').reverse().join(' ')), times, `edge ${edge} is open`);
  return all;
}
const reach = ({ vertices }, k) => [Math.min(...vertices.map((v) => v[k])), Math.max(...vertices.map((v) => v[k]))];

/** An open box of 4 cm boards, 1 x 2 m and 0.5 m high. */
const box = () => thing({
  floor: board([0, 0.02, -1], [0, 0.02, 1], 1, 0.04),
  left: board([-0.48, 0.27, -1], [-0.48, 0.27, 1], 0.04, 0.46),
  right: board([0.48, 0.27, -1], [0.48, 0.27, 1], 0.04, 0.46),
  bow: board([-0.46, 0.27, -0.98], [0.46, 0.27, -0.98], 0.04, 0.46),
  stern: board([-0.46, 0.27, 0.98], [0.46, 0.27, 0.98], 0.04, 0.46),
}, [['left', 'floor'], ['right', 'floor'], ['bow', 'floor'], ['stern', 'floor'], ['left', 'bow'], ['left', 'stern'], ['right', 'bow'], ['right', 'stern']]);

test('the dry room in a box is the box without its boards', () => {
  const { mask } = build(box()).float, inside = 0.92 * 1.92 * 0.46, found = room(mask);
  assert.ok(found > 0.97 * inside && found < 1.12 * inside, `${found} m3, not ${inside}`);
  for (const [k, low, high] of [[0, -0.5, 0.5], [1, 0, 0.52], [2, -1, 1]]) {
    const [from, to] = reach(mask, k);
    assert.ok(from >= low - 1e-6 && to <= high + 1e-6, `along ${'xyz'[k]} it goes from ${from} to ${to}, past the boards' outside`);
  }
});

test('a beam has no room inside', () => {
  assert.equal(build(thing({ beam: board([0, 0, -1], [0, 0, 1], 0.3, 0.3) })).float.mask ?? null, null);
});

test('the dry room in the rowing boat is closed and ends at her rail', () => {
  const { float: { mask } } = build(readFileSync(new URL('../boat.build.json', import.meta.url), 'utf8'));
  assert.ok(room(mask) > 1, 'about two bathtubs are dry in her at least');
  assert.ok(reach(mask, 1)[1] < 0.56, 'and nothing above her rail');
});

test('no column of the rowing boat rounds to nothing in the text', () => {
  const { float: { columns } } = build(readFileSync(new URL('../boat.build.json', import.meta.url), 'utf8'));
  for (const { height, area } of columns) assert.ok(+height.toFixed(6) > 0 && +area.toFixed(6) > 0, `${height} m high, ${area} m2`);
});
