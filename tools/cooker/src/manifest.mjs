// Writes `<name>.model.ron`, the `AssetManifest` in crates/eng-assets.

/** Six decimals (a thousandth of a millimetre), always with a point so that RON reads a float. */
function number(value) {
  if (!Number.isFinite(value)) throw new Error(`the manifest can't hold ${value}`);
  const text = String(Math.round(value * 1e6) / 1e6);
  if (text.includes('e')) return (+text).toFixed(6);
  return /\./.test(text) ? text : text === '-0' ? '0.0' : `${text}.0`;
}
const text = (value) => JSON.stringify(value);
const list = (items, indent) => (items.length ? `[\n${items.map((i) => `${indent}    ${i},\n`).join('')}${indent}]` : '[]');

export function manifestText({ gltf, astc, lods }) {
  return `#![enable(implicit_some)]
// Written by tools/cooker. Change the recipe, not this file.
(
    gltf_path: ${text(gltf)},
    gltf_path_astc: ${astc ? text(astc) : 'None'},
    lods: ${list(lods.map((l) => `(nodes: [${l.nodes.map(text).join(', ')}], min_screen_height: ${number(l.min_screen_height)})`), '    ')},
    colliders: None,
    center_of_mass: None,
    float: None,
    interior_mask: None,
    sockets: [],
)
`;
}
export { number, text, list };
