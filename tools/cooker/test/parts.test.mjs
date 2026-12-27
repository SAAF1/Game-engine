import assert from 'node:assert/strict';
import { existsSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { gzipSync } from 'node:zlib';
import { KHRMaterialsClearcoat } from '@gltf-transform/extensions';
import sharp from 'sharp';
import { cook, readRecipe } from '../src/cook.mjs';
import { differences, snapshot } from '../src/contents.mjs';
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

test('thin hair keeps its density in small mipmaps, and never becomes a sheet', () => {
  const share = ({ data }) => data.filter((a, i) => i % 4 === 3 && a >= 128).length / (data.length / 4);
  // Soft strands of uneven width, about a quarter of the picture.
  const strands = flat(256, 256, (x, y) => [90, 60, 40, Math.max(0, Math.min(255, 60 + 90 * (Math.sin(x * 0.83 + y * 0.02) + Math.sin(x * 0.37) + Math.sin(x * 0.11))))]);
  const levels = mipmaps(strands, { kind: 'color', cutoff: 0.5 }), goal = share(levels[0]);
  assert.ok(goal > 0.2 && goal < 0.4, `${goal}`);
  for (const level of levels.slice(1, 7)) assert.ok(share(level) > 0.8 * goal && share(level) < 1.2 * goal, `${level.width}: ${share(level)}`);
  // Even strands average to the same gray everywhere: all or nothing, and nothing is nearer.
  const even = mipmaps(flat(64, 64, (x) => [90, 60, 40, x % 8 < 2 ? 255 : 0]), { kind: 'color', cutoff: 0.5 });
  for (const level of even.slice(1)) assert.ok(share(level) <= 0.5, `${level.width}: ${share(level)}`);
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
  // A part named in `ends` stops after its last level.
  const short = findLods(triangles(['body_LOD0', 'body_LOD1', 'hat_LOD0']), undefined, ['ha*']);
  assert.deepEqual(short.map((l) => l.nodes), [['body_LOD0', 'hat_LOD0'], ['body_LOD1']]);
  assert.throws(() => findLods(triangles(['a_LOD0', 'a_LOD1']), undefined, ['b']), /no part with detail levels is called "b"/);
  assert.deepEqual(findLods(triangles(['hull', 'deck'])), []);
  assert.throws(() => findLods(triangles(['a_LOD0', 'a_LOD1']), [0.5]), /has 1 numbers, but the model has 2/);
});

test('a letter puts a detail level between two others, wherever the file has it', () => {
  const names = ['body_LOD0', 'body_LOD2', 'body_LOD3', 'shirt_LOD2', 'shirt_LOD3', 'body_LOD2B', 'sword'], heights = [0.8, 0.4, 0.2, 0];
  const nodes = (...rest) => findLods(triangles(names), heights, ...rest).map((l) => l.nodes);
  const [near, second, last] = [['body_LOD0', 'sword'], ['body_LOD2', 'shirt_LOD2', 'sword'], ['body_LOD3', 'shirt_LOD3', 'sword']];
  // Nobody loses his shirt because only his body was made again, also when parts stop at their last level.
  for (const ends of [[], ['*']]) assert.deepEqual(nodes(ends), [near, second, ['shirt_LOD2', 'body_LOD2B', 'sword'], last]);
  assert.deepEqual(nodes(['*'], { '2B': ['shirt_LOD3'] }), [near, second, ['shirt_LOD3', 'body_LOD2B', 'sword'], last]);
  assert.throws(() => nodes([], { '2C': [] }), /no level in between called "2C"/);
  assert.throws(() => nodes([], { 3: [] }), /no level in between called "3"/);
  assert.throws(() => nodes([], { '2B': ['hat_LOD3'] }), /no part with detail levels is called "hat_LOD3"/);
});

test('nodes with the same name are told apart', () => {
  const document = triangles(['a', 'a', '', 'b_LOD0', 'b_LOD0']);
  assert.equal(nameDrawnNodes(document).length, 3);
  assert.deepEqual(document.getRoot().listNodes().map((n) => n.getName()), ['a', 'a_2', 'mesh', 'b_LOD0', 'b_2_LOD0']);
  const between = triangles(['b_LOD2B', 'b_LOD2B']);
  nameDrawnNodes(between);
  assert.deepEqual(between.getRoot().listNodes().map((n) => n.getName()), ['b_LOD2B', 'b_2_LOD2B']);
});

test('a moved vertex is noticed', () => {
  const [a, b] = [triangles(['x']), triangles(['x'])];
  b.getRoot().listMeshes()[0].listPrimitives()[0].getAttribute('POSITION').setElement(1, [1, 0.002, 0]);
  const { millimetres } = comparePoses(new Poser(a), new Poser(b));
  assert.ok(Math.abs(millimetres - 2) < 1e-4);
});

test('changes to anything a model holds are noticed', () => {
  const changes = {
    NORMAL: (p) => p.setAttribute('NORMAL', p.getAttribute('NORMAL').clone().setArray(new Float32Array(9))),
    TEXCOORD_0: (p) => p.getAttribute('TEXCOORD_0').setElement(1, [0.5, 0]),
    COLOR_0: (p) => p.setAttribute('COLOR_0', null),
    triangles: (p) => p.getIndices().setArray(new Uint16Array([0, 2, 1])),
    'material 0': (p) => p.getMaterial().setAlphaMode('MASK'),
    'uses of texture 0': (p) => p.getMaterial().setEmissiveTexture(p.getMaterial().getBaseColorTexture()).setBaseColorTexture(null),
  };
  const make = () => {
    const document = triangles(['x']), [mesh] = document.getRoot().listMeshes(), [p] = mesh.listPrimitives();
    const add = (type, array) => document.createAccessor().setType(type).setArray(array);
    p.setAttribute('NORMAL', add('VEC3', new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1]))).setAttribute('COLOR_0', add('VEC3', new Float32Array(9).fill(0.5)))
      .setIndices(add('SCALAR', new Uint16Array([0, 1, 2])));
    p.getMaterial().setBaseColorTexture(document.createTexture('t'));
    return { document, p };
  };
  assert.deepEqual(differences(snapshot(make().document), snapshot(make().document)), []);
  for (const [what, change] of Object.entries(changes)) {
    const { document, p } = make();
    change(p);
    const lines = differences(snapshot(make().document), snapshot(document));
    assert.ok(lines.some((line) => line.includes(what)), `${what}: ${lines}`);
  }
});

test('color profiles do not change normals', async (t) => {
  const at = folder(t), io = await newIO();
  writeFileSync(join(at, 'flag.glb'), await io.writeBinary(triangles(['flag'])));
  const profiled = await sharp({ create: { width: 16, height: 16, channels: 3, background: { r: 60, g: 200, b: 230 } } }).withIccProfile('p3').png().toBuffer();
  const { data, info } = await sharp(profiled, { ignoreIcc: true }).raw().toBuffer({ resolveWithObject: true });
  writeFileSync(join(at, 'with.png'), profiled);
  await sharp(data, { raw: info }).png().toFile(join(at, 'without.png'));
  assert.ok((await sharp(profiled).metadata()).hasProfile);
  const [a, b] = await Promise.all(['with.png', 'without.png'].map(async (normal) => (await cook({
    source: join(at, 'flag.glb'), folder: at, zstd: false, textures: { paint: { normal } },
  }, join(at, `out-${normal}`))).report.textures[0].psnrDb));
  assert.equal(a, b);
  const image = async (name) => {
    const d = await io.readBinary(new Uint8Array(readFileSync(join(at, `out-${name}`, 'flag.glb'))));
    return Buffer.from(d.getRoot().listTextures()[0].getImage());
  };
  assert.ok((await image('with.png')).equals(await image('without.png')));
});

test('what the character workshop relies on is kept', async (t) => {
  const at = folder(t), io = await newIO(), document = triangles(['body']), [node] = document.getRoot().listNodes();
  const [primitive] = node.getMesh().listPrimitives(), add = (type, array) => document.createAccessor().setType(type).setArray(new Float32Array(array));
  const tangents = [1, 0, 0, 1, 0, 1, 0, -1, 0, 0, 1, 1];
  primitive.setAttribute('TANGENT', add('VEC4', tangents)).setAttribute('TEXCOORD_1', add('VEC2', [0, 0, 0.5, 0, 0, 0.5])).setAttribute('COLOR_0', add('VEC4', new Array(12).fill(0.25)));
  primitive.addTarget(document.createPrimitiveTarget('blink').setAttribute('POSITION', add('VEC3', [0, 0, 0, 0, 0.1, 0, 0, 0, 0])));
  node.getMesh().setExtras({ targetNames: ['blink'] });
  primitive.getMaterial().setExtras({ kind: 'hair', sheen: 0.4 });
  node.setExtras({ private: false });
  await sharp({ create: { width: 64, height: 64, channels: 4, background: '#503020' } }).png().toFile(join(at, 'hair.png'));
  writeFileSync(join(at, 'man.glb'), await io.writeBinary(document));
  const { report, outputs } = await cook({ source: join(at, 'man.glb'), folder: at, forward: '+X', textures: { paint: { baseColor: 'hair.png', mipLevels: 4 } } }, join(at, 'out'), { poses: true });
  assert.equal(report.textures[0].levels, 4);

  const cooked = (await io.readBinary(outputs.get('man.glb'))).getRoot(), [top] = cooked.listScenes()[0].listChildren(), [mesh] = cooked.listMeshes();
  assert.deepEqual(top.getExtras(), { private: false });
  assert.deepEqual(top.listChildren()[0].getExtras(), { private: false });
  assert.deepEqual(cooked.listMaterials()[0].getExtras(), { kind: 'hair', sheen: 0.4 });
  assert.deepEqual(mesh.getExtras(), { targetNames: ['blink'] });
  const [part] = mesh.listPrimitives();
  assert.deepEqual([...part.getAttribute('TANGENT').getArray()], tangents);
  assert.ok(part.getAttribute('TEXCOORD_1') && part.getAttribute('COLOR_0'));
  await assert.rejects(cook({ source: join(at, 'man.glb'), folder: at, textures: { paint: { mipLevels: 0 } } }, join(at, 'out')), /mipLevels must be a whole number/);
});

test('the topmost node never claims more than the file does', async (t) => {
  const at = folder(t), io = await newIO();
  const top = async (notes) => {
    const document = triangles(notes.map((_, i) => `part${i}`));
    document.getRoot().listNodes().forEach((node, i) => node.setExtras(notes[i]));
    writeFileSync(join(at, 'man.glb'), await io.writeBinary(document));
    const { report, outputs } = await cook({ source: join(at, 'man.glb'), folder: at, forward: '+X' }, join(at, 'out'));
    const [node] = (await io.readBinary(outputs.get('man.glb'))).getRoot().listScenes()[0].listChildren();
    assert.equal(node.getName(), 'to_engine_axes');
    return [node.getExtras(), report.warnings];
  };
  assert.deepEqual(await top([{}]), [{}, []]);
  assert.deepEqual(await top([{ private: true }]), [{ private: true }, []]);
  assert.deepEqual(await top([{ private: false }]), [{ private: false }, []]);
  const [notes, warnings] = await top([{ private: false }, {}]);
  assert.deepEqual(notes, {});
  assert.match(warnings.join(), /topmost node has no notes.* 2 root nodes/);
});

test('one part that is not public makes the whole not public', async (t) => {
  const at = folder(t), io = await newIO();
  const write = async (file, notes) => {
    const document = triangles([file]);
    document.getRoot().listNodes()[0].setExtras(notes);
    writeFileSync(join(at, `${file}.glb`), await io.writeBinary(document));
  };
  await write('open', { private: false, by: 'us' });
  await write('open2', { private: false });
  await write('unmarked', {});
  await write('odd', { private: 'false' });
  await write('secret', { private: true });
  for (const forward of ['-Z', '+X']) {
    const marks = async (source, include) => {
      const { report, outputs } = await cook({ source: join(at, `${source}.glb`), name: 'all', folder: at, forward, include: include.map((f) => `${f}.glb`) }, join(at, 'out'));
      const nodes = (await io.readBinary(outputs.get('all.glb'))).getRoot().listNodes();
      return { claims: nodes.filter((n) => n.getExtras().private === false).length, nodes, warning: report.warnings.find((w) => w.includes('not marked public')) };
    };
    for (const other of ['unmarked', 'odd', 'secret']) {
      const { claims, nodes, warning } = await marks('open', ['open2', other]);
      assert.equal(claims, 0, `${other} ${forward}`);
      assert.match(warning, new RegExp(`: ${other}.glb$`));
      assert.equal(nodes.find((n) => n.getName() === 'open').getExtras().by, 'us');
      assert.equal(nodes.some((n) => n.getExtras().private === true), other === 'secret');
      assert.equal((await marks(other, ['open'])).claims, 0, `${other} first, ${forward}`);
    }
    const open = await marks('open', ['open2']);
    assert.deepEqual([open.claims, open.warning], [2, undefined]);
  }
});

test('a shared texture gets the smallest limit on its levels', async (t) => {
  const at = folder(t), io = await newIO(), document = triangles(['a', 'b', 'c']);
  // One material each, in any order of their settings; `c` never sets a limit.
  document.getRoot().listNodes().forEach((node) => node.getMesh().listPrimitives()[0].setMaterial(document.createMaterial(node.getName())));
  const pixels = await sharp({ create: { width: 64, height: 64, channels: 4, background: '#503020' } }).png().toBuffer();
  writeFileSync(join(at, 'hair.png'), pixels);
  const clearcoat = document.createExtension(KHRMaterialsClearcoat);
  const coat = document.createTexture('coat').setImage(await sharp({ create: { width: 64, height: 64, channels: 4, background: '#808080' } }).png().toBuffer()).setMimeType('image/png');
  document.getRoot().listMaterials().find((m) => m.getName() === 'a').setExtension('KHR_materials_clearcoat', clearcoat.createClearcoat().setClearcoatTexture(coat));
  writeFileSync(join(at, 'man.glb'), await io.writeBinary(document));
  const baseColor = 'hair.png', cooked = async (textures) => (await cook({ source: join(at, 'man.glb'), folder: at, textures }, join(at, 'out'))).report;
  for (const [a, b] of [[2, 4], [4, 2]]) {
    const { textures } = await cooked({ a: { baseColor, mipLevels: a }, b: { baseColor, mipLevels: b }, c: { baseColor } });
    assert.deepEqual(textures.map((x) => [x.kind === 'color', x.levels]).sort(), [[false, a], [true, 2]]);
  }
  const { warnings } = await cooked({ b: { mipLevels: 4 } });
  assert.match(warnings.join(), /b.mipLevels does nothing/);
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

test('files that the cooker did not write are never replaced', async (t) => {
  const at = folder(t), source = join(at, 'x.glb'), bytes = await (await newIO()).writeBinary(triangles(['x']));
  writeFileSync(source, bytes);
  await assert.rejects(cook({ source, folder: at }, at), /is the source/);
  symlinkSync(at, join(at, 'link'));
  await assert.rejects(cook({ source, folder: at }, join(at, 'link')), /is the source/);

  writeFileSync(join(at, 'x.glb.gz'), gzipSync(bytes));
  await assert.rejects(cook({ source: join(at, 'x.glb.gz'), folder: at }, at), /x.glb exists and the cooker didn't write it/);
  assert.ok(Buffer.from(bytes).equals(readFileSync(source)));

  const out = join(at, 'out');
  await cook({ source, folder: at }, out);
  await cook({ source, folder: at }, out); // our own files may be replaced
  writeFileSync(join(out, 'x.model.ron'), '(gltf_path: "x.glb") // by hand');
  await assert.rejects(cook({ source, folder: at }, out), /x.model.ron exists/);
});

test('single hairs, which are lines, come through as they are; other shapes are refused', async (t) => {
  const at = folder(t), source = join(at, 'hair.glb'), io = await newIO(), document = triangles(['head_LOD0', 'hair_LOD0', 'head_LOD1']);
  const [, hair] = document.getRoot().listMeshes().map((m) => m.listPrimitives()[0]);
  const index = document.createAccessor().setType('SCALAR').setArray(new Uint16Array([0, 1, 1, 2])).setBuffer(document.getRoot().listBuffers()[0]);
  hair.setMode(1).setIndices(index);
  await io.write(source, document);
  const { report, outputs } = await cook({ source, folder: at, lodScreenHeights: [0.5, 0] }, join(at, 'out'));
  assert.deepEqual([report.source.triangles, report.source.lines], [2, 2]);
  // Hair has one level, so it is drawn with both heads.
  assert.deepEqual(report.detailLevels.map((l) => l.triangles), [5, 5]);
  const cooked = (await io.readBinary(outputs.get('hair.glb'))).getRoot().listMeshes()[1].listPrimitives()[0];
  assert.equal(cooked.getMode(), 1);
  assert.deepEqual([...cooked.getIndices().getArray()], [0, 1, 1, 2]);
  for (const semantic of ['POSITION', 'TEXCOORD_0']) assert.deepEqual([...cooked.getAttribute(semantic).getArray()], [...hair.getAttribute(semantic).getArray()]);
  for (const mode of [0, 2, 3, 5, 6]) {
    hair.setMode(mode);
    await io.write(source, document);
    await assert.rejects(cook({ source, folder: at }, join(at, 'out')), /isn't made of plain triangles or lines/);
  }
});
