//! The water that lies and runs on a ship's deck, as a surface with a height.
//!
//! What it does is worked out elsewhere and arrives as [`Held`], squares seen from above in the ship's own space. Here a
//! mesh is laid over them, as high as floor + depth. It cuts through whatever stands on deck, so the depth test draws
//! the waterline. Its light is that of the sea outside, see `aboard_surface.wesl`.

use super::{EveryShader, Prepared, SeaTerms, WaterMaterial, held::Loose};
use crate::{
    cinema::{FlatsNear, Listed},
    look::{Look, Quality},
    scene::{CurrentFrame, Origin, SceneCamera, SceneSet, Thing, to_render},
};
use bevy::{
    asset::{AssetEventSystems, AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor, ShaderType,
            SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use eng_assets::MaskMesh;
use eng_ocean::basin::{Held, SOLID, Square, Squares};

/// Water thinner than this only wets the wood, metres.
const DRY: f32 = 0.002;
/// What fits in the packed number, m/s.
const FASTEST: f32 = 3.9;
/// A floor so much higher than the water beside it is a wall, metres. Water stands against it. Lower ones are beaches.
const STEP: f32 = 0.12;
/// Squares around the water into which its level is carried on.
const MARGIN: usize = 3;
/// Squares over which speeds are evened out, twice. Foam that rides on neighbors of very different speed is drawn out into
/// threads.
const EVEN: i32 = 4;
/// What stands so near the ship's outline belongs to her sides, metres.
const SIDES: f32 = 0.5;
/// Metres from the eye beyond which no deck gets a surface.
const SEEN: f32 = 120.0;
/// Up to here every square has four corners of the mesh, further away one.
const FINE: f32 = 35.0;
/// It is drawn after the wet film on the deck and before spray.
const AFTER_FILMS: f32 = 1.0e4;

/// Ships whose water is drawn here now. The film on their decks shows wet wood only.
#[derive(Resource, Default)]
pub struct Surfaces(HashMap<String, Drawn>);

impl Surfaces {
    pub fn shows(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|drawn| drawn.shown)
    }
}

struct Drawn {
    entity: Entity,
    material: Handle<LooseWater>,
    squares: Handle<ShaderBuffer>,
    /// Near and far.
    meshes: [Handle<Mesh>; 2],
    /// The deck for which it was made.
    on: (Squares, Vec<f32>),
    /// For every row of squares, see [`rails`].
    rails: Vec<[f32; 4]>,
    shown: bool,
}

impl Drawn {
    fn fits(&self, held: &Held) -> bool {
        self.on.0 == held.squares && self.on.1 == held.floor
    }
}

#[derive(ShaderType, Clone, Debug)]
struct LooseTerms {
    ship_from_render: Mat4,
    corner: Vec2,
    side: f32,
    /// Seconds, starts again after an hour.
    time: f32,
    size: UVec2,
    large: FlatsNear,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct LooseWater {
    // The same numbers as in `WaterMaterial`, because the shader shares its functions.
    #[uniform(0)]
    sea: SeaTerms,
    #[texture(4)]
    #[sampler(5)]
    ripples_0: Handle<Image>,
    #[texture(6)]
    ripples_1: Handle<Image>,
    #[texture(7)]
    ripples_2: Handle<Image>,
    #[texture(8)]
    ripples_3: Handle<Image>,
    #[texture(12)]
    streaks: Handle<Image>,
    #[texture(17)]
    lace: Handle<Image>,
    #[uniform(20)]
    deck: LooseTerms,
    #[storage(21, read_only)]
    squares: Handle<ShaderBuffer>,
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("aboard_surface.wesl")).with_source("embedded"))
}

impl Material for LooseWater {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        AFTER_FILMS
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // A front of water hides what lies behind it on the same deck.
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        // Alpha above 1 tells smoothing over frames to keep less history, as for the sea.
        if let Some(Some(target)) = descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut()) {
            let alpha = BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            };
            target.blend = Some(BlendState { alpha, ..BlendState::PREMULTIPLIED_ALPHA_BLENDING });
        }
        Ok(())
    }
}

pub fn build(app: &mut App) {
    embedded_asset!(app, "aboard_surface.wesl");
    app.add_plugins(MaterialPlugin::<LooseWater>::default())
        .init_resource::<Surfaces>()
        .add_systems(
            Update,
            lay.after(super::film::Soak).after(Refreshed).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>),
        )
        .add_systems(
            Update,
            puddle
                .after(super::held::carry)
                .before(lay)
                .run_if(resource_exists::<EveryShader>.and_then(resource_exists::<Prepared>)),
        )
        .add_systems(PostUpdate, mirror.after(Listed).before(AssetEventSystems));
}

/// Puts some water on every ship, so that its shaders are loaded.
fn puddle(prepared: Res<Prepared>, mut loose: ResMut<Loose>) {
    for name in prepared.masks.keys() {
        let squares = Squares { count: [9, 9], size: 0.4, corner: [1.0, 5.0] };
        let floor = (0..squares.len()).map(|i| {
            let edge = |i: usize| i == 0 || i == 8;
            if edge(i % 9) || edge(i / 9) { SOLID } else { 0.0 }
        });
        let mut held = Held::dry(squares, floor.collect(), 0.0);
        for step in &mut held.steps {
            for (square, _) in step.iter_mut().zip(&held.floor).filter(|(_, floor)| **floor < SOLID) {
                *square = Square { depth: 0.4, foam: 0.3, speed: [1.0, -2.0] };
            }
        }
        held.volume = 1.0;
        loose.0.insert(name.clone(), held);
    }
}

/// When the sea's own numbers are those of this picture.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Refreshed;

/// Now, with the water's level carried on into the squares around it. For each square how high the surface is, how
/// deep the water is (less than 0 beside its edge), how much of it is foam, and its speed packed into one number.
///
/// `None` if all is dry.
fn squares(held: &Held, rails: &[[f32; 4]], time: f64) -> Option<Vec<[f32; 4]>> {
    let count = held.squares.len();
    if held.volume <= 0.0 || count == 0 || [held.floor.len(), held.steps[0].len(), held.steps[1].len()] != [count; 3] {
        return None;
    }
    let now: Vec<_> = (0..count).map(|i| held.at(i, time)).collect();
    let mut depth: Vec<f32> = now.iter().map(|water| water.depth).collect();
    let mut known: Vec<bool> =
        depth.iter().zip(&held.floor).map(|(depth, floor)| *depth > DRY && *floor < SOLID).collect();
    if !known.contains(&true) {
        return None;
    }
    let mut level: Vec<f32> = held.floor.iter().zip(&depth).map(|(floor, depth)| floor + depth).collect();
    let mut foam: Vec<f32> = now.iter().map(|water| water.foam).collect();
    let [across, along] = held.squares.count.map(|n| n as i32);
    let speeds = now.iter().map(|water| Vec2::from(water.speed).clamp_length_max(FASTEST));
    let mut speed = even(speeds.collect(), &known, [across, along]);
    for ring in 0..MARGIN {
        let before = known.clone();
        for i in (0..count).filter(|i| !before[*i]) {
            let (x, z) = (i as i32 % across, i as i32 / across);
            let mut sum = (0.0, 0.0, 0.0, 0.0, Vec2::ZERO);
            for (dx, dz) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (x, z) = (x + dx, z + dz);
                if x < 0 || z < 0 || x >= across || z >= along {
                    continue;
                }
                let j = (z * across + x) as usize;
                if before[j] {
                    let share = if dx == 0 || dz == 0 { 1.0 } else { 0.5 };
                    sum.0 += share;
                    sum.1 += share * level[j];
                    sum.2 += share * depth[j];
                    sum.3 += share * foam[j];
                    sum.4 += share * speed[j];
                }
            }
            if sum.0 == 0.0 {
                continue;
            }
            let there = sum.2 / sum.0;
            let above = sum.1 / sum.0 - held.floor[i];
            if above < -STEP {
                // Against a wall, whose face lies somewhere in the first square. Behind one that stands inboard there may
                // be a hole, such as a hatch.
                let [left, right, ..] = rails[z as usize];
                let at = held.squares.middle(x as usize, z as usize)[0];
                let side = at - left < SIDES || right - at < SIDES;
                let reaches = if side { there } else { 0.3 * there };
                (level[i], depth[i]) = (sum.1 / sum.0, if ring == 0 { reaches } else { -there.abs().max(0.03) });
            } else {
                // Its edge lies between here and there.
                depth[i] = above.min(-0.6 * there.abs().max(0.01));
                level[i] = held.floor[i] + depth[i];
            }
            foam[i] = sum.3 / sum.0;
            speed[i] = sum.4 / sum.0;
            known[i] = true;
        }
    }
    let row = |i: usize| {
        if known[i] {
            [level[i], depth[i], foam[i], super::aboard::pack_speed(speed[i])]
        } else {
            let floor = if held.floor[i] < SOLID { held.floor[i] } else { 0.0 };
            [floor - 0.5, -0.5, 0.0, super::aboard::pack_speed(Vec2::ZERO)]
        }
    };
    Some((0..count).map(row).collect())
}

/// Every speed becomes the mean of those around it, where there is water.
fn even(mut speed: Vec<Vec2>, wet: &[bool], [across, along]: [i32; 2]) -> Vec<Vec2> {
    for (count, step, lines) in [(across, 1, along), (along, across, across)].repeat(2) {
        let first = if step == 1 { across } else { 1 };
        let before = speed.clone();
        for line in 0..lines {
            // Sums of a window that moves along the line.
            let (mut sum, mut n) = (Vec2::ZERO, 0.0);
            let at = |i: i32| (line * first + i * step) as usize;
            for i in -EVEN..count {
                if i + EVEN < count && wet[at(i + EVEN)] {
                    (sum, n) = (sum + before[at(i + EVEN)], n + 1.0);
                }
                if i > EVEN && wet[at(i - EVEN - 1)] {
                    (sum, n) = (sum - before[at(i - EVEN - 1)], n - 1.0);
                }
                if i >= 0 && wet[at(i)] {
                    speed[at(i)] = sum / n;
                }
            }
        }
    }
    speed
}

/// For every row of squares: how far the inside of the ship reaches to both sides at the height of a hand above her
/// deck, and how high her sides are there. A deck without sides, such as that of a raft, has no such limits.
fn rails(held: &Held, mask: &MaskMesh) -> Vec<[f32; 4]> {
    let across = held.squares.count[0];
    let rails: Vec<_> = (0..held.squares.count[1])
        .map(|z| {
            let floors = held.floor[z * across..(z + 1) * across].iter().copied().filter(|y| *y < SOLID);
            let Some(floor) = floors.reduce(f32::max) else { return [0.0; 4] };
            let z = held.squares.middle(0, z)[1];
            let wide = across as f32 * held.squares.size;
            let steps = (wide / 0.05) as usize;
            let inside = |x: f32, y: f32| mask.contains(Vec3::new(x, y, z));
            let mut at =
                (0..=steps).map(|i| held.squares.corner[0] + i as f32 * 0.05).filter(|x| inside(*x, floor + 0.2));
            let Some(left) = at.next() else { return [0.0; 4] };
            let right = at.next_back().unwrap_or(left);
            let high = |x: f32| (0..40).map(|i| floor + 0.1 * i as f32).take_while(|y| inside(x, *y)).last();
            let top = high(left + 0.1).unwrap_or(floor).max(high(right - 0.1).unwrap_or(floor));
            [left, right, top, 0.0]
        })
        .collect();
    if rails.iter().any(|row| row[0] < row[1]) { rails } else { vec![[-1e3, 1e3, -1e3, 0.0]; rails.len()] }
}

/// Corners on the deck's squares, with room for the shader to raise them.
fn mesh(held: &Held, finer: u32) -> Mesh {
    let cells = UVec2::from(held.squares.count.map(|n| n as u32)) * finer;
    let step = held.squares.size / finer as f32;
    let corners = (0..=cells.y).flat_map(|z| {
        (0..=cells.x)
            .map(move |x| [held.squares.corner[0] + x as f32 * step, 0.0, held.squares.corner[1] + z as f32 * step])
    });
    let row = cells.x + 1;
    let indices = (0..cells.y).flat_map(|z| {
        (0..cells.x).flat_map(move |x| {
            let first = z * row + x;
            [0, row, 1, 1, row, row + 1].map(|i| first + i)
        })
    });
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.collect::<Vec<[f32; 3]>>())
        .with_inserted_indices(Indices::U32(indices.collect()))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lay(
    mut commands: Commands,
    prepared: Res<Prepared>,
    (loose, frame, origin, look): (Res<Loose>, Res<CurrentFrame>, Res<Origin>, Option<Res<Look>>),
    mut surfaces: ResMut<Surfaces>,
    (mut meshes, mut buffers): (ResMut<Assets<Mesh>>, ResMut<Assets<ShaderBuffer>>),
    (mut materials, seas): (ResMut<Assets<LooseWater>>, Res<Assets<WaterMaterial>>),
    water: Query<(&super::Water, &MeshMaterial3d<WaterMaterial>)>,
    things: Query<(Entity, &Thing)>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut drawn_now: Query<(&mut Visibility, &mut Mesh3d)>,
) {
    if loose.0.is_empty() && surfaces.0.is_empty() {
        return;
    }
    let sea = water.iter().find(|(water, _)| water.0 == 0).and_then(|(_, material)| seas.get(&material.0));
    let (Ok(eye), Some(sea)) = (camera.single(), sea) else { return };
    let low_quality = look.is_some_and(|look| look.quality == Quality::Low);
    let mut wanted = HashMap::<&str, _>::new();
    for (name, held) in &loose.0 {
        let Some(ship) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
        let far = to_render(ship.value.position, &origin).distance(eye.translation);
        if low_quality || far > SEEN {
            continue;
        }
        let Some(mask) = prepared.masks.get(name).filter(|_| held.volume > 0.0) else { continue };
        let known = surfaces.0.get(name).filter(|drawn| drawn.fits(held));
        let rails = known.map_or_else(|| rails(held, mask), |drawn| drawn.rails.clone());
        if let Some(now) = squares(held, &rails, frame.0.time) {
            wanted.insert(name, (now, rails, far));
        }
    }
    for (name, drawn) in &mut surfaces.0 {
        if !wanted.contains_key(name.as_str()) && drawn.shown {
            drawn.shown = false;
            if let Ok((mut visibility, _)) = drawn_now.get_mut(drawn.entity) {
                *visibility = Visibility::Hidden;
            }
        }
    }
    for (name, (mut now, rails, far)) in wanted {
        let held = &loose.0[name];
        let size = UVec2::from(held.squares.count.map(|n| n as u32));
        let ship = frame.0.objects.iter().find(|o| o.name == name).expect("looked up above");
        let terms = LooseTerms {
            ship_from_render: super::aboard::ship_from_render(&ship.value, &origin),
            corner: held.squares.corner.into(),
            side: held.squares.size,
            time: frame.0.time.rem_euclid(3600.0) as f32,
            size,
            large: FlatsNear::default(),
        };
        if surfaces.0.get(name).is_none_or(|drawn| !drawn.fits(held)) {
            let on = things.iter().find(|(_, thing)| matches!(thing, Thing::Object(on) if on == name));
            let Some((on, _)) = on else { continue };
            if let Some(old) = surfaces.0.remove(name) {
                commands.entity(old.entity).despawn();
            }
            let mut first = now.clone();
            first.extend(&rails);
            let squares = buffers.add(ShaderBuffer::new(first, RenderAssetUsages::all()));
            let material = materials.add(LooseWater {
                sea: sea.sea.clone(),
                ripples_0: sea.ripples_0.clone(),
                ripples_1: sea.ripples_1.clone(),
                ripples_2: sea.ripples_2.clone(),
                ripples_3: sea.ripples_3.clone(),
                streaks: sea.streaks.clone(),
                lace: sea.lace.clone(),
                deck: terms.clone(),
                squares: squares.clone(),
            });
            let both = [2, 1].map(|finer| meshes.add(mesh(held, finer)));
            // The shader raises the corners, so Bevy is told how far they reach.
            let floors = held.floor.iter().copied().filter(|y| *y < SOLID);
            let (low, high) = floors.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
            let far_corner = terms.corner + size.as_vec2() * terms.side;
            let bounds = Aabb::from_min_max(
                Vec3::new(terms.corner.x, low - 0.5, terms.corner.y),
                Vec3::new(far_corner.x, high + 2.5, far_corner.y),
            );
            let entity = commands
                .spawn((
                    Mesh3d(both[0].clone()),
                    MeshMaterial3d(material.clone()),
                    Visibility::Inherited,
                    bounds,
                    NotShadowCaster,
                    ChildOf(on),
                ))
                .id();
            let drawn = Drawn {
                entity,
                material,
                squares,
                meshes: both,
                on: (held.squares, held.floor.clone()),
                rails,
                shown: true,
            };
            surfaces.0.insert(name.to_owned(), drawn);
        }
        let drawn = surfaces.0.get_mut(name).expect("just added");
        now.extend(&drawn.rails);
        if let Some(mut squares) = buffers.get_mut(&drawn.squares) {
            *squares = ShaderBuffer::new(now, RenderAssetUsages::all());
        }
        if let Some(mut material) = materials.get_mut(&drawn.material) {
            let large = material.deck.large;
            material.sea = sea.sea.clone();
            material.deck = LooseTerms { large, ..terms };
        }
        if let Ok((mut visibility, mut mesh)) = drawn_now.get_mut(drawn.entity) {
            visibility.set_if_neq(Visibility::Inherited);
            let wanted = &drawn.meshes[usize::from(far > FINE)];
            if mesh.0 != *wanted {
                mesh.0 = wanted.clone();
            }
        }
        drawn.shown = true;
    }
}

/// Large things that the water mirrors. Where they are is known only once everything has moved.
fn mirror(surfaces: Res<Surfaces>, large: Res<FlatsNear>, mut materials: ResMut<Assets<LooseWater>>) {
    for drawn in surfaces.0.values().filter(|drawn| drawn.shown) {
        if let Some(mut material) = materials.get_mut(&drawn.material) {
            material.deck.large = *large;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_ocean::basin::Square;

    const OPEN: [[f32; 4]; 1] = [[0.0, 1.0, 0.0, 0.0]];

    fn row(floor: Vec<f32>, depth: Vec<f32>) -> Held {
        let squares = Squares { count: [floor.len(), 1], size: 0.2, corner: [0.0; 2] };
        let step: Vec<_> = depth.iter().map(|depth| Square { depth: *depth, ..Square::default() }).collect();
        Held { steps: [step.clone(), step], volume: depth.iter().sum::<f32>().into(), ..Held::dry(squares, floor, 0.0) }
    }

    #[test]
    fn a_dry_deck_has_no_surface() {
        assert!(squares(&row(vec![0.0; 5], vec![0.0; 5]), &OPEN, 0.0).is_none());
        assert!(squares(&row(vec![], vec![]), &OPEN, 0.0).is_none());
    }

    #[test]
    fn water_stands_level_against_a_wall_and_thins_out_on_a_deck() {
        let held = row(vec![SOLID, 0.0, 0.0, 0.0, 0.0], vec![0.0, 0.3, 0.3, 0.0, 0.0]);
        let water = squares(&held, &OPEN, 0.0).unwrap();
        assert_eq!(water[0][..2], [0.3, 0.3]);
        assert_eq!(water[1][..2], [0.3, 0.3]);
        assert!(water[3][1] < 0.0 && water[3][0] < 0.0, "the edge is before the first dry square");
    }

    #[test]
    fn it_is_between_its_two_steps() {
        let mut held = row(vec![1.0; 3], vec![0.2; 3]);
        held.steps[1].iter_mut().for_each(|water| water.depth = 0.4);
        held.times = [1.0, 2.0];
        assert!((squares(&held, &OPEN, 1.25).unwrap()[1][0] - 1.25).abs() < 1e-5);
    }

    #[test]
    fn speeds_are_evened_out_over_water_only() {
        let speed = (0..9).map(|i| Vec2::X * if i < 4 { 1.0 } else { 3.0 }).collect();
        let mut wet = [true; 9];
        assert!(even(vec![Vec2::ONE; 9], &wet, [3, 3]).iter().all(|v| v.distance(Vec2::ONE) < 1e-5));
        wet[4..].fill(false);
        let evened = even(speed, &wet, [9, 1]);
        assert!(evened[..4].iter().all(|v| v.distance(Vec2::X) < 1e-5), "{evened:?}");
    }
}
