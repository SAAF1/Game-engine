import assert from 'node:assert/strict';
import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import sharp from 'sharp';
import { cook, readRecipe } from '../src/cook.mjs';
import { findLods, nameDrawnNodes } from '../src/lods.mjs';
import { mipmaps } from '../src/mips.mjs';
import { Poser, comparePoses } from '../src/poses.mjs';
import { newIO, readModel } from '../src/read.mjs';
import { cookedSize } from '../src/textures.mjs';
import { folder, triangles } from './helpers.mjs';

const flat = (width, height, pixel) => ({
  width, height, data: Uint8Array.from({ length: width * height * 4 }, (_, i) => pixel((i >> 2) % width, Math.floor((i >> 2) / width))[i % 4]),
});

test('color is averaged as light, data as numbers', () => {
  const checks = flat(8, 8, (x, y) => ((x + y) % 2 ? [255, 255, 255, 255] : [0, 0, 0, 255]));
  assert.equal(mipmaps(checks, { kind: 'color' })[1].data[0], 188);
  assert.equal(mipmaps(checks, { kind: 'data' })[1].data[0], 128);
});

test('hidden pixels do not bleed into the edge of a cut-out', () => {
  const half = flat(4, 4, (x) => (x % 2 ? [200, 100, 50, 255] : [0, 255, 0, 0]));
  assert.deepEqual([...mipmaps(half, { kind: 'color' })[1].data.slice(0, 4)], [200, 100, 50, 128]);
});

test('thin hair stays as dense in small mipmaps', () => {
  const strands = flat(64, 64, (x) => [90, 60, 40, x % 8 < 2 ? 255 : 0]);
  const share = ({ data }) => data.filter((a, i) => i % 4 === 3 && a >= 128).length / (data.length / 4);
  const without = mipmaps(strands, { kind: 'color' }), kept = mipmaps(strands, { kind: 'color', cutoff: 0.5 });
  assert.equal(share(kept[0]), 0.25);
  assert.equal(share(without[2]), 0.5);
  assert.equal(share(without[3]), 0);
  assert.ok(share(kept[3]) > 0);
});

test('normals keep unit length', () => {
  const bumps = flat(8, 8, (x) => (x % 2 ? [218, 128, 218, 255] : [38, 128, 218, 255]));
  for (const { data } of mipmaps(bumps, { kind: 'normal' })) {
    const length = Math.hypot(...[0, 1, 2].map((c) => (data[c] / 255) * 2 - 1));
    assert.ok(Math.abs(length - 1) < 0.01, `${length}`);
  }
});

test('texture sizes become whole blocks', () => {
  assert.deepEqual(cookedSize(1023, 513), [1024, 512]);
  assert.deepEqual(cookedSize(4096, 2048, 1024), [1024, 512]);
  assert.deepEqual(cookedSize(1, 1), [4, 4]);
});

test('detail levels: untagged parts are always drawn, short lists keep their last level', () => {
  const lods = findLods(triangles(['body_LOD0', 'body_LOD1', 'body_LOD2', 'hat_LOD0', 'hat_LOD1', 'sword']));
  assert.deepEqual(lods.map((l) => l.nodes), [
    ['body_LOD0', 'hat_LOD0', 'sword'], ['body_LOD1', 'hat_LOD1', 'sword'], ['body_LOD2', 'hat_LOD1', 'sword'],
  ]);
  assert.equal(lods.at(-1).min_screen_height, 0);
  assert.deepEqual(findLods(triangles(['hull', 'deck'])), []);
  assert.throws(() => findLods(triangles(['a_LOD0', 'a_LOD1']), [0.5]), /has 1 numbers, but the model has 2/);
});

test('nodes with the same name are told apart', () => {
  const document = triangles(['a', 'a', '', 'b_LOD0', 'b_LOD0']);
  assert.equal(nameDrawnNodes(document).length, 3);
  assert.deepEqual(document.getRoot().listNodes().map((n) => n.getName()), ['a', 'a_2', 'mesh', 'b_LOD0', 'b_2_LOD0']);
});

test('a moved vertex is noticed', () => {
  const [a, b] = [triangles(['x']), triangles(['x'])];
  b.getRoot().listMeshes()[0].listPrimitives()[0].getAttribute('POSITION').setElement(1, [1, 0.002, 0]);
  const { millimetres } = comparePoses(new Poser(a), new Poser(b));
  assert.ok(Math.abs(millimetres - 2) < 1e-4);
});

test('forward becomes -Z', async (t) => {
  const at = folder(t), io = await newIO();
  writeFileSync(join(at, 'arrow.glb'), await io.writeBinary(triangles(['arrow'])));
  for (const [forward, tip] of [['+X', [0, 0, -1]], ['-X', [0, 0, 1]], ['+Z', [-1, 0, 0]], [undefined, [1, 0, 0]]]) {
    const { outputs } = await cook({ source: join(at, 'arrow.glb'), folder: at, forward }, join(at, 'out'));
    const [points] = new Poser(await io.readBinary(outputs.get('arrow.glb'))).pose();
    points.slice(3, 6).forEach((v, i) => assert.ok(Math.abs(v - tip[i]) < 1e-6, `${forward}: ${points}`));
  }
});

test('WebP files are attached to materials by name', async (t) => {
  const at = folder(t), io = await newIO();
  writeFileSync(join(at, 'flag.glb'), await io.writeBinary(triangles(['flag'])));
  await sharp({ create: { width: 30, height: 18, channels: 3, background: '#a03020' } }).webp({ lossless: true }).toFile(join(at, 'red.webp'));
  const recipe = (textures) => {
    writeFileSync(join(at, 'flag.cook.json'), JSON.stringify({ source: 'flag.glb', textures }));
    return readRecipe(join(at, 'flag.cook.json'));
  };
  const { report } = await cook(recipe({ paint: { baseColor: 'red.webp', alphaMode: 'MASK' } }), join(at, 'out'));
  assert.deepEqual(report.textures[0].cooked, [32, 20]);
  assert.equal(report.textures[0].levels, 6);
  assert.ok(existsSync(join(at, 'out/flag.astc.glb')));

  await assert.rejects(cook(recipe({ pain: { baseColor: 'red.webp' } }), at), /no material "pain". The model has: paint/);
  await assert.rejects(cook(recipe({ paint: { colour: 'red.webp' } }), at), /isn't a slot. Use baseColor/);
  await assert.rejects(cook(recipe({ paint: { normal: 'blue.webp' } }), at), /no file .*blue.webp/);
  await assert.rejects(cook(recipe({ paint: { baseColor: 'red.webp', normal: 'red.webp' } }), at), /both as color and as data/);
});

test('files that Bevy cannot load are refused with advice', async (t) => {
  const at = folder(t), path = join(at, 'bad.glb');
  const glb = (json) => {
    const text = Buffer.from(JSON.stringify({ asset: { version: '2.0' }, ...json }).padEnd(400));
    const head = Buffer.alloc(20);
    [0x46546c67, 2, 20 + text.length, text.length, 0x4e4f534a].forEach((v, i) => head.writeUInt32LE(v, i * 4));
    writeFileSync(path, Buffer.concat([head, text]));
  };
  glb({ extensionsUsed: ['KHR_texture_basisu'], extensionsRequired: ['KHR_texture_basisu'] });
  await assert.rejects(readModel(path), /KHR_texture_basisu.*export PNG or WebP/);
  glb({ images: [{ name: 'skin', mimeType: 'image/ktx2', bufferView: 0 }] });
  await assert.rejects(readModel(path), /"skin" is image\/ktx2/);
  glb({ extensionsUsed: ['KHR_draco_mesh_compression'], extensionsRequired: ['KHR_draco_mesh_compression'] });
  await assert.rejects(readModel(path), /without Draco/);
  writeFileSync(path, 'not a model at all, just text');
  await assert.rejects(readModel(path), /not a .glb file/);
});

test('the source is never overwritten', async (t) => {
  const at = folder(t), source = join(at, 'x.glb');
  writeFileSync(source, await (await newIO()).writeBinary(triangles(['x'])));
  await assert.rejects(cook({ source, folder: at }, at), /overwrite the source/);
});
