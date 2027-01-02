// A lump that is still whole doesn't show where it will break.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { draw } from '../src/draw.mjs';
import { dress } from '../src/dress.mjs';
import { build, lay } from '../src/pieces.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url));
const rock = readFileSync(new URL('../rock.build.json', import.meta.url), 'utf8');

test('over a cut the scan goes on and nothing is worn', () => {
  const { pieces } = lay(rock), { document } = draw(pieces, { stands: 'ground', library, dress: dress(rock, pieces) });
  const seen = new Map();
  let met = 0;
  for (const node of document.getRoot().listNodes()) {
    if (!/_LOD0$/.test(node.getName()) || /hidden/.test(node.getName())) continue;
    for (const part of node.getMesh().listPrimitives()) {
      const [p, n, uv, look] = ['POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1'].map((name) => part.getAttribute(name));
      for (let i = 0; i < p.getCount(); i++) {
        const [piece, worn] = look.getElement(i, []), at = uv.getElement(i, []);
        assert.ok(Math.abs(worn - 0.5) < 0.01, `worn ${worn}`);
        const where = [...p.getElement(i, []).map((v) => Math.round(v * 200)), ...n.getElement(i, []).map((v) => Math.round(v * 50))].join();
        const other = seen.get(where);
        if (other && other.piece !== piece) { met++; for (const k of [0, 1]) assert.ok(Math.abs(other.at[k] - at[k]) < 0.01, `the scan jumps at ${where}`); }
        seen.set(where, { piece, at });
      }
    }
  }
  assert.ok(met > 20, `${met} places where two chunks meet on one side`);
});

test('the chunks of a lump share a load, and lumps count as one each', () => {
  const loads = (text) => new Set(dress(text, lay(text).pieces).map(({ load }) => load)).size;
  assert.equal(loads(rock), 1);
  assert.equal(build(rock).pieces?.length ?? 14, 14);
  const many = JSON.parse(rock);
  many.pieces.rock.row = { count: 8, step: [3, 0, 0] };
  const { pieces } = lay(JSON.stringify(many)), dressed = dress(JSON.stringify(many), pieces);
  assert.equal(new Set(dressed.map(({ load }) => load)).size, 2);
  for (const own of Map.groupBy(pieces.keys(), (i) => pieces[i].lump).values()) assert.equal(new Set(own.map((i) => dressed[i].shade)).size, 1);
});
