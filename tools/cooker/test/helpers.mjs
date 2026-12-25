import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Document } from '@gltf-transform/core';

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
