import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { before, test } from 'node:test';
import { HOUSE, drawn, ground, heights, makeShore, rockCorners, rockDetail, shoreRecipe, solidRocks } from '../make-shore.mjs';
import sharp from 'sharp';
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

test('people stand on the ground they see, all over the shore', async () => {
  const { ground, png } = made, { data, info } = await sharp(png).toColourspace('grey16').raw({ depth: 'ushort' }).toBuffer({ resolveWithObject: true }), grey = new Uint16Array(data.buffer, data.byteOffset, data.length / 2);
  assert.equal(info.channels, 1);
  const [x0, z0] = [ground.at[0] - ((info.width - 1) * ground.spacing) / 2, ground.at[2] - ((info.height - 1) * ground.spacing) / 2], high = (i, j) => ground.low + (grey[j * info.width + i] / 65535) * (ground.high - ground.low);
  // The same triangles as the engine's: each cell is cut from its low corner to its high one.
  const stand = (x, z) => { const [a, b] = [(x - x0) / ground.spacing, (z - z0) / ground.spacing], [i, j] = [Math.floor(a), Math.floor(b)], [u, v] = [a - i, b - j]; return u > v ? high(i, j) * (1 - u) + high(i + 1, j) * (u - v) + high(i + 1, j + 1) * v : high(i, j) * (1 - v) + high(i, j + 1) * (v - u) + high(i + 1, j + 1) * u; };
  const off = { near: [0], hill: [0], slip: [0] }, steep = [], gap = (x, z) => Math.abs(stand(x, z) - drawn(x, z));
  for (let x = -369.3; x < -26.5; x += 0.83) for (let z = -259.3; z < 259.5; z += 1.13) {
    const where = x > -80 && x < -64 && Math.abs(z - HOUSE[2]) < 4 ? 'slip' : x > -100 ? 'near' : 'hill';
    off[where].push(gap(x, z));
    if (where === 'hill' && gap(x, z) > 0.1) steep.push([x, z]);
  }
  // The worst place is rarely on that grid, so look closely round the bad ones.
  for (const [x, z] of steep) for (let a = -0.6; a <= 0.6; a += 0.1) for (let b = -0.6; b <= 0.6; b += 0.1) if (x + a > -369.9) off.hill[0] = Math.max(off.hill[0], gap(x + a, z + b));
  const worst = Object.fromEntries(Object.entries(off).map(([where, list]) => [where, list.reduce((a, b) => Math.max(a, b))]));
  const share = off.hill.filter((d) => d > 0.1).length / off.hill.length;
  // Sharp edges between the drawn triangles fall between the points of the map.
  assert.ok(worst.near < 0.1 && worst.slip < 0.1 && worst.hill < 0.75 && share < 0.01, JSON.stringify({ ...worst, share }));
});

test('a rock is as solid as it is drawn', () => {
  // How far a set of points reaches in a direction; a convex shape is all of these together.
  const reach = (points, d) => Math.max(...points.map((p) => p[0] * d[0] + p[1] * d[1] + p[2] * d[2]));
  const ways = Array.from({ length: 60 }, (_, i) => { const y = 1 - (2 * i + 1) / 60, a = i * 2.39996, r = Math.sqrt(1 - y * y); return [Math.cos(a) * r, y, Math.sin(a) * r]; });
  const rocks = solidRocks(), all = [...made.solids.rocks, ...made.solids.beach].map((s) => s.hull);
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
  const nodes = (await (await newIO()).readBinary(made.models[model])).getRoot().listNodes().filter((n) => n.getName().replace(/_(LOD0|south|north|near|inland)$/, '') === material);
  assert.ok(nodes.length, `${model} has no ${material}`);
  return nodes.flatMap((node) => {
    const [part] = node.getMesh().listPrimitives(), p = part.getAttribute('POSITION').getArray(), index = part.getIndices().getArray();
    return Array.from({ length: index.length / 3 }, (_, t) => [0, 1, 2].map((k) => { const i = index[t * 3 + k] * 3; return [p[i], p[i + 1], p[i + 2]]; }));
  });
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
  for (const [model, materials] of [['rocks', ['rock']], ['shore', ['turf_gorse', 'turf_heather']], ['beach', ['rock', 'turf_gorse', 'turf_heather']]]) for (const material of materials) {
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
  const { report } = await cook({ ...shoreRecipe('beach', made), source: join(at, 'beach.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' } }, join(at, 'out'));
  assert.deepEqual(report.detailLevels.map((l) => l.triangles), made.counts.beach);
  assert.ok(report.detailLevels[2].triangles < 5000);
});

test('things that stand still get collisions but don\'t float', async (t) => {
  const at = folder(t);
  writeFileSync(join(at, 'boathouse.glb'), made.models.boathouse);
  const recipe = { ...shoreRecipe('boathouse', made), source: join(at, 'boathouse.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' } };
  const { report, outputs } = await cook(recipe, join(at, 'out')), text = new TextDecoder().decode(outputs.get('boathouse.model.ron'));
  assert.equal(report.collisionShapes, made.solids.boathouse.length);
  assert.match(text, /colliders: Compound/);
  assert.match(text, /float: None/);
  await assert.rejects(cook({ ...recipe, ship: { hull: ['x'] } }, join(at, 'out2')), /`solids` beside `ship`/);
});

test('a height map that the engine would refuse is refused here', async (t) => {
  const at = folder(t), { ground, png } = made;
  writeFileSync(join(at, 'shore.glb'), made.models.shore);
  writeFileSync(join(at, ground.file), png);
  await sharp({ create: { width: 8, height: 8, channels: 3, background: 'red' } }).png().toFile(join(at, 'color.png'));
  writeFileSync(join(at, 'cut.png'), png.subarray(0, png.length / 2));
  await sharp(new Uint16Array(4), { raw: { width: 2, height: 2, channels: 1 } }).toColourspace('grey16').png().toFile(join(at, 'tiny.png'));
  const recipe = (change, more) => ({ ...shoreRecipe('shore', made), ground: { ...ground, ...change }, source: join(at, 'shore.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' }, ...more });
  const { outputs } = await cook(recipe(), join(at, 'out'));
  assert.ok(Buffer.from(outputs.get(ground.file)).equals(png));
  assert.match(new TextDecoder().decode(outputs.get('shore.model.ron')), /ground: \(file: "shore\.ground\.png", spacing: 0\.5, /);
  for (const [change, reason] of [[{ file: 'color.png' }, /16 bits/], [{ file: 'gone.png' }, /gone\.png/], [{ file: '../a.png' }, /beside the recipe/], [{ spacing: 0 }, /spacing/], [{ low: 99 }, /low below high/], [{ at: [0, 0] }, /middle/], [{ spacing: 0.001 }, /at least 0.01/], [{ spacing: 20 }, /too wide/], [{ file: 'cut.png' }, /damaged/], [{ file: 'tiny.png' }, /4 to 8192/], [{ size: 3 }, /unknown setting size/]]) await assert.rejects(cook(recipe(change), join(at, 'out2')), reason);
  await assert.rejects(cook(recipe({}, { ship: { hull: ['x'] } }), join(at, 'out2')), /stand still/);
});
