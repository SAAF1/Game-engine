// Everything a model holds besides the positions that `poses.mjs` checks: normals, texture coordinates,
// colors, triangles, materials, texture links and animation keys. Taken before cooking and after.

/** Room for rounding when whole numbers become floats. */
const CLOSE = 1e-5;

function values(accessor) {
  if (!accessor) return new Float32Array();
  const size = accessor.getElementSize(), out = new Float32Array(accessor.getCount() * size), element = [];
  for (let i = 0; i < accessor.getCount(); i++) out.set(accessor.getElement(i, element), i * size);
  return out;
}

const attributes = (primitive, skip = []) => primitive.listSemantics().filter((s) => !skip.includes(s)).sort()
  .map((s) => [s, values(primitive.getAttribute(s))]);

/** What must be the same in both files: a label, and numbers or text. */
export function snapshot(document) {
  const root = document.getRoot(), materials = root.listMaterials(), nodes = root.listNodes(), found = new Map();
  root.listMeshes().forEach((mesh, m) => mesh.listPrimitives().forEach((primitive, p) => {
    const place = `mesh ${m} "${mesh.getName()}", part ${p}`;
    // Quantized positions are stored in another scale, so those are compared where they end up.
    for (const [name, data] of attributes(primitive, ['POSITION'])) found.set(`${place}: ${name}`, data);
    primitive.listTargets().forEach((target, t) => {
      for (const [name, data] of attributes(target, ['POSITION'])) found.set(`${place}, face shape ${t}: ${name}`, data);
    });
    const indices = primitive.getIndices();
    if (indices) found.set(`${place}: triangles`, Uint32Array.from(indices.getArray()));
    found.set(`${place}: material`, String(materials.indexOf(primitive.getMaterial())));
  }));
  materials.forEach((m, i) => found.set(`material ${i} "${m.getName()}"`, JSON.stringify([
    m.getAlphaMode(), m.getAlphaCutoff(), m.getDoubleSided(), m.getBaseColorFactor(), m.getEmissiveFactor(),
    m.getMetallicFactor(), m.getRoughnessFactor(), m.getNormalScale(), m.getOcclusionStrength(),
    m.listExtensions().map((e) => e.extensionName).sort(),
    [m.getBaseColorTextureInfo(), m.getNormalTextureInfo(), m.getOcclusionTextureInfo(), m.getMetallicRoughnessTextureInfo(), m.getEmissiveTextureInfo()]
      .map((info) => info && [info.getTexCoord(), info.getWrapS(), info.getWrapT()]),
  ])));
  // Extensions such as clearcoat hold textures of their own.
  const owner = new Map(materials.flatMap((m, i) => [m, ...m.listExtensions()].map((part) => [part, i])));
  root.listTextures().forEach((texture, i) => {
    const slots = document.getGraph().listParentEdges(texture).filter((e) => owner.has(e.getParent()));
    found.set(`uses of texture ${i} "${texture.getName()}"`, slots.map((e) => `material ${owner.get(e.getParent())} ${e.getName()}`).sort().join(', '));
  });
  for (const [a, clip] of root.listAnimations().entries()) clip.listChannels().forEach((channel, c) => {
    const place = `animation ${a} "${clip.getName()}", channel ${c}`, sampler = channel.getSampler();
    found.set(`${place}: target`, `${nodes.indexOf(channel.getTargetNode())} ${channel.getTargetPath()} ${sampler.getInterpolation()}`);
    found.set(`${place}: times`, values(sampler.getInput()));
    found.set(`${place}: values`, values(sampler.getOutput()));
  });
  return found;
}

/** One line for everything that isn't the same. */
export function differences(before, after) {
  const lines = [];
  for (const key of new Set([...before.keys(), ...after.keys()])) {
    const [a, b] = [before.get(key), after.get(key)];
    if (a === undefined || b === undefined) lines.push(`${key} ${a === undefined ? 'appeared' : 'is gone'}`);
    else if (typeof a === 'string') { if (a !== b) lines.push(`${key} was ${a} and is ${b}`); }
    else if (a.length !== b.length) lines.push(`${key} has ${b.length} numbers instead of ${a.length}`);
    else {
      const at = a.findIndex((v, i) => !(Math.abs(v - b[i]) <= CLOSE * Math.max(1, Math.abs(v))));
      if (at >= 0) lines.push(`${key} changed: number ${at} was ${a[at]} and is ${b[at]}`);
    }
  }
  return lines;
}
