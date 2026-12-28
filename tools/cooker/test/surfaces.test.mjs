import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import sharp from 'sharp';
import { detailedRecipe, makeDetailedShip } from '../make-detailed-ship.mjs';
import { rightingArm } from '../src/ship.mjs';
import { makeShip } from '../make-ship.mjs';
import { cook } from '../src/cook.mjs';
import { newIO } from '../src/read.mjs';
import { cookSurfaces, lookOf, linkSurfaces, listSurfaces, readSurface, surfaceUses } from '../src/surfaces.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url));

async function small() {
  const folder = mkdtempSync(join(tmpdir(), 'surfaces-'));
  mkdirSync(join(folder, 'scans'));
  for (const map of ['diff', 'nor', 'arm']) await sharp({ create: { width: 32, height: 32, channels: 3, background: '#8080ff' } }).webp({ lossless: true }).toFile(join(folder, 'scans', `flat_${map}.webp`));
  const settings = { ...readSurface(library, 'deck'), scan: 'flat', textureSize: 32 };
  delete settings.name;
  const write = (changes = {}) => writeFileSync(join(folder, 'flat.surface.json'), JSON.stringify({ ...settings, ...changes }));
  write();
  return { folder, write };
}

test('every surface in the library can be read', () => {
  const names = listSurfaces(library);
  assert.deepEqual(names, ['canvas', 'copper', 'deck', 'iron', 'painted', 'pebbles', 'rock', 'rope', 'slate', 'spar', 'stone', 'tarred', 'turf']);
  for (const name of names) assert.ok(readSurface(library, name).size > 0);
});

test('mistakes in a surface are named', async () => {
  const { folder, write } = await small(), { look, color } = readSurface(library, 'deck');
  const wrong = [
    [{ colour: {} }, /unknown setting `colour`/], [{ color: { ...color, tnit: [1, 1, 1] } }, /unknown setting `color.tnit`/], [{ look: { ...look, wear: 5 } }, /`look.wear` is 5; it must be a number from 0 to 1/],
    [{ look: { ...look, wear: 'a lot' } }, /look.wear/], [{ variants: { side: { wear: 5 } } }, /`variants.side.wear` is 5/], [{ variants: { side: { shine: 1 } } }, /unknown setting `variants.side.shine`/], [{ look: { ...look, grime: -3 } }, /look.grime/], [{ look: { ...look, soak: null } }, /look.soak/], [{ look: { ...look, wearColor: [0.5] } }, /look.wearColor/],
    [{ look: { ...look, patina: undefined } }, /`look.patina` is missing/], [{ look: 3 }, /look must hold settings/], [{ metal: 7 }, /metal/], [{ boards: [[0.9, 0.1]] }, /boards/], [{ boards: [] }, /boards/],
    [{ textureSize: 33 }, /textureSize/], [{ textureSize: -4 }, /textureSize/], [{ roughness: 0.5 }, /roughness/], [{ size: '1' }, /size/], [{ scan: undefined }, /`scan` is missing/], [{ grain: 'x' }, /grain/],
  ];
  for (const [change, message] of wrong) { write(change); assert.throws(() => readSurface(folder, 'flat'), message, JSON.stringify(change)); }
});

test('the library is found from any folder', () => {
  const script = fileURLToPath(new URL('../cook-surfaces.mjs', import.meta.url)), at = mkdtempSync(join(tmpdir(), 'elsewhere-'));
  const run = spawnSync(process.execPath, [script, '--where'], { cwd: at, encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
  assert.equal(resolve(run.stdout.trim()), resolve(library));
});

test('an unchanged surface is not cooked again, a changed one is', async () => {
  const { folder, write } = await small(), out = join(folder, 'out');
  const first = await cookSurfaces(folder, out, {}), stamp = join(out, 'flat_color.bc7.ktx2');
  writeFileSync(stamp, 'untouched');
  assert.deepEqual(await cookSurfaces(folder, out, {}), first);
  assert.equal(readFileSync(stamp, 'utf8'), 'untouched');
  write({ metal: 1 });
  await cookSurfaces(folder, out, {});
  assert.notEqual(readFileSync(stamp).length, 'untouched'.length);
});

test('the detailed ship is sound, floats like the plain one, and links to the shared files', async () => {
  const plain = await makeShip(), { bytes, triangles } = await makeDetailedShip(library, plain.bytes), io = await newIO(), document = await io.readBinary(bytes);
  assert.ok(Buffer.from(bytes).equals((await makeDetailedShip(library, plain.bytes)).bytes), 'not the same every time');
  // What each level may cost, from the budget of the whole picture.
  triangles.forEach((count, level) => assert.ok(count < [280_000, 110_000, 40_000][level], `level ${level}: ${count} triangles`));
  const at = mkdtempSync(join(tmpdir(), 'ship-'));
  writeFileSync(join(at, 'test_ship.glb'), plain.bytes);
  writeFileSync(join(at, 'detailed_ship.glb'), bytes);
  const { outputs } = await cook({ ...detailedRecipe(plain.recipe), source: join(at, 'detailed_ship.glb'), folder: at, surfaces: { from: relative(at, library), link: '../surfaces' } }, join(at, 'out'));
  // The water and the balance differ: it works on the shape of this one, and she is closed up to her deck, with more ballast.
  const committed = readFileSync(new URL('../../../assets/cooked/test_ship/test_ship.model.ron', import.meta.url), 'utf8');
  const drag = 'drag_vertical: 0.8, drag_horizontal: 0.15,\n', shape = 'drag_vertical: 0.0, drag_horizontal: 0.0,\n        slices: (bow: -14.999, stern: 14.999, count: 24),\n';
  assert.equal(committed.split(drag).length, 2);
  const physics = (text) => text.slice(text.indexOf('colliders:'));
  const own = new TextDecoder().decode(outputs.get('detailed_ship.model.ron')), center = /center_of_mass: \(([^)]*)\)/, high = / height: [\d.]+, area: [\d.]+/g;
  const holes = (text) => [...text.matchAll(/\(middle: \(([^)]*)\)/g)].map(([, at]) => at.split(',').map(Number)), plainHoles = holes(committed);
  // Her gun ports are narrower and her planks thicker, but every hole is where the plain ship has one.
  assert.equal(holes(own).length, plainHoles.length);
  holes(own).forEach((at, n) => at.forEach((x, axis) => assert.ok(Math.abs(x - plainHoles[n][axis]) < 0.06, `hole ${n} is at ${at}`)));
  const lines = (text) => physics(text).replace(center, '').replace(high, '').split('\n').filter((line) => !line.includes('(middle: ')), plainLines = lines(committed.replace(drag, shape)), ownLines = lines(own);
  // And the edge round her hatch is solid: two sides and the after end.
  const edge = ownLines.filter((line) => !plainLines.includes(line));
  assert.deepEqual(edge.map((line) => line.match(/position: \(([^)]*)\)/)[1]), ['0.75, 1.68, -1.5', '-0.75, 1.68, -1.5', '0.0, 1.68, 0.05']);
  assert.deepEqual(ownLines.filter((line) => !edge.includes(line)), plainLines);
  // Real sailing ships right themselves from 90 to 120 degrees. Past that she has to stay over.
  const columns = [...own.matchAll(/bottom: \(([^)]*)\), height: ([\d.]+), area: ([\d.]+)/g)].map(([, at, height, area]) => { const [x, bottom, z] = at.split(',').map(Number); return { x, z, bottom, top: bottom + Number(height), area: Number(area) }; });
  const arm = (degrees) => rightingArm(columns, 344_723 / 1025, own.match(center)[1].split(',').map(Number), degrees);
  assert.equal(columns.length, 136);
  // Not at 90 exactly, where whole rows of columns lie level with the water.
  for (let heel = 5; heel <= 95; heel += 6) assert.ok(arm(heel) > 0, `no way back from ${heel} degrees`);
  for (let heel = 110; heel < 180; heel += 10) assert.ok(arm(heel) < 0, `she can't stay over at ${heel} degrees`);
  // Every plank and cloth has a tone of its own, from a number on its corners. The far level keeps them, or the ship changes color as it comes closer.
  const tones = (node) => new Set(document.getRoot().listNodes().find((n) => n.getName() === node).getMesh().listPrimitives()[0].getAttribute('TEXCOORD_1').getArray().filter((_, i) => i % 2 === 0));
  for (const part of ['canvas', 'spar_side', 'deck']) {
    const near = tones(`${part}_LOD1`), far = [...tones(`${part}_LOD2`)], kept = far.filter((tone) => near.has(tone)).length;
    assert.ok(kept > 0.9 * near.size, `${part}: the far level keeps ${kept} of ${near.size} tones`);
  }
  for (const mesh of document.getRoot().listMeshes()) for (const primitive of mesh.listPrimitives()) {
    for (const name of ['POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1']) assert.ok(primitive.getAttribute(name).getArray().every(Number.isFinite), `${mesh.getName()} ${name}`);
    const p = primitive.getAttribute('POSITION').getArray(), n = primitive.getAttribute('NORMAL').getArray(), index = primitive.getIndices().getArray();
    let inward = 0;
    for (let i = 0; i < index.length; i += 3) {
      const [a, b, c] = [index[i] * 3, index[i + 1] * 3, index[i + 2] * 3], u = [0, 1, 2].map((k) => p[b + k] - p[a + k]), v = [0, 1, 2].map((k) => p[c + k] - p[a + k]);
      const face = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
      // Slivers thinner than the rounding of the numbers, a hundredth of a millimetre, face nowhere.
      const widest = Math.max(Math.hypot(...u), Math.hypot(...v), Math.hypot(...u.map((c, k) => c - v[k])));
      if (Math.hypot(...face) > 1e-5 * widest && [0, 1, 2].reduce((sum, k) => sum + face[k] * (n[a + k] + n[b + k] + n[c + k]), 0) < -0.1 * Math.hypot(...face)) inward++;
    }
    assert.equal(inward, 0, `${mesh.getName()} has triangles facing inward`);
  }
  const uses = surfaceUses(document, { folder: '/', surfaces: { from: library, link: '../surfaces' } });
  const linked = Buffer.from(linkSurfaces(bytes, uses, 'bc7')), json = JSON.parse(linked.subarray(20, 20 + linked.readUInt32LE(12)).toString());
  const red = json.materials.find((m) => m.name === 'surface:painted/red');
  assert.equal(json.images[json.textures[red.pbrMetallicRoughness.baseColorTexture.index].source ?? json.textures[red.pbrMetallicRoughness.baseColorTexture.index].extensions.KHR_texture_basisu.source].uri, '../surfaces/painted_color.bc7.ktx2');
  assert.deepEqual(red.extras.surface, lookOf(readSurface(library, 'painted')));
});

test('the committed plank has the settings the deck has now', async () => {
  const plank = await (await newIO()).read(fileURLToPath(new URL('../../../assets/cooked/test_surface/plank.glb', import.meta.url)));
  assert.deepEqual(plank.getRoot().listMaterials()[0].getExtras().surface, lookOf(readSurface(library, 'deck')), 'run `npm run commit-assets`');
});
