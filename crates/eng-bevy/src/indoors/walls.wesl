// Which room a place is in, for whatever is drawn in the air: smoke, drops, dust. The dots are those of `Lit::packed`.

/// 1 where `place` is in `room`, 0 anywhere else and inside what is solid, in between in a doorway. `room` is a number, or less
/// than 0 for outdoors. `walls` turns a place in Bevy's space into metres from the low corner of the rooms.
fn in_this_room(rooms: texture_3d<f32>, walls: mat4x4<f32>, place: vec3<f32>, room: f32) -> f32 {
    if textureDimensions(rooms).x < 3u {
        return 1.0;
    }
    let labels = textureLoad(rooms, vec3(1, 0, 0), 0);
    let box = (walls * vec4(place, 1.0)).xyz / labels.w;
    if any(box < vec3(0.0)) || any(box >= labels.xyz) {
        return select(0.0, 1.0, room < 0.0);
    }
    let belongs = textureLoad(rooms, vec3<i32>(box) + vec3(0, 0, 1), 0);
    if belongs.z < -0.5 {
        return 0.0;
    }
    // Rooms begin after outdoors, and the low corner is always outdoors.
    let wanted = select(room, textureLoad(rooms, vec3(0, 0, 1), 0).x, room < 0.0);
    // Three digits of 15: how fast the share changes along x, y and z.
    let digits = belongs.w + 1687.0;
    let slope = (vec3(digits % 15.0, floor(digits / 15.0) % 15.0, floor(digits / 225.0)) - 7.0) * (0.25 / 7.0);
    let share = select(0.0, saturate(belongs.z + dot(slope, fract(box) - 0.5)), belongs.x != belongs.y);
    return select(0.0, 1.0 - share, belongs.x == wanted) + select(0.0, share, belongs.y == wanted);
}

/// What a white matte surface at `place` that faces `way` glows with in `room`, in cd/m2. `linear` smooths between dots.
fn light_in_room(
    rooms: texture_3d<f32>,
    linear: sampler,
    walls: mat4x4<f32>,
    place: vec3<f32>,
    room: f32,
    way: vec3<f32>,
) -> vec3<f32> {
    let points = textureLoad(rooms, vec3(0, 0, 0), 0).xyz;
    let labels = textureLoad(rooms, vec3(1, 0, 0), 0).xyz;
    let space = textureLoad(rooms, vec3(2, 0, 0), 0).xyz;
    let unit = saturate((walls * vec4(place, 1.0)).xyz / space);
    // Half a dot from the edges of each block, or the next block would shine in.
    let at = unit * (points - 1.0) + 0.5;
    let toward = normalize((walls * vec4(way, 0.0)).xyz);
    let across = (vec3(0.0, 2.0, 4.0) + select(vec3(0.0), vec3(1.0), toward < vec3(0.0))) * points.x + at.x;
    let up = vec2(at.y, 1.0 + labels.z + at.z + room * points.z);
    let dots = 1.0 / vec3<f32>(textureDimensions(rooms));
    return textureSampleLevel(rooms, linear, vec3(across.x, up) * dots, 0.0).rgb * toward.x * toward.x
        + textureSampleLevel(rooms, linear, vec3(across.y, up) * dots, 0.0).rgb * toward.y * toward.y
        + textureSampleLevel(rooms, linear, vec3(across.z, up) * dots, 0.0).rgb * toward.z * toward.z;
}
