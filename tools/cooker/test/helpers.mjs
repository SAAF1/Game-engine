import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Document } from '@gltf-transform/core';
import { CookError } from '../src/read.mjs';

/** A folder that is gone after the test. */
export function folder(t) {
  const path = mkdtempSync(join(tmpdir(), 'cooker-'));
  t.after(() => rmSync(path, { recursive: true }));
  return path;
}

/** One triangle under each of the given node names. */
export function triangles(names, { uvs = true } = {}) {
  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene();
  const accessor = (type, values) => document.createAccessor().setType(type).setArray(new Float32Array(values)).setBuffer(buffer);
  const material = document.createMaterial('paint');
  for (const name of names) {
    const primitive = document.createPrimitive().setMaterial(material).setAttribute('POSITION', accessor('VEC3', [0, 0, 0, 1, 0, 0, 0, 1, 0]));
    if (uvs) primitive.setAttribute('TEXCOORD_0', accessor('VEC2', [0, 0, 1, 0, 0, 1]));
    scene.addChild(document.createNode(name).setMesh(document.createMesh(name).addPrimitive(primitive)));
  }
  return document;
}

/** `act` has to be refused with this name and these words. */
export function refused(act, name, words) {
  assert.throws(act, (error) => {
    assert.ok(error instanceof CookError, error.stack);
    assert.ok(error.message.includes(name), `"${error.message}" doesn't name ${name}`);
    assert.match(error.message, words);
    return true;
  }, `${words}: not refused`);
}

export const sub = (a, b) => a.map((v, i) => v - b[i]), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
/** Twice its area long, out of the side that one sees. */
export const normal = ({ p: [a, b, c] }) => cross(sub(b, a), sub(c, a));
/** All that a line meets: how far, and whether it is seen from its front. */
export function meets(list, from, way) {
  const found = [];
  for (const triangle of list) {
    const [a, b, c] = triangle.p, e = sub(b, a), f = sub(c, a), h = cross(way, f), k = dot(e, h);
    if (Math.abs(k) < 1e-14) continue;
    const s = sub(from, a), u = dot(s, h) / k, q = cross(s, e), v = dot(way, q) / k, far = dot(f, q) / k;
    if (u >= 0 && v >= 0 && u + v <= 1 && far > 1e-6) found.push({ far, front: k > 0 || triangle.both });
  }
  return found.sort((x, y) => x.far - y.far);
}
