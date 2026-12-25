// Gate 3's cooking half, on the generated character. `load-check` does the half inside Bevy.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { before, test } from 'node:test';
import { gzipSync } from 'node:zlib';
import * as ktx from 'ktx-parse';
import { RECIPE, makeCharacter } from '../make-character.mjs';
import { cook } from '../src/cook.mjs';
import { Poser, comparePoses } from '../src/poses.mjs';
import { glbJson, newIO } from '../src/read.mjs';
import { folder } from './helpers.mjs';

const COMMITTED = new URL('../../../assets/cooked/test_character/', import.meta.url);
/** Cooked once, for every test that only looks at the result. */
let character, first;
before(async (t) => {
  character = await makeCharacter();
  first = await cookIn(t);
});

async function cookIn(t, recipe = {}, file = 'test_character.glb', bytes = character.packed) {
  const at = folder(t);
  writeFileSync(join(at, file), bytes);
  return { at, ...await cook({ ...RECIPE, source: join(at, file), folder: at, ...recipe }, join(at, 'cooked'), { poses: true }) };
}

test('the source is as hard as the task asks', () => {
  const json = glbJson(character.packed);
  assert.deepEqual([...json.extensionsRequired].sort(), ['EXT_meshopt_compression', 'KHR_mesh_quantization']);
  assert.ok(json.skins.every((s) => s.joints.length >= 30));
  assert.equal(json.animations.length, 2);
  assert.equal(json.meshes.filter((m) => m.primitives[0].targets?.length === 30).length, 3);
});

test('nothing is lost, also compared with the character before it was packed', async () => {
  const { report, at } = first;
  assert.ok(report.largestMove.millimetres < 0.01, `${report.largestMove.millimetres} mm`);
  assert.equal(report.detailLevels.length, 3);

  const io = await newIO();
  const plain = new Poser(await io.readBinary(character.plain), [0, 1, 0, 0]);
  const cooked = new Poser(await io.readBinary(new Uint8Array(readFileSync(join(at, 'cooked/test_character.glb')))));
  const { millimetres, where, poses } = comparePoses(plain, cooked);
  assert.ok(poses > 40);
  assert.ok(millimetres < 1, `${millimetres} mm at ${where}`);
});

test('cooking twice gives the same bytes, and they are the committed ones', async (t) => {
  const [a, b] = [first, await cookIn(t)];
  const committed = readdirSync(COMMITTED).filter((f) => f.startsWith('test_character.'));
  assert.deepEqual([...a.outputs.keys()].sort(), committed.sort());
  for (const [file, bytes] of a.outputs) {
    assert.ok(Buffer.from(bytes).equals(b.outputs.get(file)), `${file} differs between two runs`);
    assert.ok(Buffer.from(bytes).equals(readFileSync(new URL(file, COMMITTED))),
      `${file} isn't what this code makes. Run \`npm run character:commit\` in tools/cooker and commit the result`);
  }
});

test('a zipped source gives the same model and stays as it was', async (t) => {
  const zipped = gzipSync(character.packed);
  const [plain, gz] = [first, await cookIn(t, {}, 'test_character.glb.gz', zipped)];
  assert.ok(Buffer.from(plain.outputs.get('test_character.glb')).equals(gz.outputs.get('test_character.glb')));
  assert.ok(zipped.equals(readFileSync(join(gz.at, 'test_character.glb.gz'))));
});

test('zstd changes the size of textures, not their contents', async (t) => {
  const read = ({ outputs }) => {
    const glb = outputs.get('test_character.glb'), json = glbJson(glb), start = 28 + new DataView(glb.buffer, glb.byteOffset).getUint32(12, true);
    return json.images.map(({ bufferView, mimeType }) => {
      const { byteOffset = 0, byteLength } = json.bufferViews[bufferView];
      assert.equal(mimeType, 'image/ktx2');
      return ktx.read(glb.slice(start + byteOffset, start + byteOffset + byteLength));
    });
  };
  const [plain, zstd] = [read(first), read(await cookIn(t, { zstd: true }))];
  const { zstdDecompressSync } = await import('node:zlib');
  assert.equal(plain.length, 5);
  plain.forEach((texture, i) => {
    assert.equal(zstd[i].supercompressionScheme, ktx.KHR_SUPERCOMPRESSION_ZSTD);
    assert.equal(texture.levels.length, Math.log2(texture.pixelWidth) + 1);
    texture.levels.forEach((level, k) => assert.ok(zstdDecompressSync(zstd[i].levels[k].levelData).equals(level.levelData)));
  });
});
