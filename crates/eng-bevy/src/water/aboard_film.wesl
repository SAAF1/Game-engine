// A film of water on deck, drawn over whatever is there. It is only there until the materials ask `wetness_at`
// themselves, see `aboard.wesl`.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_functions::{apply_pbr_lighting, calculate_view, main_pass_post_lighting_processing},
    mesh_view_bindings::view,
    pbr_types::pbr_input_new,
};
import super::super::cinema::{air::Air, flats::{Flats, MOST_FLATS, faces, meets, shines}, through_air::{sky_light, through_air}};
import super::super::lumps::noise;
import super::aboard::{running, water_at};

struct WetFilm {
    ship_from_render: mat4x4<f32>,
    air: Air,
    /// 0 where the surfaces themselves show that they are wet. Then this is only the water that runs over them.
    soaks: f32,
    /// 0 where `aboard_surface.wesl` draws the water itself.
    stands: f32,
    /// Sails and the like that still water mirrors.
    large: Flats,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> deck: WetFilm;

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var foam: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var foam_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Must stay in front of the loop in `water_at`: the first look at the view. For hidden pixels Linux's software driver leaves
    // a loop too soon, and what was first looked up in there is lost after it. `tests/deck_film.rs` dies without this.
    let toward_eye = calculate_view(in.world_position, false);
    let p = (deck.ship_from_render * vec4(in.world_position.xyz, 1.0)).xyz;
    // The map's squares are as wide as a foot is long, twice over. Water's edge has tongues and fingers smaller than that.
    let strays = vec3(noise(p * 1.7 + 21.0) + 0.45 * noise(p * 5.3 + 2.0), 0.0, noise(p * 1.7 + 47.0) + 0.45 * noise(p * 5.3 + 31.0)) - vec3(0.725, 0.0, 0.725);
    var water = water_at(in.world_position.xyz + 0.65 * (strays * mat3x3(deck.ship_from_render[0].xyz, deck.ship_from_render[1].xyz, deck.ship_from_render[2].xyz)));
    water.depth *= deck.stands;
    let wetness = water.wet;
    if max(wetness * deck.soaks, 20.0 * water.depth) < 0.02 {
        discard;
    }
    let pixel = length(fwidth(p));
    let dx = dpdx(p.xz);
    let dy = dpdy(p.xz);
    let world_normal = normalize(select(-in.world_normal, in.world_normal, front));
    let up = (deck.ship_from_render * vec4(world_normal, 0.0)).y;
    if up < -0.3 {
        discard;
    }
    // Spots at first and at last, one wet surface in between. On upright planks it runs down.
    let runs = mix(vec3(9.0, 1.0, 9.0), vec3(5.0), smoothstep(0.3, 0.8, up));
    let broad = noise(p * 1.3 + 3.0);
    let spots = mix(noise(p * runs), 0.5, smoothstep(0.05, 0.2, pixel));
    let fine = mix(noise(p * runs * 3.7 + 7.0), 0.5, smoothstep(0.015, 0.06, pixel));
    let ragged = 0.45 * broad + 0.35 * spots + 0.2 * fine;
    let damp = deck.soaks * smoothstep(0.0, 0.3, 1.5 * wetness - ragged * 0.9);
    // Water runs off soon. What is left stands in shallow pools, and the rest is only dark.
    let pools = 0.6 * noise(p * vec3(0.9, 0.9, 0.35) + 11.0) + 0.25 * spots + 0.15 * fine;
    var film = deck.soaks * smoothstep(0.0, 0.1, 0.9 * wetness - pools - 0.36);
    // A sea that came aboard: white and torn where it has just come over or runs fast, clear behind.
    var white = 0.0;
    var waves = vec2(0.0);
    var lumps = vec2(0.0);
    var stands = 0.0;
    var deep = 0.0;
    if water.depth > 0.002 {
        let fast = length(water.speed);
        // Its edge has fingers a hand or two wide. What stands in it is under water as far as that reaches.
        let torn = 0.6 * noise(p * 2.3 + 5.0) + 0.4 * noise(vec3(p.x + 0.6 * p.z, 2.0, p.z - 0.6 * p.x) * 6.0);
        deep = water.depth - 0.05 * torn;
        let reach = water.depth + 0.12 * water.foam * torn + 0.02;
        let body = smoothstep(0.0, 0.015, deep) * (1.0 - smoothstep(reach - 0.02, reach + 0.02, water.above));
        film = max(film, body);
        stands = body;
        let front = 1.0 - smoothstep(0.01, 0.05, deep);
        // The pattern says how much foam it takes to turn a spot white.
        let turns = running(water);
        // It is dense where it piles up, and has holes where it is shallow.
        let holes = noise(vec3(p.x - turns[0].x, 5.0, p.z - turns[0].y) * 1.5) * (1.0 - turns[0].z)
            + noise(vec3(p.x - turns[1].x, 9.0, p.z - turns[1].y) * 1.5) * (1.0 - turns[1].z);
        let much = clamp(0.08 + 0.75 * water.foam + front * (0.1 + 0.12 * min(fast, 2.0)) - 0.5 * holes * (1.0 - 0.8 * smoothstep(0.04, 0.16, deep)), 0.0, 0.85);
        for (var i = 0; i < 2; i++) {
            let q = p.xz - turns[i].xy + f32(i) * 0.77;
            // Large holes and small bubbles, turned against each other.
            let large = textureSampleGrad(foam, foam_sampler, q * 0.31, dx * 0.31, dy * 0.31);
            let turned = vec2(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8);
            let small = textureSampleGrad(foam, foam_sampler, turned * 1.1, dx * 1.1, dy * 1.1);
            let tiny = textureSampleGrad(foam, foam_sampler, turned.yx * 3.7, dx.yx * 3.7, dy.yx * 3.7);
            let takes = 0.45 * large.x + 0.33 * small.x + 0.22 * tiny.x;
            let here = body * (1.0 - turns[i].z);
            // Thin at its edges, where the planks show through the bubbles, and lumpy where it is thick.
            let thick = smoothstep(takes - 0.12, takes + 0.4, much);
            white += here * thick * (1.15 - 0.5 * tiny.x);
            lumps += here * (0.5 * small.zw + 0.5 * tiny.zw);
            waves += here * (large.zw + 0.4 * small.zw);
        }
        white = saturate(white);
        // It lies calm in one place and is stirred up in another.
        waves *= (0.15 + 1.5 * broad * broad) * (0.35 + 0.65 * min(fast, 1.0)) * smoothstep(0.0, 0.06, deep);
        // Only what lies flat is a mirror.
        waves *= smoothstep(0.5, 0.8, up);
    }
    var pbr = pbr_input_new();
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = toward_eye;
    pbr.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    pbr.world_normal = world_normal;
    pbr.N = normalize(world_normal + (vec3(broad, spots, fine) - 0.5) * 0.06 + vec3(waves.x, 0.0, waves.y) * mix(0.35, 0.9, stands)
        + vec3(lumps.x, 0.0, lumps.y) * 1.6 * white);
    pbr.material.base_color = vec4(vec3(0.75 * white), 1.0);
    pbr.material.perceptual_roughness = mix(mix(mix(0.5, 0.13, film), 0.06, stands), 0.7, white);
    pbr.material.reflectance = vec3(0.354);
    // Rails, sails and masts hide much of the sky from the deck.
    // Where sails are known, only the rest is guessed.
    let sky = mix(0.4, select(mix(0.42, 0.6, deck.soaks), 0.8, deck.large.count > 0u), stands);
    pbr.specular_occlusion = sky;
    var light = apply_pbr_lighting(pbr).rgb;
    // The nearest large thing takes the place of the sky.
    if stands > 0.0 {
        let place = in.world_position.xyz;
        var ray = reflect(-pbr.V, pbr.N);
        ray.y = max(ray.y, 0.01);
        var most = 0.0;
        var which = 0u;
        var fills = 0.0;
        for (var i = 0u; i < min(deck.large.count, u32(MOST_FLATS)); i++) {
            let met = meets(deck.large.flats[i], place, ray, 0.06);
            if met.y / (1.0 + met.x) > most {
                most = met.y / (1.0 + met.x);
                which = i;
                fills = met.y;
            }
        }
        if most > 0.0 {
            let seen = view.exposure * shines(deck.large.flats[which], place, sky_light(faces(deck.large.flats[which], place), 16.0) / view.exposure);
            let much = sky * stands * fills * (1.0 - white) * (0.02 + 0.98 * pow(1.0 - saturate(dot(pbr.N, pbr.V)), 5.0));
            light = max(light + much * (seen - sky_light(ray, 1.0)), 0.25 * light);
        }
    }
    light *= max(max(0.18 * damp, film), white);
    // The picture can't hold more than 65504, and the sun in still water comes near.
    light = min(light, vec3(200.0));
    // Planks that are dark already need less of it to look wet, and show through more.
    // Clear water hides next to nothing, only where it is deep and full of air. From the side its mirror does.
    let mirrors = pow(1.0 - saturate(dot(pbr.N, pbr.V)), 5.0);
    let hides = max(mix(0.12, 0.6, deck.soaks) * mix(0.5, 1.0, smoothstep(0.0, 0.2, deep)), mirrors);
    let color = vec4(light, mix(mix(0.42 * damp, hides, stands), 0.92, white));
    return through_air(deck.air, main_pass_post_lighting_processing(pbr, color), in.world_position.xyz);
}
