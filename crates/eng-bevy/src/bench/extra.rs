//! The dearest camera again, in Medium, with one thing changed at a time. Each change is one line of the report.
//! Whatever goes wrong with one of them only costs that line.

use self::answers::{Answer, Answers};
use super::{
    memory::{Memory, memory},
    *,
};
use crate::{
    character::aside::Still,
    cinema::{Cinema, DrawnShare, HalfGlow, JoinWork, LastSteps, Occlusion, OverheadLight, SkipEmptyPass},
    draws::Grouping,
    indoors::{IndoorLight, LargerBoxes},
    lamps::KeepShadowsLonger,
    look::Without,
    models::{CoarserMen, LessInShadows, OtherLimits, WithoutCoarsest, WithoutMaps},
    play::{PlayAgain, Trails},
    reuse::TriangleOrder,
    scene::{Crowd, CurrentFrame, Eye, LeftOut, SceneCamera, Thing, far},
    shaders::ShaderProblems,
    skins::Bones,
    smoke::SmokeWork,
    stats::{JOBS, MainThread, RENDER_STAGES, RenderThread, STAGES},
    surface::{PlacesSeen, RoomWork, SurfaceNoise, WetPlaces},
    water::{KeepEveryPixel, Loose, LooseWater, NoSplashes, Overlay, SeaWork, WaterMirror, WholeCards},
};
use bevy::platform::collections::HashSet;
use bevy::{
    core_pipeline::{Skybox, tonemapping::Tonemapping},
    ecs::{entity_disabling::Disabled, query::Allow},
    render::renderer::{RenderDevice, RenderQueue},
};
use eng_physics::Layer;

mod answers;
mod parts;

/// The one with the most work, in `benchmark.scenario.ron`. Other scenarios use their first.
const CAMERA: &str = "deck";
const SIZE: (u32, u32) = (1920, 1080);
const SETTLE: f32 = 1.0;
const FRAMES_SECONDS: f32 = 4.0;
const CARD_SECONDS: f32 = 2.5;
/// Seconds. A window hidden for this long won't come back, and the cameras are measured already.
const LONGEST_HIDDEN: f32 = 60.0;
/// No change is started later than this many seconds after the first camera.
const LONGEST_RUN: f32 = 220.0;
/// In a list of costs every change is measured several times, so each time may be short. On a machine that never gets
/// steady, waiting longer wouldn't help.
const COSTS_FRAMES_SECONDS: f32 = 2.0;
const COSTS_CARD_SECONDS: f32 = 1.5;
const COSTS_LONGEST_SETTLE: f32 = 4.0;
const WARM: f32 = 0.4;
/// Milliseconds of the card. Slower than any picture should be, even the first of its kind.
const SLOW: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Change {
    name: &'static str,
    size: (u32, u32),
    without: Without,
    sea_keeps_pixels: bool,
    sea: SeaWork,
    surface_noise: SurfaceNoise,
    /// How many of the people are drawn. All of them if `None`.
    people: Option<usize>,
    without_coarsest: usize,
    share: f32,
    /// Three directions of corner shading in every picture, instead of one.
    shaded_at_once: bool,
    /// `None` leaves it as the program was started.
    mirror: Option<bool>,
    without_sea: bool,
    /// `None` leaves it as the program was started.
    loose: Option<LooseWater>,
    without_splashes: bool,
    /// Splashes on cards that are drawn whole, as they were at first.
    whole_cards: bool,
    smoke: SmokeWork,
    /// How many ships are drawn. All of them if `None`.
    ships: Option<usize>,
    without_ropes: bool,
    /// Instead of the first limits of small things' detail levels.
    limits: &'static [f32],
    /// See [`WithoutMaps`].
    without_maps: u8,
    unshadowed: Option<Casters>,
    /// How wide each shadow map is. As the look wants it if `None`.
    map_size: Option<usize>,
    /// Of each of the six sides around a lamp.
    lamp_map_size: Option<usize>,
    one_shadow_sample: bool,
    less_in_shadows: LessInShadows,
    skip_empty_pass: bool,
    join: JoinWork,
    fewer_corner_samples: bool,
    crowd: Crowd,
    bones: Bones,
    without_overlay: Option<Overlay>,
    without_sky: bool,
    without_tones: bool,
    overhead: OverheadLight,
    last_steps: LastSteps,
    places: PlacesSeen,
    triangles: TriangleOrder,
    grouping: Grouping,
    /// See [`CoarserMen`].
    coarser_men: f32,
    half_glow: bool,
    /// Rooms are lit by the whole sky, as if they had no walls.
    without_rooms: bool,
    room_work: RoomWork,
    /// See [`KeepShadowsLonger`].
    lamp_shadows_longer: bool,
    /// See [`LargerBoxes`].
    larger_boxes: f32,
    /// Only meshes with this in their name are drawn, and neither sea nor people: the most that leaving out what walls hide
    /// could save.
    only_named: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Casters {
    People,
    Ships,
    /// Everything else: land, crates.
    Others,
}

/// The most important first, because the time may run out.
/// What a scene holds decides what is worth switching. The plain scene shows what the effects cost, one with worn
/// surfaces what those cost, and one with modelled people what they cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Plain,
    Surfaces,
    People,
    /// What each effect costs, at this size. See [`super::Costs`].
    Costs(Costs),
}

fn changes(kind: Kind) -> Vec<Change> {
    let all = Without::default();
    let change = |name, without| Change {
        name,
        size: SIZE,
        without,
        sea_keeps_pixels: false,
        sea: SeaWork::default(),
        surface_noise: SurfaceNoise::Stored,
        people: None,
        without_coarsest: 0,
        share: 1.0,
        shaded_at_once: false,
        mirror: None,
        without_sea: false,
        loose: None,
        without_splashes: false,
        whole_cards: false,
        smoke: SmokeWork { none: false, every_puff: false, no_shadows: false },
        ships: None,
        without_ropes: false,
        limits: &[],
        without_maps: 0,
        unshadowed: None,
        map_size: None,
        lamp_map_size: None,
        one_shadow_sample: false,
        less_in_shadows: LessInShadows { only_where_seen: false, light_people: false, no_crumbs: false },
        skip_empty_pass: true,
        join: JoinWork::Joined,
        fewer_corner_samples: false,
        crowd: Crowd::default(),
        bones: Bones::default(),
        without_overlay: None,
        without_sky: false,
        without_tones: false,
        overhead: OverheadLight::default(),
        last_steps: LastSteps::default(),
        places: PlacesSeen::default(),
        triangles: TriangleOrder::default(),
        grouping: Grouping::default(),
        coarser_men: 1.4,
        half_glow: false,
        without_rooms: false,
        room_work: RoomWork::All,
        lamp_shadows_longer: false,
        larger_boxes: 1.0,
        only_named: None,
    };
    if let Kind::Costs(Costs { size, part: Some(part), .. }) = kind {
        let everything =
            Change { size, share: DrawnShare::BUILT_UP.0, mirror: Some(true), ..change("everything", all) };
        return parts::lines(part, everything);
    }
    if let Kind::Costs(Costs { size, only, .. }) = kind {
        let mut lines: Vec<_> = costs(size).into_iter().map(|part| part(change("", all))).collect();
        let first = lines.remove(0);
        lines.retain(|line| only.split(',').any(|word| line.name.contains(word.trim())));
        lines.insert(0, first);
        return lines;
    }
    let first = change("1920 x 1080", all);
    let large = Change { size: (2560, 1600), ..change("2560 x 1600", all) };
    // If this differs from the first, the machine got slower or faster meanwhile.
    let again = change("like the first again", all);
    if kind == Kind::People {
        let one = Change { people: Some(1), ..change("with one of the people in the picture", all) };
        let none = Change {
            people: Some(0),
            ..change("without people in the picture (they keep their close-up shadow map)", all)
        };
        return vec![first, large, none, one, again];
    }
    if kind == Kind::Surfaces {
        let plain = Change { surface_noise: SurfaceNoise::Constant, ..change("surfaces without their noise", all) };
        return vec![first, large, plain, change("without shadows", Without { shadows: true, ..all }), again];
    }
    vec![
        first,
        large,
        change("without corner shading (SSAO) and without the depth pass it needs", Without { occlusion: true, ..all }),
        change("without smooth edges (SMAA)", Without { smoothing: true, ..all }),
        change("without sky light", Without { sky_light: true, ..all }),
        change("without shadows", Without { shadows: true, ..all }),
        Change { sea_keeps_pixels: true, ..change("sea without discard", all) },
        again,
    ]
}

/// How many lines a list of costs has, without the first.
pub(super) fn cost_count(costs: Costs) -> usize {
    changes(Kind::Costs(costs)).len() - 1
}

/// The first is what every other one is compared with.
fn costs(size: (u32, u32)) -> Vec<Box<dyn Fn(Change) -> Change>> {
    let all = Without::default();
    let line = |name: &'static str, change: fn(&mut Change)| -> Box<dyn Fn(Change) -> Change> {
        Box::new(move |mut plain| {
            (plain.name, plain.size, plain.mirror) = (name, size, Some(true));
            plain.without = all;
            change(&mut plain);
            plain
        })
    };
    vec![
        line("everything", |_| {}),
        line("sea", |change| change.without_sea = true),
        line("working out the waves", |change| change.sea.frozen = true),
        line("following rays to the sea only once (below zero is what that saves)", |change| {
            change.sea.traced_twice = true;
        }),
        line("keeping the waves from picture to picture (below zero is what that saves)", |change| {
            change.sea.added_up = true;
        }),
        line("near a shore, reading the waves instead of adding them up for each pixel (the same)", |change| {
            change.sea.added_up_per_pixel = true;
        }),
        line("mirror", |change| change.mirror = Some(false)),
        line("corner shading", |change| change.without.occlusion = true),
        line("corner shading in one direction per picture (below zero is what that saves)", |change| {
            change.shaded_at_once = true;
        }),
        line("leaving that out on sea and sky (below zero is what that saves)", |change| {
            change.without.dry_corners = true;
        }),
        line("surface noise", |change| change.surface_noise = SurfaceNoise::Constant),
        line("reading surface noise instead of working it out (below zero is what that saves)", |change| {
            change.surface_noise = SurfaceNoise::WorkedOut;
        }),
        line("haze", |change| change.without.haze = true),
        line("leaving haze out where nobody sees it (below zero is what that saves)", |change| {
            change.without.sparing_haze = true;
        }),
        line("rain", |change| change.without.rain = true),
        line("the grey of far rain", |change| change.without.rain_veil = true),
        line("drops in the air and their splashes", |change| change.without.rain_drops = true),
        line("rings of drops on the sea and on wet things", |change| change.without.rain_rings = true),
        line("what wet things mirror", |change| change.without.wet_mirror = true),
        line("one ray for that instead of three (below zero is what that saves)", |change| {
            change.without.one_mirror_ray = true;
        }),
        line("smoothing", |change| change.without.smoothing = true),
        line("shadows", |change| change.without.shadows = true),
        line("glow", |change| change.without.glow = true),
        line("sharpness and grain", |change| change.without.finish = true),
        line("people", |change| change.people = Some(0)),
        line("small things' coarsest detail level (below zero is what that saves)", |change| {
            change.without_coarsest = 1
        }),
        line("small things' two coarsest detail levels (the same)", |change| change.without_coarsest = 2),
        line("three quarters of all pixels", |change| {
            change.size = (change.size.0 / 2, change.size.1 / 2);
        }),
        line("drawing at two thirds and building the picture up", |change| change.share = 2.0 / 3.0),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Decides whether there is time for another.
    Next,
    /// [`switch`] does it at the start of the next frame.
    Switch,
    Settle,
    /// Whole frames.
    Frames,
    /// The graphics card's work.
    Card,
}

struct Health {
    change: usize,
    /// How many pictures were timed, and what went wrong with the others.
    timed: usize,
    faults: Faults,
    memory: Memory,
    /// The card's time for each of [`PARTS`], to see which of them grows with time.
    parts: Option<[f32; PARTS.len()]>,
    /// Seconds in the scene.
    scene: f64,
    wet_places: usize,
    /// Cubic metres of water on the decks of all ships.
    aboard: f64,
    /// How many pieces of loose water the simulation moved, whether drawn or not.
    pieces: usize,
}

type MainParts = [f32; STAGES.len() + JOBS.len()];
type RenderParts = [f32; RENDER_STAGES.len()];

/// While this exists, the cameras are done.
#[derive(Resource)]
pub(super) struct Extra {
    camera: Option<String>,
    changes: Vec<Change>,
    current: usize,
    step: Step,
    /// Since this step began.
    elapsed: f32,
    /// Since the last hitch or change of size.
    calm: f32,
    /// Frames since this step began.
    pictures: usize,
    steady: bool,
    frames: Vec<f32>,
    size: (u32, u32),
    restarts: usize,
    /// The first one's frame and card times.
    first: Option<(f32, Option<f32>)>,
    costs: Option<Costs>,
    /// What was measured of each change, in the order it happened. `None` where it failed.
    rounds: Vec<(usize, Option<Cost>)>,
    /// The card's time for each of [`PARTS`], for every one of `rounds` that has it.
    parts: Vec<(usize, [f32; PARTS.len()])>,
    /// The main thread's time in each frame since this step began.
    main: Vec<f32>,
    /// The middle of those for `rounds` that have a time, and how many people were near enough to the picture to move.
    mains: Vec<(usize, f32, usize)>,
    /// What it did in each frame, and the middle of those, like `mains`.
    stages: Vec<MainParts>,
    mains_parts: Vec<(usize, MainParts)>,
    /// The size each of `rounds` that has a time was really drawn at.
    sizes: Vec<(usize, (u32, u32))>,
    /// After each measured line.
    health: Vec<Health>,
    /// The render thread's time, like `main`.
    render: Vec<f32>,
    renders: Vec<(usize, f32)>,
    render_stages: Vec<RenderParts>,
    renders_parts: Vec<(usize, RenderParts)>,
    /// How long the card had nothing of a picture to do between two of them.
    between: Vec<(usize, f32)>,
    /// Before a part of the test is measured, everything it will draw is drawn once, so that all shaders are there.
    warming: bool,
    answers: Answers,
}

impl Extra {
    pub(super) fn new(cameras: &[&str], kind: Kind) -> Self {
        let camera = cameras.iter().find(|name| **name == CAMERA).or(cameras.first());
        Self {
            camera: camera.map(|name| name.to_string()),
            changes: changes(kind),
            current: 0,
            step: Step::Next,
            elapsed: 0.0,
            calm: 0.0,
            pictures: 0,
            steady: true,
            frames: Vec::new(),
            size: SIZE,
            restarts: 0,
            first: None,
            costs: None,
            rounds: Vec::new(),
            parts: Vec::new(),
            main: Vec::new(),
            mains: Vec::new(),
            stages: Vec::new(),
            mains_parts: Vec::new(),
            sizes: Vec::new(),
            health: Vec::new(),
            render: Vec::new(),
            renders: Vec::new(),
            render_stages: Vec::new(),
            renders_parts: Vec::new(),
            between: Vec::new(),
            warming: false,
            answers: Answers::default(),
        }
    }

    pub(super) fn costs(cameras: &[&str], costs: Costs) -> Self {
        Self {
            costs: Some(costs),
            size: costs.size,
            warming: costs.part.is_some(),
            ..Self::new(cameras, Kind::Costs(costs))
        }
    }

    fn go(&mut self, step: Step) {
        (self.step, self.elapsed, self.pictures) = (step, 0.0, 0);
        if step == Step::Settle {
            self.calm = 0.0;
            self.frames.clear();
            self.main.clear();
            self.stages.clear();
            self.render.clear();
        }
    }
}

pub(super) struct ExtraPlugin;

impl Plugin for ExtraPlugin {
    fn build(&self, app: &mut App) {
        // A scene without a sea never loads these, but they can be switched all the same.
        app.init_resource::<KeepEveryPixel>()
            .init_resource::<SeaWork>()
            .init_resource::<WaterMirror>()
            .init_resource::<LooseWater>()
            .init_resource::<NoSplashes>()
            .init_resource::<WholeCards>()
            .init_resource::<Trails>()
            .add_systems(First, switch.run_if(resource_exists::<Extra>))
            .add_systems(Last, undress.run_if(resource_exists::<Extra>))
            .add_systems(Update, measure.before(SceneSet::Camera).run_if(resource_exists::<Extra>));
    }
}

/// A mesh that casts no shadow for as long as a [`Change`] says so.
#[derive(Component)]
struct Muted;

/// Takes off a new camera again what `look` gave it.
fn undress(
    extra: Res<Extra>,
    mut commands: Commands,
    skies: Query<Entity, With<Skybox>>,
    mut tones: Query<&mut Tonemapping>,
) {
    let Some(change) = extra.changes.get(extra.current) else { return };
    if change.without_sky {
        skies.iter().for_each(|camera| _ = commands.entity(camera).remove::<Skybox>());
    }
    if change.without_tones {
        tones.iter_mut().for_each(|mut tones| _ = tones.set_if_neq(Tonemapping::None));
    }
}

/// Before `look` runs, so that not one frame is drawn half changed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn switch(
    mut extra: ResMut<Extra>,
    mut look: ResMut<Look>,
    mut without: ResMut<Without>,
    (mut water, mut work, mut noise): (ResMut<KeepEveryPixel>, ResMut<SeaWork>, ResMut<SurfaceNoise>),
    (mut overhead, mut steps, mut places, mut triangles): (
        ResMut<OverheadLight>,
        ResMut<LastSteps>,
        ResMut<PlacesSeen>,
        ResMut<TriangleOrder>,
    ),
    (mut share, mut mirror, mut coarsest, mut loose, mut calm, mut whole, mut smoke): (
        ResMut<DrawnShare>,
        ResMut<WaterMirror>,
        ResMut<WithoutCoarsest>,
        ResMut<LooseWater>,
        ResMut<NoSplashes>,
        ResMut<WholeCards>,
        ResMut<SmokeWork>,
    ),
    (
        mut limits,
        mut maps,
        mut map_size,
        mut grouping,
        mut coarser_men,
        mut half_glow,
        mut rooms,
        mut room_work,
        mut lamp_shadows,
        mut boxes,
    ): (
        ResMut<OtherLimits>,
        ResMut<WithoutMaps>,
        ResMut<DirectionalLightShadowMap>,
        ResMut<Grouping>,
        ResMut<CoarserMen>,
        ResMut<HalfGlow>,
        ResMut<IndoorLight>,
        ResMut<RoomWork>,
        ResMut<KeepShadowsLonger>,
        ResMut<LargerBoxes>,
    ),
    (mut less, mut skip, mut crowd, mut bones, mut join): (
        ResMut<LessInShadows>,
        ResMut<SkipEmptyPass>,
        ResMut<Crowd>,
        ResMut<Bones>,
        ResMut<JoinWork>,
    ),
    (data, mut own_size, mut lamp_maps): (
        Res<SceneData>,
        Local<Option<usize>>,
        ResMut<bevy::light::PointLightShadowMap>,
    ),
    meshes: Query<(Entity, Option<&Name>, Has<Muted>), (With<Mesh3d>, Allow<Disabled>)>,
    (parents, owners): (Query<&ChildOf>, Query<&Thing>),
    (sea, overlays, cinema): (Query<Entity, Sea>, Query<(Entity, &Overlay)>, Option<ResMut<Cinema>>),
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    cameras: Query<Entity, With<SceneCamera>>,
    things: Query<(Entity, &Thing)>,
    mut commands: Commands,
) {
    if extra.step != Step::Switch {
        return;
    }
    let Some(change) = extra.changes.get(extra.current) else { return };
    look.set_if_neq(Look { quality: Quality::Medium, ..*look });
    without.set_if_neq(change.without);
    water.set_if_neq(KeepEveryPixel(change.sea_keeps_pixels));
    // Without the sea nobody asks where its waves are, so they aren't worked out either. Nor what mirrors in it, below.
    work.set_if_neq(SeaWork { frozen: change.sea.frozen || change.without_sea, ..change.sea });
    noise.set_if_neq(change.surface_noise);
    share.set_if_neq(DrawnShare(change.share));
    coarsest.set_if_neq(WithoutCoarsest(change.without_coarsest));
    if let Some(change) = change.loose {
        loose.set_if_neq(change);
    }
    calm.set_if_neq(NoSplashes(change.without_splashes));
    whole.set_if_neq(WholeCards(change.whole_cards));
    let size = change.lamp_map_size.unwrap_or(bevy::light::PointLightShadowMap::default().size);
    if lamp_maps.size != size {
        lamp_maps.size = size;
    }
    smoke.set_if_neq(change.smoke);
    rooms.set_if_neq(if change.without_rooms { IndoorLight::Unlit } else { IndoorLight::On });
    room_work.set_if_neq(change.room_work);
    lamp_shadows.set_if_neq(KeepShadowsLonger(change.lamp_shadows_longer));
    boxes.set_if_neq(LargerBoxes(change.larger_boxes));
    if let Some(on) = change.mirror.map(|on| on && !change.without_sea)
        && mirror.0 != on
    {
        mirror.0 = on;
    }
    if let Some(mut cinema) = cinema.filter(|_| extra.costs.is_some()) {
        // The sky and the rest of the look stay as they are.
        let shading = if change.shaded_at_once { Occlusion::High } else { Occlusion::OverFrames };
        let cinema = cinema.bypass_change_detection();
        cinema.shade_corners(shading, change.fewer_corner_samples);
        let size = change.map_size.unwrap_or(*own_size.get_or_insert(cinema.shadow_size()));
        if cinema.shape_shadows(size, change.one_shadow_sample) {
            map_size.size = size;
        }
    }
    // See `super::measure`.
    for sea in &sea {
        commands.entity(sea).insert(RenderLayers::layer(if change.without_sea { 31 } else { 0 }));
    }
    for (mesh, overlay) in &overlays {
        let hidden = change.without_overlay == Some(*overlay) || (change.without_sea && *overlay == Overlay::Spray);
        commands.entity(mesh).insert(RenderLayers::layer(if hidden { 31 } else { 0 }));
    }
    if (window.physical_width(), window.physical_height()) != change.size {
        window.resolution.set_physical_resolution(change.size.0, change.size.1);
    }
    limits.set_if_neq(OtherLimits(change.limits));
    less.set_if_neq(change.less_in_shadows);
    join.set_if_neq(change.join);
    overhead.set_if_neq(change.overhead);
    steps.set_if_neq(change.last_steps);
    places.set_if_neq(change.places);
    triangles.set_if_neq(change.triangles);
    // Only a new camera notices, see below.
    grouping.set_if_neq(change.grouping);
    coarser_men.set_if_neq(CoarserMen(change.coarser_men));
    half_glow.set_if_neq(HalfGlow(change.half_glow));
    skip.set_if_neq(SkipEmptyPass(change.skip_empty_pass));
    maps.set_if_neq(WithoutMaps(change.without_maps));
    crowd.set_if_neq(change.crowd);
    bones.set_if_neq(change.bones);
    let scenario = &data.scenario;
    let ships = || scenario.objects.iter().filter(|object| object.body.layer == Layer::Hull);
    for (entity, thing) in &things {
        let shown = match thing {
            Thing::Character(name) => {
                let place = scenario.characters.iter().position(|person| person.name == *name);
                change.people.zip(place).is_none_or(|(most, i)| i < most)
            }
            Thing::Object(name) => {
                let place = ships().position(|ship| ship.name == *name);
                change.ships.zip(place).is_none_or(|(most, i)| i < most)
            }
        };
        if shown {
            commands.entity(entity).remove::<LeftOut>();
        } else {
            commands.entity(entity).insert(LeftOut);
        }
    }
    for (mesh, name, muted) in &meshes {
        let owner = || std::iter::once(mesh).chain(parents.iter_ancestors(mesh)).find_map(|part| owners.get(part).ok());
        let casters = || match owner()? {
            Thing::Character(_) => Some(Casters::People),
            Thing::Object(name) if ships().any(|ship| ship.name == *name) => Some(Casters::Ships),
            Thing::Object(_) => Some(Casters::Others),
        };
        let mute = change.unshadowed.is_some() && casters() == change.unshadowed;
        if mute && !muted {
            commands.entity(mesh).insert((Muted, NotShadowCaster));
        } else if muted && !mute {
            commands.entity(mesh).remove::<(Muted, NotShadowCaster)>();
        }
        let named = |word| name.is_some_and(|name| name.contains(word));
        // The word stays the same in a list of changes, so all others come back afterwards.
        let word = extra.changes.iter().find_map(|change| change.only_named);
        let other = word.is_some_and(|word| !named(word)) && owner().is_some();
        if extra.costs.is_some_and(|costs| costs.part.is_some()) && (named("rope") || other) {
            let hidden = (change.without_ropes && named("rope")) || (change.only_named.is_some() && other);
            commands.entity(mesh).insert(RenderLayers::layer(if hidden { 31 } else { 0 }));
        }
    }
    if let Some(camera) = &extra.camera {
        commands.insert_resource(ActiveCamera(camera.clone()));
    }
    // A camera is only dressed when it is new.
    cameras.iter().for_each(|camera| commands.entity(camera).despawn());
    commands.spawn((SceneCamera, Camera3d::default()));
    extra.restarts = 0;
    extra.go(Step::Settle);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn measure(
    mut extra: ResMut<Extra>,
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    (gpu, main, render, device, queue): (
        Res<GpuTimes>,
        Res<MainThread>,
        Res<RenderThread>,
        Res<RenderDevice>,
        Res<RenderQueue>,
    ),
    people: Query<(&Thing, &Visibility)>,
    shown: Res<Shown>,
    mut occluded: MessageReader<WindowOccluded>,
    window: Single<&Window, With<PrimaryWindow>>,
    problems: Res<ShaderProblems>,
    (mut again, now, wet, loose, trails, eye, still): (
        Option<ResMut<PlayAgain>>,
        Res<CurrentFrame>,
        Res<WetPlaces>,
        Option<Res<Loose>>,
        Res<Trails>,
        Res<Eye>,
        Query<(), With<Still>>,
    ),
    mut exit: MessageWriter<AppExit>,
) {
    let (extra, bench) = (&mut *extra, &mut *bench);
    let frame = time.delta_secs().max(f32::EPSILON);
    bench.running += frame;
    let occluded = occluded.read().last().map(|now| now.occluded);
    if extra.warming {
        let what = extra.changes.get(extra.current).map_or("the end", |change| change.name);
        match extra.answers.look(&queue, frame) {
            Answer::Fine => {}
            Answer::Never => {
                bench.add(&format!(
                    "\nThe graphics card stopped answering while \"{what}\" was drawn. NOTHING MEASURED.\n"
                ));
                _ = bench.finish();
                exit.write(AppExit::error());
                return;
            }
        }
    }
    let hidden = bench.watch.look(shown.0.load(Ordering::Relaxed), occluded, frame);
    if extra.step == Step::Next {
        if extra.warming {
            if let Some(change) = extra.changes.get(extra.current) {
                println!("drawn once: {}", change.name);
                gpu.measure(true);
                extra.go(Step::Switch);
                return;
            }
            bench.add(&format!("\neverything was drawn once before measuring: {:.0} s\n", bench.running));
            if extra.costs.is_some_and(|costs| matches!(costs.part, Some(Part::W | Part::V))) {
                bench.add("\nNothing else was to be done. Any picture the card lost is named above.\n");
                exit.write(bench.finish());
                return;
            }
            (extra.warming, extra.current) = (false, 0);
        }
        if extra.current == 0 {
            let camera = extra.camera.as_deref().unwrap_or("none");
            if let Some(costs) = extra.costs {
                if extra.rounds.is_empty() {
                    let (wide, high) = costs.size;
                    bench.add(&format!("\ncamera {camera}, everything on, {wide} x {high}. What each part costs:\n"));
                }
            } else {
                let text =
                    format!("\ncamera {camera} again, in Medium. Each line changes one thing against the first:\n");
                bench.add(&text);
            }
        }
        if extra.costs.is_some_and(|costs| costs.done(&extra.rounds, bench.running)) {
            bench.add(&table(extra));
            exit.write(bench.finish());
            return;
        }
        if let Some(why) = (extra.costs.is_none() && bench.running > LONGEST_RUN).then_some("to keep this short") {
            leave_out_the_rest(extra, bench, why);
        }
        if extra.current >= extra.changes.len() {
            exit.write(bench.finish());
        }
        if let Some(costs) = extra.costs
            && let Some(again) = &mut again
        {
            if costs.begins_a_round(&extra.rounds) {
                // The last line without a change belongs to the round before, at another moment.
                (again.now, extra.current) = (true, 0);
            }
            // A wave aboard is over in seconds, so with `--from` each of these lines sees the same ones.
            again.now |= costs.part == Some(Part::I) && again.from > 0.0;
        }
        extra.go(Step::Switch);
        return;
    }
    if hidden {
        if bench.watch.hide(frame) {
            println!("The window can't be seen. Bring it to the front: this line will be measured again.");
        }
        if bench.watch.hidden > LONGEST_HIDDEN {
            leave_out_the_rest(extra, bench, "because the window stayed hidden");
        }
        return;
    }
    let size = (window.physical_width(), window.physical_height());
    let resized = std::mem::replace(&mut extra.size, size) != size;
    let was_hidden = bench.watch.show();
    // A new size is what the first step waits for.
    if was_hidden || (resized && extra.step != Step::Settle) {
        gpu.measure(false);
        extra.restarts += 1;
        if extra.restarts > MOST_RESTARTS {
            end(extra, bench, GAVE_UP);
        } else {
            extra.go(Step::Settle);
        }
        return;
    }
    // The first picture after a change took as long as playing the scene from its beginning, if that was asked for.
    if extra.step != Step::Settle || extra.pictures > 0 {
        extra.elapsed += frame;
    }
    extra.pictures += 1;
    match extra.step {
        Step::Next | Step::Switch => {}
        Step::Settle => {
            extra.calm += frame;
            let broken = problems.list();
            let unprepared = !broken.is_empty() || extra.pictures < FEWEST_BEFORE;
            if frame > HITCH || resized || unprepared {
                extra.calm = 0.0;
            }
            extra.steady = extra.calm >= if extra.warming { WARM } else { SETTLE };
            let longest = match extra.costs {
                _ if unprepared => LONGEST_SHADERS,
                Some(_) if extra.warming => WARM * 4.0,
                Some(_) => COSTS_LONGEST_SETTLE,
                None => LONGEST_SETTLE,
            };
            if !extra.steady && extra.elapsed < longest {
                return;
            }
            if extra.warming {
                let (times, faults) = gpu.take();
                gpu.measure(false);
                if let Some(line) = first_pictures(extra.changes[extra.current].name, &times, &faults) {
                    bench.add(&line);
                }
                if !broken.is_empty() {
                    refuse(&mut bench.refused, &broken);
                    bench.add(&format!("  {}: its shaders weren't ready\n", extra.changes[extra.current].name));
                    if extra.current == 0 {
                        // Everything is compared with this one.
                        bench.add("\nNOTHING MEASURED.\n");
                        _ = bench.finish();
                        exit.write(AppExit::error());
                        return;
                    }
                }
                extra.current += 1;
                extra.go(Step::Next);
            } else if broken.is_empty() {
                extra.go(Step::Frames);
            } else {
                not_ready(extra, bench, &broken);
            }
        }
        Step::Frames => {
            extra.frames.push(frame * 1000.0);
            extra.main.push(main.whole);
            extra.stages.push(main.parts);
            extra.render.push(render.milliseconds());
            extra.render_stages.push(render.parts());
            if extra.elapsed < if extra.costs.is_some() { COSTS_FRAMES_SECONDS } else { FRAMES_SECONDS } {
                return;
            }
            let moving = |(thing, shown): &(&Thing, &Visibility)| {
                matches!(thing, Thing::Character(_)) && **shown != Visibility::Hidden
            };
            if extra.costs.is_some_and(|costs| costs.part == Some(Part::Far)) {
                let name = |thing: &Thing| match thing {
                    Thing::Object(name) | Thing::Character(name) => name.clone(),
                };
                let seen: HashSet<_> = people.iter().filter(moving).map(|(thing, _)| name(thing)).collect();
                // Near and far, each of them all and those who are seen.
                let mut men = [[0; 2]; 2];
                for man in &now.0.characters {
                    let [all, shown] =
                        &mut men[far(Vec3::ZERO, (man.value.position - eye.position).as_vec3()) as usize];
                    (*all, *shown) = (*all + 1, *shown + seen.contains(&man.name) as usize);
                }
                let ([[near, near_seen], [far, far_seen]], still) = (men, still.iter().count());
                bench.add(&format!(
                    "  men within 15 m: {near}, {near_seen} seen; farther: {far}, {far_seen} seen, {still} stand still\n"
                ));
            }
            extra.main.sort_by(f32::total_cmp);
            extra.mains.push((extra.current, share(&extra.main, 0.5), people.iter().filter(moving).count()));
            let stages = middle_of_each(&std::mem::take(&mut extra.stages));
            extra.mains_parts.push((extra.current, stages));
            let stages = middle_of_each(&std::mem::take(&mut extra.render_stages));
            extra.renders_parts.push((extra.current, stages));
            extra.render.sort_by(f32::total_cmp);
            extra.renders.push((extra.current, share(&extra.render, 0.5)));
            if gpu.supported() {
                gpu.measure(true);
                extra.go(Step::Card);
            } else {
                finish(extra, bench, None, false, &problems.list());
            }
        }
        Step::Card => {
            let seconds = if extra.costs.is_some() { COSTS_CARD_SECONDS } else { CARD_SECONDS };
            let enough = extra.elapsed >= seconds && gpu.count() >= FEWEST_PICTURES;
            if !enough && extra.elapsed < LONGEST_PARTS {
                return;
            }
            let mut between = gpu.between();
            if !between.is_empty() {
                between.sort_by(f32::total_cmp);
                extra.between.push((extra.current, share(&between, 0.5)));
            }
            let (times, faults) = gpu.take();
            gpu.measure(false);
            let memory = memory(&device);
            let card = middles(&times);
            extra.health.push(Health {
                change: extra.current,
                timed: times.len(),
                faults,
                memory,
                parts: card.map(|(parts, _)| parts),
                scene: now.0.time,
                wet_places: wet.count(),
                aboard: loose.as_ref().map_or(0.0, |loose| loose.0.values().fold(0.0, |all, held| all + held.volume)),
                pieces: trails.3.pieces(),
            });
            finish(extra, bench, card, true, &problems.list());
        }
    }
}

/// The middle of each column.
fn middle_of_each<const N: usize>(pictures: &[[f32; N]]) -> [f32; N] {
    std::array::from_fn(|column| {
        let mut times: Vec<_> = pictures.iter().map(|times| times[column]).collect();
        times.sort_by(f32::total_cmp);
        share(&times, 0.5)
    })
}

/// What the card did when something was drawn for the first time, if that was slow or lost.
fn first_pictures(what: &str, times: &Times, faults: &Faults) -> Option<String> {
    let whole = |parts: &[f32; PARTS.len()]| parts.iter().sum::<f32>();
    let slowest = times.iter().max_by(|a, b| whole(a).total_cmp(&whole(b)));
    let mut line = String::new();
    if let Some(parts) = slowest.filter(|parts| whole(parts) > SLOW) {
        let each: Vec<_> = PARTS.iter().zip(parts).map(|(part, time)| format!("{part} {time:.0}")).collect();
        line = format!("  {what}: its slowest picture took the card {:.0} ms ({})\n", whole(parts), each.join(", "));
    }
    if faults.missing.iter().any(|&lost| lost > 0) || faults.impossible > 0 {
        let (marks, odd) = (faults.missing.map(|lost| lost.to_string()).join("/"), faults.impossible);
        line += &format!("  {what}: pictures the card lost, by mark: {marks}, with impossible times: {odd}\n");
    }
    (!line.is_empty()).then_some(line)
}

type Card = Option<([f32; PARTS.len()], f32)>;

/// Asks for the shaders again, because one can also be missing later.
fn finish(extra: &mut Extra, bench: &mut Bench, card: Card, timer: bool, broken: &[String]) {
    if !broken.is_empty() {
        return not_ready(extra, bench, broken);
    }
    if extra.costs.is_some() {
        extra.frames.sort_by(f32::total_cmp);
        let measured = (share(&extra.frames, 0.5), card.map(|(_, whole)| whole));
        if let Some((parts, _)) = card {
            extra.parts.push((extra.current, parts));
        }
        let line = remember(extra, Some(measured));
        return next_cost(extra, bench, &line);
    }
    let line = describe(extra, card, timer, bench.rate);
    end(extra, bench, &line);
}

fn not_ready(extra: &mut Extra, bench: &mut Bench, broken: &[String]) {
    eprintln!("{}", broken.join("\n"));
    refuse(&mut bench.refused, broken);
    end(extra, bench, "NOT MEASURED, its shaders weren't ready");
}

/// Writes the line of the current change and goes on to the next.
fn end(extra: &mut Extra, bench: &mut Bench, line: &str) {
    if extra.costs.is_some() {
        let line = format!("  {}: {line}\n", extra.changes[extra.current].name);
        remember(extra, None);
        return next_cost(extra, bench, &line);
    }
    bench.add(&format!("  {}: {line}\n", extra.changes[extra.current].name));
    extra.current += 1;
    extra.go(Step::Next);
}

/// Everything, then without one thing, then everything again: so a machine that gets slower or faster meanwhile does so on
/// both sides of each change.
fn next_cost(extra: &mut Extra, bench: &mut Bench, line: &str) {
    bench.add(line);
    let changes = extra.rounds.iter().filter(|(change, _)| *change > 0).count();
    let after_a_change = extra.rounds.last().is_some_and(|(change, _)| *change > 0);
    extra.current = if after_a_change { 0 } else { changes % (extra.changes.len() - 1) + 1 };
    extra.go(Step::Next);
}

/// Keeps a time, or that there is none. Returns what can be said by now.
fn remember(extra: &mut Extra, measured: Option<(f32, Option<f32>)>) -> String {
    extra.rounds.push((extra.current, measured));
    if measured.is_some() {
        extra.sizes.push((extra.current, extra.size));
    }
    match (extra.rounds.len(), measured) {
        (1, Some((frame, card))) => {
            let card = card.map_or(String::new(), |card| format!(", graphics card {card:.2} ms"));
            format!("  everything: frame {frame:.1} ms{card}\n")
        }
        _ => match differences(&extra.rounds).last() {
            Some((change, cost)) if extra.current == 0 => {
                format!("  {}: {}\n", extra.changes[*change].name, say(*cost))
            }
            _ => String::new(),
        },
    }
}

/// How much quicker each change was than what was measured right before and after it: frame and card.
type Cost = (f32, Option<f32>);

fn differences(rounds: &[(usize, Option<Cost>)]) -> Vec<(usize, Cost)> {
    let of = |three: &[(usize, Option<Cost>)]| {
        let [(0, Some(before)), (change, Some(there)), (0, Some(after))] = three else { return None };
        let card = |cost: &Cost| cost.1;
        let card = card(before).zip(card(after)).zip(card(there)).map(|((a, b), there)| (a + b) / 2.0 - there);
        Some((*change, ((before.0 + after.0) / 2.0 - there.0, card)))
    };
    rounds.windows(3).filter_map(of).collect()
}

fn say((frame, card): Cost) -> String {
    match card {
        Some(card) => format!("{card:.2} ms of the graphics card, {frame:.1} ms of the frame"),
        None => format!("{frame:.1} ms of the frame"),
    }
}

/// The middle of all rounds, and how far they were apart.
fn table(extra: &Extra) -> String {
    let differences = differences(&extra.rounds);
    let whole: Vec<Cost> =
        extra.rounds.iter().filter(|(change, _)| *change == 0).filter_map(|(_, cost)| *cost).collect();
    let mut text = format!(
        "\nIn the middle of {} rounds (lowest to highest):\n",
        differences.len().div_ceil(extra.changes.len() - 1)
    );
    for (i, change) in extra.changes.iter().enumerate() {
        let costs: Vec<Cost> = match i {
            0 => whole.clone(),
            _ => differences.iter().filter(|(change, _)| *change == i).map(|(_, cost)| *cost).collect(),
        };
        let mut frames: Vec<f32> = costs.iter().map(|cost| cost.0).collect();
        let mut cards: Vec<f32> = costs.iter().filter_map(|cost| cost.1).collect();
        if frames.is_empty() {
            writeln!(text, "  {}: NOT MEASURED", change.name).unwrap();
            continue;
        }
        frames.sort_by(f32::total_cmp);
        cards.sort_by(f32::total_cmp);
        write!(text, "  {}: ", change.name).unwrap();
        for (what, times) in [("graphics card", &cards), ("frame", &frames)] {
            if let (Some(least), Some(most)) = (times.first(), times.last()) {
                write!(text, "{what} {:.2} ms ({least:.2} to {most:.2})  ", share(times, 0.5)).unwrap();
            }
        }
        text.truncate(text.trim_end().len());
        if extra.health.iter().any(|line| line.change == i && line.timed == 0) {
            text += "  NOT VALID, the card gave no times at least once";
        }
        if !fitted(extra, i) {
            write!(text, "  WRONG SIZE: {}", real_size(extra, i)).unwrap();
        }
        text += "\n";
    }
    if let [first, .., last] = &whole[..] {
        let say = |(frame, card): &Cost| match card {
            Some(card) => format!("{card:.2} ms of the graphics card, {frame:.1} ms of the frame"),
            None => format!("{frame:.1} ms of the frame"),
        };
        writeln!(text, "\nEverything, first: {}. Last: {}. If they differ, it got warm.", say(first), say(last))
            .unwrap();
    }
    if extra.costs.is_some_and(|costs| costs.part.is_some()) {
        text += &itself(extra);
    }
    text
}

/// Whether a line was always drawn at the size it asks for.
fn fitted(extra: &Extra, change: usize) -> bool {
    extra.sizes.iter().all(|(of, size)| *of != change || *size == extra.changes[change].size)
}

/// The size a line was drawn at, or all of them, and a mark if that isn't what it asks for.
fn real_size(extra: &Extra, change: usize) -> String {
    let mut sizes: Vec<_> = extra.sizes.iter().filter(|(of, _)| *of == change).map(|(_, size)| *size).collect();
    sizes.sort();
    sizes.dedup();
    if sizes.is_empty() {
        return "-".into();
    }
    let sizes: Vec<_> = sizes.iter().map(|(wide, high)| format!("{wide} x {high}")).collect();
    let mut text = sizes.join(" and ");
    if !fitted(extra, change) {
        let (wide, high) = extra.changes[change].size;
        write!(text, ", NOT the {wide} x {high} asked for, the window didn't fit").unwrap();
    }
    text
}

/// What each line took itself, not the difference, and how the card spent it.
fn itself(extra: &Extra) -> String {
    let middle = |mut times: Vec<f32>| {
        times.sort_by(f32::total_cmp);
        (!times.is_empty()).then(|| share(&times, 0.5))
    };
    let mut text = format!(
        "\nThe times themselves, in ms: frame | main thread | render thread, with waiting for the card | graphics card | {} | real size\n",
        PARTS.join(" | ")
    );
    for (i, change) in extra.changes.iter().enumerate() {
        let costs: Vec<Cost> = extra.rounds.iter().filter(|(of, _)| *of == i).filter_map(|(_, cost)| *cost).collect();
        let parts: Vec<_> = extra.parts.iter().filter(|(of, _)| *of == i).map(|(_, parts)| *parts).collect();
        let mut times = vec![
            middle(costs.iter().map(|cost| cost.0).collect()),
            middle(extra.mains.iter().filter(|(of, ..)| *of == i).map(|(_, main, _)| *main).collect()),
            middle(extra.renders.iter().filter(|(of, _)| *of == i).map(|(_, render)| *render).collect()),
            middle(costs.iter().filter_map(|cost| cost.1).collect()),
        ];
        times.extend((0..PARTS.len()).map(|part| middle(parts.iter().map(|parts| parts[part]).collect())));
        let times: Vec<_> = times.iter().map(|time| time.map_or("-".into(), |time| format!("{time:.2}"))).collect();
        write!(text, "  {}: {} | {}", change.name, times.join(" | "), real_size(extra, i)).unwrap();
        let moving = extra.mains.iter().filter(|(of, ..)| *of == i).map(|(.., moving)| *moving).max();
        writeln!(text, " | {} men move", moving.unwrap_or(0)).unwrap();
    }
    text += &main_thread(extra);
    text += &render_thread(extra);
    write!(
        text,
        "\nEach line in the order measured, with the card's times ({}), how far the scene was, and whether the card did its work:\n",
        PARTS.join(" | ")
    )
    .unwrap();
    for Health { change, timed, faults, memory, parts, scene, wet_places, aboard, pieces } in &extra.health {
        let verdict = if *timed == 0 { "NOT VALID, the card gave no times. " } else { "" };
        let name = extra.changes[*change].name;
        let parts = parts.map(|parts| parts.map(|time| format!("{time:.2}")).join(" | ")).unwrap_or_default();
        write!(text, "  {name}: {verdict}{parts}; {scene:.0} s, {wet_places} wet places, {aboard:.2} m³ on deck; ")
            .unwrap();
        if *pieces > 0 {
            write!(text, "{pieces} loose pieces of water; ").unwrap();
        }
        writeln!(text, "{timed} pictures timed ({faults}), {memory}").unwrap();
    }
    if let Some(Health { memory, .. }) = extra.health.last() {
        text += &memory.largest;
    }
    text
}

/// What the main thread did in each line, a column a line.
fn main_thread(extra: &Extra) -> String {
    let mut text = "\nWhat the main thread did, in ms, for each line above in its order:\n".to_string();
    for (part, name) in STAGES.iter().chain(&JOBS).enumerate() {
        if part == STAGES.len() {
            text += "  within these, partly side by side in several threads:\n";
        }
        text += &columns(extra, name, extra.mains_parts.iter().map(|(of, parts)| (*of, parts[part])));
    }
    text
}

/// The same for the render thread, and whether the card had to wait for it.
fn render_thread(extra: &Extra) -> String {
    let mut text = "\nWhat the render thread did, in ms, in the same order:\n".to_string();
    for (part, name) in RENDER_STAGES.iter().enumerate() {
        text += &columns(extra, name, extra.renders_parts.iter().map(|(of, parts)| (*of, parts[part])));
    }
    let name = "the card between two pictures (copying one to the window, or waiting for work)";
    text + &columns(extra, name, extra.between.iter().copied())
}

/// One row: the middle of the `times` of each line, which come with the line's number.
fn columns(extra: &Extra, name: &str, times: impl Iterator<Item = (usize, f32)> + Clone) -> String {
    let of = |line: usize| {
        let mut times: Vec<f32> = times.clone().filter(|(of, _)| *of == line).map(|(_, time)| time).collect();
        times.sort_by(f32::total_cmp);
        if times.is_empty() { "-".into() } else { format!("{:.2}", share(&times, 0.5)) }
    };
    let times: Vec<String> = (0..extra.changes.len()).map(of).collect();
    format!("  {name}: {}\n", times.join(" | "))
}

fn leave_out_the_rest(extra: &mut Extra, bench: &mut Bench, why: &str) {
    while extra.current < extra.changes.len() {
        end(extra, bench, &format!("SKIPPED, {why}"));
    }
}

/// `card` is the time of each part and of the whole.
fn describe(extra: &mut Extra, card: Card, timer: bool, rate: Option<f32>) -> String {
    extra.frames.sort_by(f32::total_cmp);
    let frame = share(&extra.frames, 0.5);
    let whole = card.map(|(_, whole)| whole);
    let mut text = format!("frame {frame:.1} ms");
    if let Some((first, _)) = extra.first {
        write!(text, " ({:+.1})", frame - first).unwrap();
    }
    if let Some((parts, whole)) = card {
        write!(text, ", graphics card {whole:.2} ms").unwrap();
        if let Some((_, Some(first))) = extra.first {
            write!(text, " ({:+.2})", whole - first).unwrap();
        }
        let parts: Vec<_> = parts.iter().map(|part| format!("{part:.2}")).collect();
        write!(text, ", its parts {}", parts.join(" ")).unwrap();
    } else if timer {
        text += ", graphics card NOT MEASURED";
    }
    let (wide, high) = extra.size;
    if extra.size != extra.changes[extra.current].size {
        write!(text, ". Really {wide} x {high}, the window didn't fit").unwrap();
    }
    if !extra.steady {
        text += ". Never got steady";
    }
    if let Some(rate) = rate.filter(|&rate| held_back(frame, rate)) {
        write!(text, ". Maybe held back by the screen's {rate:.0} Hz").unwrap();
    }
    if extra.current == 0 {
        extra.first = Some((frame, whole));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra() -> Extra {
        Extra { frames: vec![9.0, 10.0, 90.0], ..Extra::new(&["water", "deck"], Kind::Plain) }
    }

    #[test]
    fn each_line_is_compared_with_the_first() {
        let mut extra = extra();
        let first = describe(&mut extra, Some(([1.0; PARTS.len()], 5.0)), true, None);
        assert_eq!(first, "frame 10.0 ms, graphics card 5.00 ms, its parts 1.00 1.00 1.00 1.00 1.00");
        (extra.current, extra.frames, extra.size) = (1, vec![30.0], (2560, 1500));
        let second = describe(&mut extra, Some(([2.0; PARTS.len()], 10.0)), true, None);
        let parts = "2.00 2.00 2.00 2.00 2.00";
        let line = format!("frame 30.0 ms (+20.0), graphics card 10.00 ms (+5.00), its parts {parts}");
        assert_eq!(second, format!("{line}. Really 2560 x 1500, the window didn't fit"));
    }

    #[test]
    fn a_first_line_without_times_leaves_nothing_to_compare_with() {
        let mut extra = extra();
        extra.current = 2;
        assert_eq!(describe(&mut extra, None, false, None), "frame 10.0 ms");
        assert_eq!(describe(&mut extra, None, true, Some(100.0)).matches("NOT MEASURED").count(), 1);
    }

    #[test]
    fn a_window_that_did_not_fit_is_marked_at_each_line() {
        let mut extra = extra();
        let asked = extra.changes[0].size;
        extra.size = asked;
        remember(&mut extra, Some((10.0, None)));
        assert_eq!(real_size(&extra, 0), format!("{} x {}", asked.0, asked.1));
        assert!(!table(&extra).contains("WRONG SIZE"));
        extra.size = (asked.0, asked.1 - 88);
        remember(&mut extra, Some((10.0, None)));
        assert!(real_size(&extra, 0).contains("NOT the"));
        assert!(table(&extra).contains("WRONG SIZE"));
        assert!(itself(&extra).contains("NOT the"));
        assert_eq!(real_size(&extra, 1), "-");
    }

    #[test]
    fn a_cost_is_what_is_missing_beside_its_neighbours() {
        let mut extra = Extra::costs(&["deck"], Costs { size: (1280, 720), minutes: 1.0, only: "", part: None });
        for (current, frame) in [(0, 50.0), (1, 40.0), (0, 54.0), (2, 53.0), (0, 58.0)] {
            extra.current = current;
            remember(&mut extra, Some((frame, Some(frame - 10.0))));
        }
        assert_eq!(differences(&extra.rounds), [(1, (12.0, Some(12.0))), (2, (3.0, Some(3.0)))]);
        let text = table(&extra);
        assert!(text.contains("everything: graphics card 44.00 ms (40.00 to 48.00)  frame 54.00 ms"), "{text}");
        assert!(text.contains("sea: graphics card 12.00 ms (12.00 to 12.00)"), "{text}");
        assert!(text.contains("corner shading: NOT MEASURED"), "{text}");
    }

    #[test]
    fn a_cost_without_a_neighbour_is_left_out() {
        let time = Some((10.0, None));
        assert!(differences(&[(0, time), (1, time), (0, None), (2, time), (0, time)]).is_empty());
    }

    #[test]
    fn costs_take_whole_rounds_until_the_time_is_over() {
        let costs = Costs { size: (1280, 720), minutes: 2.0, only: "", part: None };
        let round: Vec<_> =
            (1..changes(Kind::Costs(costs)).len()).flat_map(|i| [(0, None::<Cost>), (i, None)]).collect();
        let whole: Vec<_> = round.iter().copied().chain([(0, None)]).collect();
        assert!(!costs.done(&whole[..0], 500.0) && !costs.done(&whole, 60.0), "there is time for another");
        assert!(costs.done(&whole, 121.0) && !costs.done(&round, 121.0), "the last one needs its neighbour");
    }

    #[test]
    fn every_round_begins_at_the_same_moment_with_everything() {
        let begins = |part, rounds: &[usize]| {
            let costs = Costs { size: (1280, 720), minutes: 9.0, only: "", part: Some(part) };
            costs.begins_a_round(&rounds.iter().map(|&change| (change, ())).collect::<Vec<_>>())
        };
        let round = |part| {
            let count = Costs { size: (1280, 720), minutes: 9.0, only: "", part: Some(part) }.count();
            std::iter::once(0).chain((1..=count).flat_map(|i| [i, 0])).collect::<Vec<_>>()
        };
        let whole = round(Part::K);
        assert!(begins(Part::K, &[]) && begins(Part::K, &whole));
        assert!(!begins(Part::K, &[0]) && !begins(Part::K, &whole[..3]));
        assert!(!begins(Part::K, &[&whole[..], &[0]].concat()), "only once");
        assert!(begins(Part::U, &[]) && !begins(Part::U, &round(Part::U)), "what grows needs the whole time");
        let time = |ms| Some((ms, None));
        let two = [(0, time(9.0)), (1, time(5.0)), (0, time(9.0)), (0, time(4.0)), (1, time(3.0)), (0, time(4.0))];
        assert_eq!(differences(&two), [(1, (4.0, None)), (1, (1.0, None))], "not across two rounds");
    }

    #[test]
    fn a_few_lines_can_be_picked() {
        let picked = |only| Costs { size: (1280, 720), minutes: 1.0, only, part: None };
        let names: Vec<_> = changes(Kind::Costs(picked("glow, mirror"))).iter().map(|change| change.name).collect();
        assert_eq!(names, ["everything", "mirror", "what wet things mirror", "glow"]);
        assert_eq!(picked("no such thing").count(), 0);
        assert!(picked("").count() > 10);
    }

    #[test]
    fn every_change_changes_one_thing() {
        for changes in [
            Kind::Plain,
            Kind::Surfaces,
            Kind::People,
            Kind::Costs(Costs { size: (2560, 1440), minutes: 5.0, only: "", part: None }),
        ]
        .map(changes)
        {
            let (first, rest) = (&changes[0], &changes[1..]);
            for change in rest.iter().filter(|change| change.name != "like the first again") {
                let Without {
                    shadows,
                    occlusion,
                    smoothing,
                    glow,
                    sky_light,
                    haze,
                    rain,
                    rain_veil,
                    rain_drops,
                    rain_rings,
                    wet_mirror,
                    one_mirror_ray,
                    dry_corners,
                    sparing_haze,
                    beams,
                    fog,
                    cloud_shadows,
                    moving_sky,
                    lamps,
                    finish,
                } = change.without;
                let switches = [
                    shadows,
                    occlusion,
                    smoothing,
                    glow,
                    sky_light,
                    change.sea_keeps_pixels,
                    change.surface_noise != first.surface_noise,
                    haze,
                    rain,
                    rain_veil,
                    rain_drops,
                    rain_rings,
                    wet_mirror,
                    one_mirror_ray,
                    dry_corners,
                    sparing_haze,
                    beams,
                    fog,
                    cloud_shadows,
                    moving_sky,
                    lamps,
                    finish,
                    change.people.is_some(),
                    change.without_coarsest != first.without_coarsest,
                    change.share != first.share,
                    change.shaded_at_once,
                    change.mirror != first.mirror,
                    change.without_sea,
                    change.loose != first.loose,
                    change.without_splashes,
                    change.whole_cards,
                    change.smoke != first.smoke,
                    change.sea != first.sea,
                    change.ships.is_some(),
                    change.without_ropes,
                    !change.limits.is_empty(),
                    change.without_maps != 0,
                    change.unshadowed.is_some(),
                    change.map_size.is_some(),
                    change.lamp_map_size.is_some(),
                    change.one_shadow_sample,
                    change.less_in_shadows != first.less_in_shadows,
                    change.skip_empty_pass != first.skip_empty_pass,
                    change.join != first.join,
                    change.fewer_corner_samples,
                    change.without_overlay.is_some(),
                    change.without_sky,
                    change.without_tones,
                    change.overhead != first.overhead,
                    change.last_steps != first.last_steps,
                    change.places != first.places,
                    change.triangles != first.triangles,
                    change.grouping != first.grouping,
                    change.coarser_men != first.coarser_men,
                    change.half_glow,
                    change.without_rooms,
                    change.room_work != first.room_work,
                    change.lamp_shadows_longer,
                    change.larger_boxes != first.larger_boxes,
                    change.only_named.is_some(),
                ];
                let changed = switches.iter().filter(|on| **on).count() + (change.size != first.size) as usize;
                assert_eq!(changed, 1, "{}", change.name);
            }
        }
    }
}
