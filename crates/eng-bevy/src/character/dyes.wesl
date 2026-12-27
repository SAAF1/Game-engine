// Colours that differ from man to man, though all share one material. The number on each of his meshes chooses, so he
// looks the same near and far, and no man costs a draw of his own.

struct Dyes {
    // x: which choice this is. Parts with the same one go together, as skin and hair do. y: how many colours there are.
    // z: average brightness of the picture. w: how much lighter or darker than the others a man's may be.
    about: vec4<f32>,
    // Colour, and how much of the picture's own hue it covers: 1 is a dye, 0 is a tint.
    colors: array<vec4<f32>, 8>,
}

// The same bits for the same man, without a pattern between neighbours.
fn mixed(man: u32, salt: u32) -> u32 {
    var n = (man * 0x9E3779B9u) ^ (salt * 0x85EBCA6Bu);
    n = (n ^ (n >> 15u)) * 0x2C1B3C6Du;
    n = (n ^ (n >> 12u)) * 0x297A2D39u;
    return n ^ (n >> 15u);
}

fn choice(about: vec4<f32>, man: u32) -> u32 {
    return mixed(man, u32(about.x) + 1u) % max(u32(about.y), 1u);
}

// How much of a skin's colour is hair that is painted on his scalp: nothing else there is nearly as dark.
fn is_scalp(color: vec3<f32>, about: vec4<f32>) -> f32 {
    return 1.0 - smoothstep(0.05, 0.3, dot(color, vec3(0.2126, 0.7152, 0.0722)) / max(about.z, 1e-4));
}

// `man` 0 is a man as his file has him.
fn dyed(color: vec3<f32>, about: vec4<f32>, chosen: vec4<f32>, man: u32) -> vec3<f32> {
    if man == 0u || about.y < 0.5 {
        return color;
    }
    // Dark hair and dark cloth have deep spots, which would look like dirt in a light colour.
    let light = pow(dot(color, vec3(0.2126, 0.7152, 0.0722)) / max(about.z, 1e-4), 0.6);
    let own = f32(mixed(man, u32(about.x) + 101u) & 0xffffu) / 65535.0;
    let in_his_color = chosen.rgb * mix(color, vec3(light), chosen.w) * (1.0 + about.w * (own * 2.0 - 1.0));
    return min(in_his_color, vec3(1.0));
}
