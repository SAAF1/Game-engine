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

const vector = (v) => `(${Array.from(v, number).join(', ')})`;
const STILL = 'rotation: (0.0, 0.0, 0.0, 1.0)';

/** Hull points are kept relative to the middle of each part, which keeps physics exact. */
function hull(points) {
  const middle = [0, 1, 2].map((k) => points.reduce((sum, p) => sum + p[k], 0) / points.length);
  return `((position: ${vector(middle)}, ${STILL}), Hull(points: [${points.map((p) => vector(p.map((v, k) => v - middle[k]))).join(', ')}]))`;
}

/** The turn that brings Y to a direction. */
function upTo([x, y, z]) {
  if (y < -1 + 1e-9) return [1, 0, 0, 0];
  const long = Math.hypot(z, x, 1 + y);
  return [z / long, 0, -x / long, (1 + y) / long];
}

const cylinder = ({ at, along, half, radius }) => `((position: ${vector(at)}, rotation: ${vector(upTo(along))}), Cylinder(half_height: ${number(half)}, radius: ${number(radius)}))`;
const solidText = ({ box, hull: points, round }) => (round ? cylinder(round) : points ? hull(points) : `((position: ${vector(box.at)}, rotation: ${vector(box.turn)}), Box(half: ${vector(box.half)}))`);

/** `<name>.pieces.ron`, the `PieceList` in crates/eng-assets. */
export function piecesText(pieces, fastenings) {
  const line = ({ name: called, of, solid, grain }) => `        (name: ${text(called)}, of: ${text(of)}, solid: [${solid.map(solidText).join(', ')}]${grain ? `, grain: Some(${vector(grain)})` : ''}),\n`;
  const face = ({ a, b, by, at, toward, area, pull, slide }) => `        (a: ${text(a)}, b: ${text(b)}, by: ${text(by)}, at: ${vector(at)}, toward: ${vector(toward)}, area: ${number(area)}, pull: ${number(pull)}, slide: ${number(slide)}),\n`;
  return `// Written by tools/cooker. Change the .build.json it comes from, not this file.
(
    pieces: [
${pieces.map(line).join('')}    ],
    fastenings: [
${fastenings.map(face).join('')}    ],
)
`;
}

function shipText({ shapes, center, float, mask, holes, sockets }) {
  const deep = '        ';
  return `    colliders: Compound(parts: ${list(shapes.map((s) => hull(s.points)), '    ')}),
    center_of_mass: ${vector(center)},
    float: (
        drag_vertical: ${number(float.drag_vertical)}, drag_horizontal: ${number(float.drag_horizontal)},
${float.slices ? `        slices: (bow: ${number(float.slices.bow)}, stern: ${number(float.slices.stern)}, count: ${float.slices.count}),\n` : ''}        columns: ${list(float.columns.map((c) => `(bottom: ${vector(c.bottom)}, height: ${number(c.height)}, area: ${number(c.area)})`), deep)},
    ),
    interior_mask: (
        vertices: [${mask.vertices.map(vector).join(', ')}],
        triangles: [${mask.triangles.map((t) => `(${t.join(', ')})`).join(', ')}],
    ),
    holes: ${list(holes.map((h) => `(middle: ${vector(h.middle)}, half: ${vector(h.half)})`), '    ')},
    sockets: ${list(sockets.map((s) => `(name: ${text(s.name)}, pose: (position: ${vector(s.at)}, rotation: ${vector(s.rotation)}))`), '    ')},`;
}

const stillText = (shapes) => (shapes ? `    colliders: Compound(parts: ${list(shapes.map((s) => hull(s.points)), '    ')}),` : '    colliders: None,');
const NO_SHIP = `    center_of_mass: None,
    float: None,
    interior_mask: None,
    sockets: [],`;

export function manifestText({ gltf, astc, lods, ship, still, ground, pieces }) {
  return `#![enable(implicit_some)]
// Written by tools/cooker. Change the recipe, not this file.
(
    gltf_path: ${text(gltf)},
    gltf_path_astc: ${astc ? text(astc) : 'None'},
${pieces ? `    pieces: ${text(pieces)},\n` : ''}    lods: ${list(lods.map((l) => `(nodes: [${l.nodes.map(text).join(', ')}], min_screen_height: ${number(l.min_screen_height)})`), '    ')},
${ground ? `    ground: (file: ${text(ground.file)}, spacing: ${number(ground.spacing)}, low: ${number(ground.low)}, high: ${number(ground.high)}, pose: (position: (${ground.at.map(number).join(', ')}), rotation: (0.0, 0.0, 0.0, 1.0))),\n` : ''}${ship ? shipText(ship) : `${stillText(still)}\n${NO_SHIP}`}
)
`;
}

/**
 * `<name>.scenario.ron`, a `Scenario` of crates/eng-sim: `objects` with their `joints`, standing on flat ground as they are
 * drawn. `low` and `high` are their corners, `materials` the way to the folder of materials.
 */
export function scenarioText({ objects, joints, low, high, materials }) {
  const body = ({ kind, layer, shape, at }) => `(kind: ${kind}, layer: ${layer}, shape: ${shape}, pose: (position: ${vector(at)}, ${STILL}), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, friction: 0.8, restitution: 0.0, continuous: false)`;
  const stays = objects[0].stands === 'ground', floor = stays ? 0 : low[1], size = Math.hypot(...low.map((v, k) => high[k] - v)), middle = low.map((v, k) => (v + high[k]) / 2);
  // Only the first can be fixed: the others move.
  const fixed = (i) => i === 0 && stays;
  const things = objects.map(({ name, file, origin }, i) => `(name: ${text(name)}, body: ${body({ kind: fixed(i) ? 'Static' : 'Dynamic', layer: fixed(i) ? 'World' : 'Prop', shape: 'FromModel', at: origin })}, model: ${text(file)}, pieces: ${text(file)})`);
  const earth = [middle[0], floor - 1, middle[2]], field = `(name: "the field", body: ${body({ kind: 'Static', layer: 'World', shape: `Box(half: ${vector([60, 1, 60])})`, at: earth })}, paint: (color: (0.3, 0.33, 0.24)))`;
  const rope = ({ name, at, to, longest, strength, gives, ...ends }) => {
    const [a, b] = [[ends.a, at], [ends.b, to]].map(([object, place]) => (object === 'ground' ? ['the field', place.map((v, k) => v - earth[k])] : [object, place]));
    return `(name: ${text(name)}, a: ${text(a[0])}, b: ${text(b[0])}, at: ${vector(a[1])}, kind: Rope(to: ${vector(b[1])}, longest: ${number(longest)}${gives === undefined ? '' : `, gives: ${number(gives)}`})${strength ? `, strength: (pull: ${number(strength.pull)})` : ''})`;
  };
  const hinge = ({ name, a, b, at, axis, limits, grip, strength }) => `(name: ${text(name)}, a: ${text(a)}, b: ${text(b)}, at: ${vector(at)}, kind: Hinge(axis: ${vector(axis)}${limits ? `, limits: (${limits.map(number).join(', ')})` : ''})${grip === undefined ? '' : `, grip: ${number(grip)}`}${strength ? `, strength: (pull: ${number(strength.pull)}${strength.bend === undefined ? '' : `, bend: ${number(strength.bend)}`})` : ''})`;
  return `#![enable(implicit_some)]
// Written by tools/cooker. Change the .build.json it comes from, not this file.
(
    seed: 1,
    duration: 10.0,
    materials: ${text(materials)},
    objects: ${list([field, ...things], '    ')},
    joints: ${list(joints.map((joint) => (joint.kind === 'rope' ? rope : hinge)(joint)), '    ')},
    characters: [],
    events: [],
    cameras: [(name: "near", follow: World, position: ${vector(middle.map((v, k) => v + [0.55, 0.35, -1.1][k] * size * 1.2))}, look_at: ${vector(middle)}, fov_deg: 45.0)],
    shots: [(at: 0.1, camera: "near"), (at: 10.0, camera: "near")],
)
`;
}
