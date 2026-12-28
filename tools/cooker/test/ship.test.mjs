// The physics half, where people walk in her and she floats, is crates/eng-assets/tests/ship.rs.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { before, test } from 'node:test';
import { makeShip } from '../make-ship.mjs';
import { cook } from '../src/cook.mjs';
import { facingRotation } from '../src/ship.mjs';
import { folder } from './helpers.mjs';

const COMMITTED = new URL('../../../assets/cooked/test_ship/', import.meta.url);
let made;
before(async () => { made = await makeShip(); });

async function cookShip(t, change = {}) {
  const at = folder(t), { bytes, recipe } = made;
  writeFileSync(join(at, 'test_ship.glb'), bytes);
  return cook({ ...recipe, source: join(at, 'test_ship.glb'), folder: at, ship: { ...recipe.ship, ...change } }, join(at, 'out'));
}

test('the committed test ship is what this code makes', async (t) => {
  for (const [file, bytes] of (await cookShip(t)).outputs) {
    assert.ok(Buffer.from(bytes).equals(readFileSync(new URL(file, COMMITTED))), `${file} differs. Run \`npm run commit-assets\` in tools/cooker and commit the result`);
  }
});

test('gun ports are closed by one wall, and she floats where she is drawn', async (t) => {
  const { ship } = (await cookShip(t)).report;
  assert.ok(ship.shapes.total < 300, `${ship.shapes.total} shapes`);
  assert.ok(Math.abs(ship.waterline) < 0.01);
  assert.ok(ship.rightingArmMetres[20] > 0.1);
  assert.equal(ship.centerOfMass[0], 0);
});

test('the gun ports and the scuppers go into the model file', async (t) => {
  const text = new TextDecoder().decode((await cookShip(t)).outputs.get('test_ship.model.ron'));
  const holes = [...text.match(/holes: \[(.*?)\],\n/s)[1].matchAll(/middle: \(([^)]*)\), half: \(([^)]*)\)/g)]
    .map(([, middle, half]) => ({ middle: middle.split(',').map(Number), half: half.split(',').map(Number) }));
  const ports = holes.filter(({ half }) => half[1] > 0.15), scuppers = holes.filter(({ half }) => half[1] <= 0.15);
  assert.deepEqual([ports.length, scuppers.length], [12, 18]);
  for (const { middle: [x, y, z] } of holes) {
    assert.ok(holes.some(({ middle }) => Math.abs(middle[0] + x) < 0.1 && Math.abs(middle[1] - y) < 0.1 && Math.abs(middle[2] - z) < 0.1), `none across from ${[x, y, z]}`);
  }
});

test('a listed weight changes where she floats', async (t) => {
  const light = (await cookShip(t, { mass: 280_000 })).report.ship;
  assert.ok(light.waterline < -0.2 && light.waterline > -0.6, `${light.waterline}`);
  await assert.rejects(cookShip(t, { mass: 3_000_000 }), /3000 t would sink her/);
});

/** Whether some thin, level part near height `y` spans over (x, z). */
function floorAt({ outputs }, [x, y, z]) {
  const text = new TextDecoder().decode(outputs.get('test_ship.model.ron'));
  return [...text.matchAll(/\(\(position: (\([^)]*\)), rotation[^)]*\)\), Hull\(points: \[(.*?)\]\)\)/g)].some(([, middle, points]) => {
    const numbers = (t) => t.match(/-?[\d.]+/g).map(Number), at = numbers(middle), all = numbers(points);
    const span = (k) => { const v = all.filter((_, i) => i % 3 === k).map((n) => n + at[k]); return [Math.min(...v), Math.max(...v)]; };
    const [sx, sy, sz] = [0, 1, 2].map(span);
    return sy[1] - sy[0] < 0.4 && Math.abs(sy[1] - y) < 0.25 && sx[0] < x && x < sx[1] && sz[0] < z && z < sz[1];
  });
}

test('hatches in the recipe open a closed deck', async (t) => {
  const place = [0, -0.5, 6];
  assert.ok(floorAt(await cookShip(t), place));
  const cut = await cookShip(t, { hatches: [{ deck: 'deck_lower', from: [-0.7, 0, 5], to: [0.7, 0, 7] }] });
  assert.ok(!floorAt(cut, place));
  assert.ok(floorAt(cut, [1.9, -0.5, 6.13]), 'the deck beside the hatch stays');
});

test('ready-made shapes and a known centre of mass are used as given', async (t) => {
  const half = Math.SQRT1_2, solids = [
    { box: { at: [0, 1, 6], half: [3, 0.1, 1], turn: [0, half, 0, half] } }, // a quarter turn, so 1 wide and 3 long
    { hull: [[2, -0.7, 5], [3, -0.7, 5], [3, -0.7, 7], [2, -0.7, 7], [2.5, -0.5, 6]] },
  ];
  const cooked = await cookShip(t, { solids, centerOfMass: [0, 0, -0.3] }), { ship } = cooked.report;
  assert.equal(ship.shapes.total, 2);
  assert.deepEqual(ship.centerOfMass, [0, 0, -0.3]);
  assert.ok(floorAt(cooked, [0.5, 1.1, 8.5]) && !floorAt(cooked, [2, 1.1, 6]) && floorAt(cooked, [2.5, -0.5, 6]));
  await assert.rejects(cookShip(t, { solids: [{ hull: [[0, 0, 0]] }] }), /solid 0 is neither/);
  await assert.rejects(cookShip(t, { solids: [{ hull: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]] }] }), /solid 0 is flat/);
});

test('mistakes in a ship recipe are explained', async (t) => {
  await assert.rejects(cookShip(t, { hull: ['hul'] }), /no node matches hull \["hul"\]. The model has: hull, hull/);
  await assert.rejects(cookShip(t, { hull: ['hull:ochre'] }), /nothing of the hull is under the waterline/);
  await assert.rejects(cookShip(t, { deks: [] }), /unknown setting deks/);
  await assert.rejects(cookShip(t, { hatches: [{ deck: 'deck_x', from: [0, 0, 0], to: [1, 0, 1] }] }), /no such deck/);
  await assert.rejects(cookShip(t, { metacentricHeight: -1 }), /would not come back from a 20 degree heel/);
});

test('sockets point -Z the way they face', () => {
  for (const facing of [[1, 0, 0], [0, 0, 1], [-0.6, 0, 0.8], [0.6, 0.64, -0.48], [0, 0, -1]]) {
    const [x, y, z, w] = facingRotation(facing);
    const forward = [-2 * (x * z + w * y), -2 * (y * z - w * x), -(1 - 2 * (x * x + y * y))];
    forward.forEach((v, i) => assert.ok(Math.abs(v - facing[i]) < 1e-9, `${facing} became ${forward}`));
  }
});
