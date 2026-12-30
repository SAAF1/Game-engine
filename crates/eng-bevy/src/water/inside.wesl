//! What water and thrown water need to know what is inside a ship, see `hulls.rs`. Each looks through the buffer itself, as a
//! shader can't hand one to a function.

struct Hull {
    ship_from_render: mat4x4<f32>,
    low: vec3<f32>,
    cells_per_metre: f32,
    high: vec3<f32>,
    first_cell: u32,
    cells: vec2<u32>,
    foam_size: vec2<u32>,
    foam_low: vec2<f32>,
    foam_per_metre: f32,
    first_foam: u32,
}

/// Whether a line from `p` towards +x crosses the edge. Two triangles that share an edge get exactly
/// the same answer, so no point is ever under both or neither of them.
fn crosses(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> bool {
    if (a.y > p.y) == (b.y > p.y) {
        return false;
    }
    let low = select(b, a, a.y < b.y);
    let high = select(a, b, a.y < b.y);
    return p.x < low.x + (p.y - low.y) / (high.y - low.y) * (high.x - low.x);
}

/// Whether the triangle that a buffer holds as `ab`, `c` and `height_and_way` is above `p`: 1 where one leaves through it
/// going up, -1 where one enters, and 0 if it isn't. All of a closed volume's together are 0 outside of it.
fn leaves_above(p: vec3<f32>, ab: vec4<f32>, c: vec4<f32>, height_and_way: vec2<f32>) -> f32 {
    let below = (crosses(p.xz, ab.xy, ab.zw) != crosses(p.xz, ab.zw, c.xy)) != crosses(p.xz, c.xy, ab.xy);
    return select(0.0, height_and_way.y, below && height_and_way.x + dot(c.zw, p.xz - ab.xy) > p.y);
}
