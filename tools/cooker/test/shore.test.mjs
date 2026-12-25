import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { before, test } from 'node:test';
import { HOUSE, ground, heights, makeShore, rockCorners, shoreRecipe, solidRocks } from '../make-shore.mjs';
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
  let worst = 0;
  for (let x = -95.3; x < -26.5; x += 1.7) for (let z = -50.3; z < 95; z += 2.3) {
    const [block, ...more] = over(x, z);
    assert.ok(block && !more.length, `${x}, ${z}: ${more.length ? 'two blocks' : 'a hole'}`);
    const [a, b, c, d] = block.hull, u = (a[0] - x) / (a[0] - c[0]), v = (z - a[2]) / (b[2] - a[2]), top = (a[1] * (1 - v) + b[1] * v) * (1 - u) + (c[1] * (1 - v) + d[1] * v) * u;
    // Bumps on the slip's bed are finer than the blocks.
    if (Math.abs(z - HOUSE[2]) > 6) worst = Math.max(worst, Math.abs(top - ground(x, z)));
  }
  assert.ok(worst < 0.2, `${worst} m off`);
});

test('a rock is as solid as it is drawn', () => {
  // How far a set of points reaches in a direction; a convex shape is all of these together.
  const reach = (points, d) => Math.max(...points.map((p) => p[0] * d[0] + p[1] * d[1] + p[2] * d[2]));
  const ways = Array.from({ length: 60 }, (_, i) => { const y = 1 - (2 * i + 1) / 60, a = i * 2.39996, r = Math.sqrt(1 - y * y); return [Math.cos(a) * r, y, Math.sin(a) * r]; });
  const rocks = solidRocks(), all = [...made.solids.shore, ...made.solids.beach].map((s) => s.hull);
  assert.ok(rocks.length > 60);
  for (const { k, r, close } of rocks) {
    assert.ok(all.every((h) => !h || h.length <= 200));
  // The finest it is ever drawn: 3 close to the camera of view C, 1 on the hills.
    const drawn = rockCorners(k, close ? 3 : 1), solid = all.find((h) => h && drawn.some((p) => p.every((v, i) => v === h[0][i])));
    assert.ok(solid, `rock ${k} has no collision shape`);
    for (const d of ways) assert.ok(Math.abs(reach(drawn, d) - reach(solid, d)) < 0.06 * r, `rock ${k}, ${r.toFixed(1)} m: ${(reach(drawn, d) - reach(solid, d)).toFixed(3)} m between picture and collision`);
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
