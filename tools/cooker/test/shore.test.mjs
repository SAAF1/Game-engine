import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { before, test } from 'node:test';
import { HOUSE, drawn, ground, heights, makeShore, rockCorners, rockDetail, shoreRecipe, solidRocks } from '../make-shore.mjs';
import { cook } from '../src/cook.mjs';
import { newIO } from '../src/read.mjs';
import { folder } from './helpers.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url));
let made;
before(async () => { made = await makeShore(library); });

test('the shore is sound, the same every time, and within its triangles', async () => {
  const again = await makeShore(library), io = await newIO();
  const near = Object.values(made.counts).reduce((sum, c) => sum + c[0], 0);
  assert.ok(near < 280_000, `${near} triangles nearby`);
  for (const [name, bytes] of Object.entries(made.models)) {
    assert.ok(Buffer.from(bytes).equals(again.models[name]), `${name} is not the same every time`);
    for (const mesh of (await io.readBinary(bytes)).getRoot().listMeshes()) for (const semantic of ['POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1']) {
      assert.ok(mesh.listPrimitives()[0].getAttribute(semantic).getArray().every(Number.isFinite), `${name} ${mesh.getName()} ${semantic}`);
    }
  }
});

test('the ground keeps to the outline of the scene', () => {
  // Heights the scene's cameras, boathouse and shallow water rely on.
  assert.ok(ground(-74, 18) < 1.5, 'the camera of view C would be in the ground');
  assert.ok(Math.abs(ground(-54, 0) + 3) < 0.15);
  assert.ok(Math.abs(ground(-26, 40) + 8) < 0.15);
  for (let z = -50; z < 90; z += 5) assert.ok(Math.abs(ground(-70, z)) < 0.4, `water's edge at z ${z}: ${ground(-70, z)}`);
  assert.ok(Math.abs(ground(HOUSE[0], HOUSE[2]) - HOUSE[1]) < 0.1);
  const grid = heights(41, 12);
  assert.equal(grid.heights.length, 41 * 41);
});

test('the ground\'s collisions follow it without holes, down to 8 m under the sea', () => {
  const blocks = made.solids.shore.filter((s) => s.hull.length === 8 && s.hull[0][0] === s.hull[1][0]);
  const over = (x, z) => blocks.filter(({ hull }) => x >= hull[2][0] && x < hull[0][0] && z >= hull[0][2] && z < hull[1][2]);
  const off = { beach: 0, hill: 0, gully: 0 };
  for (let x = -157.3; x < -26.5; x += 1.7) for (let z = -50.3; z < 95; z += 2.3) {
    const [block, ...more] = over(x, z);
    assert.ok(block && !more.length, `${x}, ${z}: ${more.length ? 'two blocks' : 'a hole'}`);
    // The top of a hull over four corners is the higher of its two ways to fold.
    const [a, b, c, d] = block.hull, u = (a[0] - x) / (a[0] - c[0]), v = (z - a[2]) / (b[2] - a[2]), on = (p, q, r, s, t) => p + s * (q - p) + t * (r - p);
    const one = u + v < 1 ? on(a[1], c[1], b[1], u, v) : on(d[1], b[1], c[1], 1 - u, 1 - v), two = u > v ? on(c[1], a[1], d[1], 1 - u, v) : on(b[1], d[1], a[1], u, 1 - v), behind = Math.abs(z - HOUSE[2]) < 7;
    // Bumps on the slip's bed are finer than the blocks.
    if (behind && x > -95) continue;
    const where = x > -95 ? 'beach' : behind ? 'gully' : 'hill';
    off[where] = Math.max(off[where], Math.abs(Math.max(one, two) - drawn(x, z)));
  }
  assert.ok(off.beach < 0.2, `${off.beach} m off`);
  // The blocks are coarser there, worst in the gully behind the house. One height map will replace them.
  assert.ok(off.hill < 1.4, `${off.hill} m off on the hill`);
  assert.ok(off.gully < 2.3, `${off.gully} m off in the gully`);
});

test('a rock is as solid as it is drawn', () => {
  // How far a set of points reaches in a direction; a convex shape is all of these together.
  const reach = (points, d) => Math.max(...points.map((p) => p[0] * d[0] + p[1] * d[1] + p[2] * d[2]));
  const ways = Array.from({ length: 60 }, (_, i) => { const y = 1 - (2 * i + 1) / 60, a = i * 2.39996, r = Math.sqrt(1 - y * y); return [Math.cos(a) * r, y, Math.sin(a) * r]; });
  const rocks = solidRocks(), all = [...made.solids.shore, ...made.solids.beach].map((s) => s.hull);
  assert.ok(rocks.length > 60);
  for (const { k, r, close } of rocks) {
    assert.ok(all.every((h) => !h || h.length <= 200));
    const drawn = rockCorners(k, rockDetail(k)), solid = all.find((h) => h && drawn.some((p) => p.every((v, i) => v === h[0][i])));
    assert.ok(solid, `rock ${k} has no collision shape`);
    for (const d of ways) assert.ok(Math.abs(reach(drawn, d) - reach(solid, d)) < 0.06 * r, `rock ${k}, ${r.toFixed(1)} m: ${(reach(drawn, d) - reach(solid, d)).toFixed(3)} m between picture and collision`);
  }
});

/** The triangles of one material at the finest level. */
async function triangles(model, material) {
  const node = (await (await newIO()).readBinary(made.models[model])).getRoot().listNodes().find((n) => n.getName().replace('_LOD0', '') === material), [part] = node.getMesh().listPrimitives();
  const p = part.getAttribute('POSITION').getArray(), index = part.getIndices().getArray();
  return Array.from({ length: index.length / 3 }, (_, t) => [0, 1, 2].map((k) => { const i = index[t * 3 + k] * 3; return [p[i], p[i + 1], p[i + 2]]; }));
}

test('the drawn ground has no slits, and rocks and bushes stand on it', async () => {
  const cells = new Map(), key = (x, z) => `${Math.floor(x / 8)},${Math.floor(z / 8)}`;
  for (const t of [...await triangles('shore', 'turf'), ...await triangles('shore', 'pebbles')]) {
    const [xs, zs] = [t.map((c) => c[0]), t.map((c) => c[2])];
    for (let i = Math.floor(Math.min(...xs) / 8); i <= Math.floor(Math.max(...xs) / 8); i++) for (let j = Math.floor(Math.min(...zs) / 8); j <= Math.floor(Math.max(...zs) / 8); j++) { const at = `${i},${j}`; if (!cells.has(at)) cells.set(at, []); cells.get(at).push(t); }
  }
  const top = (x, z) => (cells.get(key(x, z)) ?? []).reduce((best, [a, b, c]) => {
    const area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]), u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / area, w = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
    return u >= -1e-4 && w >= -1e-4 && u + w <= 1 + 1e-4 ? Math.max(best, a[1] + u * (b[1] - a[1]) + w * (c[1] - a[1])) : best;
  }, -Infinity);
  for (let z = -259; z < 259; z += 0.37) for (let x = -98; x < -80; x += 0.23) assert.ok(top(x, z) > -1, `a slit at ${x.toFixed(2)}, ${z.toFixed(2)}`);
  for (let z = -250; z < 250; z += 7.3) for (let x = -360; x < -30; x += 5.9) assert.ok(Math.abs(top(x, z) - drawn(x, z)) < 0.01, `drawn(${x.toFixed(1)}, ${z.toFixed(1)}) isn't the picture's ground`);
  // Every rock and bush is a lump of its own; its corners touch only each other.
  for (const [model, materials] of [['shore', ['rock', 'turf_gorse', 'turf_heather']], ['beach', ['rock', 'turf_gorse', 'turf_heather']]]) for (const material of materials) {
    const list = await triangles(model, material), home = new Map(), find = (a) => { while (home.get(a) !== a) a = home.get(a); return a; };
    for (const t of list) { const names = t.map(String); for (const n of names) if (!home.has(n)) home.set(n, n); home.set(find(names[1]), find(names[0])); home.set(find(names[2]), find(names[0])); }
    const lumps = new Map();
    for (const t of list) { const to = find(String(t[0])); if (!lumps.has(to)) lumps.set(to, []); lumps.get(to).push(...t); }
    assert.ok(lumps.size > 2, `${model} ${material}: ${lumps.size}`);
    for (const lump of lumps.values()) {
      const above = lump.map((c) => c[1] - top(c[0], c[2])), [x, , z] = lump[0];
      assert.ok(Math.min(...above) < 0.02, `${model}: ${material} floats at ${x.toFixed(1)}, ${z.toFixed(1)}`);
      assert.ok(Math.max(...above) > 0.05, `${model}: ${material} is buried at ${x.toFixed(1)}, ${z.toFixed(1)}`);
    }
  }
});

test('far levels of the beach draw only what they should', async (t) => {
  const at = folder(t);
  writeFileSync(join(at, 'beach.glb'), made.models.beach);
  const { report } = await cook({ ...shoreRecipe('beach', made.solids.beach), source: join(at, 'beach.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' } }, join(at, 'out'));
  assert.deepEqual(report.detailLevels.map((l) => l.triangles), made.counts.beach);
  assert.ok(report.detailLevels[2].triangles < 5000);
});

test('things that stand still get collisions but don\'t float', async (t) => {
  const at = folder(t);
  writeFileSync(join(at, 'boathouse.glb'), made.models.boathouse);
  const recipe = { ...shoreRecipe('boathouse', made.solids.boathouse), source: join(at, 'boathouse.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' } };
  const { report, outputs } = await cook(recipe, join(at, 'out')), text = new TextDecoder().decode(outputs.get('boathouse.model.ron'));
  assert.equal(report.collisionShapes, made.solids.boathouse.length);
  assert.match(text, /colliders: Compound/);
  assert.match(text, /float: None/);
  await assert.rejects(cook({ ...recipe, ship: { hull: ['x'] } }, join(at, 'out2')), /`solids` beside `ship`/);
});
