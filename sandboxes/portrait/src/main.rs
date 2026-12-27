//! One man, posed, in one light, from fixed cameras, to PNG. No window, no simulation.
//! Everything is an argument or an order, so before and after pictures differ only in what changed.

mod guard;
mod light;
mod man;
mod orders;

use bevy::{
    animation::RepeatAnimation,
    anti_alias::{
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    app::ScheduleRunnerPlugin,
    camera::{RenderTarget, ShadowLodOrigin},
    core_pipeline::tonemapping::Tonemapping,
    ecs::system::SystemParam,
    gltf::Gltf,
    mesh::morph::MorphWeights,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::window::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use clap::{Parser, ValueEnum};
use eng_bevy::{
    EnginePlugins, bevy_plugins,
    character::{CharacterDetail, CharacterLook, Gaze, Looks},
    models::{Model, SceneStatus},
    scene::{Eye, SceneCamera, SceneSet},
    shaders::{ShaderProblems, WatchShaders},
    stats::LastStats,
};
use light::Rig;
use orders::{Order, Samples};
use std::{
    collections::VecDeque,
    io::BufRead,
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant},
};

/// Pictures of one man in one light.
#[derive(Parser, Resource, Clone)]
struct Args {
    /// A man made by tools/characters (.glb), or one the cooker made of him (.model.ron).
    man: PathBuf,
    /// Which of his detail levels to draw, 0 being the finest.
    #[arg(long, default_value_t = 0)]
    level: usize,
    /// Draw him as this one of the men who share his model: any number from 1. 0 is as his file has him.
    #[arg(long, default_value_t = 0)]
    like: u32,
    #[arg(long, value_enum, default_value = "noon")]
    light: Rig,
    /// Cameras, separated by commas: full, side, rear, bust, face, profile, eyes, hair, collar, cuff, hand, hem,
    /// or `degrees@metres`, such as -46@2.
    #[arg(long, default_value = "full,bust,face")]
    views: String,
    /// A clip in the man's file.
    #[arg(long)]
    clip: Option<String>,
    /// Second of the clip to show.
    #[arg(long, default_value_t = 0.0)]
    at: f32,
    /// Face shapes, such as smile=0.6. May be repeated.
    #[arg(long)]
    shape: Vec<String>,
    /// Where his eyes look: degrees to his left and up, such as -20,3.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    look: Vec<f32>,
    /// Surface values, such as pores=0. May be repeated. A wrong name lists them all.
    #[arg(long)]
    set: Vec<String>,
    /// Effects to turn off, separated by commas: the same names as for `--set`.
    #[arg(long, value_delimiter = ',')]
    off: Vec<String>,
    /// How his skin, eyes, hair and cloth are drawn: high, low, or Bevy's plain material to compare with.
    #[arg(long, value_enum, default_value = "high")]
    detail: Detail,
    #[arg(long, default_value = "out/portrait")]
    out: PathBuf,
    #[arg(long, default_value_t = 720)]
    width: u32,
    #[arg(long, default_value_t = 960)]
    height: u32,
    /// How edges are smoothed.
    #[arg(long, value_enum, default_value = "game")]
    samples: Samples,
    /// Small pictures (360 x 480), for a first look.
    #[arg(long)]
    quick: bool,
    /// Frames to time after each picture.
    #[arg(long, default_value_t = 0)]
    time: u32,
    /// Then keep him loaded and read more orders from standard input. See the README.
    #[arg(long)]
    live: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Detail {
    High,
    Low,
    Plain,
}

impl Args {
    /// The command line as orders.
    fn orders(&self) -> Result<Vec<Order>, String> {
        let mut text = vec![format!("views {}", self.views)];
        text.extend(self.clip.iter().map(|clip| format!("pose {clip} {}", self.at)));
        text.extend(self.shape.iter().map(|pair| format!("shape {pair}")));
        if let [left, up] = self.look[..] {
            text.push(format!("look {left} {up}"));
        }
        text.extend(self.set.iter().map(|pair| format!("set {pair}")));
        text.extend(self.off.iter().map(|name| format!("set {name}=0")));
        text.push(format!("time {}; shoot", self.time));
        let mut all = Vec::new();
        for part in text {
            all.extend(orders::read(&part)?);
        }
        all.insert(all.len() - 1, Order::Light(self.light));
        Ok(all)
    }
}

/// Camera: degrees round him from the front towards his left, what it looks at, distance, opening in degrees.
/// Heights are for a man of 1.75 m. `-46@2` looks at his head from 46 degrees to his right, 2 m away, with the
/// game's opening of 50 degrees; `-46@2@24` with 24, and `-46@2@24@1.3` at the height of his chest.
fn view(name: &str) -> Option<(f32, Vec3, f32, f32)> {
    Some(match name {
        "full" => (18., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "side" => (90., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "rear" => (200., Vec3::new(0.02, 0.88, 0.), 5.4, 21.),
        "bust" => (20., Vec3::new(0.02, 1.46, 0.), 2.1, 21.),
        "face" => (12., Vec3::new(0.05, 1.615, 0.), 1.15, 19.),
        "profile" => (82., Vec3::new(0.05, 1.615, 0.), 1.15, 19.),
        "eyes" => (8., Vec3::new(0.12, 1.635, 0.), 0.55, 15.),
        "hair" => (55., Vec3::new(0.03, 1.68, 0.), 0.9, 18.),
        "collar" => (28., Vec3::new(0.08, 1.45, -0.04), 0.75, 20.),
        "cuff" => (60., Vec3::new(0.05, 1.2, -0.36), 0.75, 20.),
        "hand" => (75., Vec3::new(0.08, 0.86, -0.28), 1.1, 24.),
        "hem" => (40., Vec3::new(0.04, 0.10, -0.18), 0.8, 20.),
        _ => {
            let numbers: Vec<f32> = name.split('@').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            let (&[round, distance], opening) = (numbers.get(..2)?, numbers.get(2).copied().unwrap_or(50.)) else {
                return None;
            };
            (round, Vec3::new(0.05, numbers.get(3).copied().unwrap_or(1.62), 0.), distance, opening)
        }
    })
}

/// Frames drawn before a picture: after a new light, whose sky takes a few to arrive, and otherwise.
const SETTLE_LIGHT: u32 = 6;
const SETTLE: u32 = 3;
/// TAA needs time to average.
const SETTLE_TAA: u32 = 32;
const LONGEST_LOAD: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Loading,
    /// Nothing to draw: read orders.
    Idle,
    Settle(u32),
    Saving,
    /// Frames still to time, and how many there were.
    Timing(u32, u32),
}

#[derive(Resource)]
struct Studio {
    target: Handle<Image>,
    man: Handle<Gltf>,
    him: Entity,
    todo: VecDeque<Order>,
    /// More orders, one line each.
    live: Option<Mutex<Receiver<String>>>,
    step: Step,
    light: Rig,
    samples: Samples,
    new_light: bool,
    views: Vec<String>,
    /// Still to take, with their file names.
    pictures: VecDeque<(String, PathBuf)>,
    time: u32,
    spin: f32,
    since: Instant,
    frame: Instant,
}

fn main() -> AppExit {
    let mut args = Args::parse();
    if args.quick {
        (args.width, args.height) = (360, 480);
    }
    let todo = match args.orders() {
        Ok(todo) => todo,
        Err(problem) => {
            eprintln!("{problem}");
            return AppExit::error();
        }
    };
    let man = match man::find(&args.man, args.level, &args.out) {
        Ok(man) => man,
        Err(problem) => {
            eprintln!("{problem}");
            return AppExit::error();
        }
    };
    if let Err(error) = std::fs::create_dir_all(&args.out) {
        eprintln!("{}: {error}", args.out.display());
        return AppExit::error();
    }
    let detail = match args.detail {
        Detail::High => CharacterDetail::High,
        Detail::Low => CharacterDetail::Low,
        Detail::Plain => CharacterDetail::Plain,
    };
    let studio = Studio {
        target: Handle::default(),
        man: Handle::default(),
        him: Entity::PLACEHOLDER,
        todo: todo.into(),
        live: args.live.then(|| Mutex::new(listen())),
        step: Step::Loading,
        light: args.light,
        samples: args.samples,
        new_light: false,
        views: Vec::new(),
        pictures: VecDeque::new(),
        time: 0,
        spin: 0.0,
        since: Instant::now(),
        frame: Instant::now(),
    };
    App::new()
        .add_plugins((
            bevy_plugins()
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
            EnginePlugins,
            WatchShaders,
        ))
        .insert_resource(detail)
        .insert_resource(args)
        .insert_resource(man)
        .insert_resource(studio)
        .add_systems(Startup, setup)
        .add_systems(Update, direct.before(SceneSet::Camera))
        .run()
}

fn listen() -> Receiver<String> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    receive
}

fn setup(
    mut commands: Commands,
    args: Res<Args>,
    man: Res<man::Man>,
    server: Res<AssetServer>,
    mut studio: ResMut<Studio>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut image = Image::new_target_texture(args.width, args.height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    studio.target = images.add(image);
    studio.man = server.load(man.file.clone());
    studio.him = commands
        .spawn((
            Model::load_person(&server, &man.file, man.lods.clone()),
            Transform::from_rotation(Quat::from_rotation_y(man.turn)),
        ))
        .id();
    if args.like > 0 {
        commands.entity(studio.him).insert(Looks::new(args.like));
    }
    println!("seconds: start-up {:.1}", lap(&mut studio.since));
}

/// The camera, the lamps and the floor, all made again when the light changes.
#[derive(Component)]
struct Set;

#[derive(SystemParam)]
struct Stage<'w, 's> {
    commands: Commands<'w, 's>,
    old: Query<'w, 's, Entity, With<Set>>,
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    eye: ResMut<'w, Eye>,
    places: Query<'w, 's, &'static mut Transform, With<Model>>,
}

impl Stage<'_, '_> {
    fn build(&mut self, rig: Rig, samples: Samples, target: &Handle<Image>) {
        for old in &self.old {
            self.commands.entity(old).despawn();
        }
        let camera = self
            .commands
            .spawn((
                Set,
                SceneCamera,
                ShadowLodOrigin,
                Camera3d::default(),
                Tonemapping::TonyMcMapface,
                RenderTarget::Image(target.clone().into()),
            ))
            .id();
        let mut camera_now = self.commands.entity(camera);
        let corners =
            ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High, ..default() };
        match samples {
            Samples::Game => camera_now.insert((Msaa::Off, Smaa { preset: SmaaPreset::Ultra }, corners)),
            Samples::Taa => camera_now.insert((Msaa::Off, TemporalAntiAliasing::default(), corners)),
            Samples::Four => camera_now.insert(Msaa::Sample4),
        };
        let lamp = light::spawn(rig, &mut self.commands, &mut self.images, camera);
        if let Some(lamp) = lamp {
            self.commands.entity(lamp).insert(Set);
        }
        if rig != Rig::Flat {
            self.commands.spawn((
                Set,
                Mesh3d(self.meshes.add(Plane3d::default().mesh().size(6., 6.))),
                MeshMaterial3d(self.materials.add(StandardMaterial {
                    base_color: Color::srgb(0.42, 0.36, 0.29),
                    perceptual_roughness: 0.9,
                    ..default()
                })),
            ));
        }
    }

    fn aim(&mut self, name: &str) {
        let (angle, target, distance, opening) = view(name).expect("checked when it was asked for");
        let a = angle.to_radians();
        // His left is -Z.
        let eye = target + distance * Vec3::new(a.cos(), 0.02, -a.sin());
        *self.eye = Eye {
            position: eye.as_dvec3(),
            rotation: Transform::from_translation(eye).looking_at(target, Vec3::Y).rotation.as_dquat(),
            fov_deg: opening.into(),
        };
    }
}

#[derive(SystemParam)]
struct Rigging<'w, 's> {
    commands: Commands<'w, 's>,
    children: Query<'w, 's, &'static Children>,
    players: Query<'w, 's, &'static mut AnimationPlayer>,
    weights: Query<'w, 's, &'static mut MorphWeights>,
    files: Res<'w, Assets<Gltf>>,
    clips: ResMut<'w, Assets<AnimationGraph>>,
}

impl Rigging<'_, '_> {
    fn pose(&mut self, studio: &Studio, name: &str, at: f32) -> Result<(), String> {
        let file = self.files.get(&studio.man).expect("he is loaded");
        let clip = file.named_animations.get(name).ok_or(format!("there is no clip called `{name}` in this man"))?;
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        let graph = self.clips.add(graph);
        for part in self.children.iter_descendants(studio.him) {
            if let Ok(mut player) = self.players.get_mut(part) {
                player.stop_all();
                player.play(node).set_repeat(RepeatAnimation::Never).seek_to(at).pause();
                self.commands.entity(part).insert(AnimationGraphHandle(graph.clone()));
            }
        }
        Ok(())
    }

    /// Each part carries only the shapes that move it.
    fn shape(&mut self, meshes: &Assets<Mesh>, studio: &Studio, name: &str, value: f32) -> Result<(), String> {
        let mut found = false;
        for part in self.children.iter_descendants(studio.him) {
            let Ok(mut weights) = self.weights.get_mut(part) else { continue };
            let names = weights.first_mesh().and_then(|m| meshes.get(m)).and_then(|m| m.morph_target_names());
            if let Some(i) = names.and_then(|names| names.iter().position(|n| n == name)) {
                weights.weights_mut()[i] = value;
                found = true;
            }
        }
        if found { Ok(()) } else { Err(format!("there is no face shape called `{name}` in this man")) }
    }
}

#[allow(clippy::too_many_arguments)]
fn direct(
    args: Res<Args>,
    man: Res<man::Man>,
    mut studio: ResMut<Studio>,
    mut stage: Stage,
    mut rig: Rigging,
    mut look: ResMut<CharacterLook>,
    mut detail: ResMut<CharacterDetail>,
    status: Res<SceneStatus>,
    problems: Res<ShaderProblems>,
    stats: Res<LastStats>,
    mut exit: MessageWriter<AppExit>,
) {
    let studio = &mut *studio;
    if studio.step == Step::Loading {
        match &*status {
            SceneStatus::Ready => {
                println!("seconds: loading {:.1}", lap(&mut studio.since));
                studio.step = Step::Idle;
            }
            SceneStatus::Loading if studio.since.elapsed() < LONGEST_LOAD => return,
            SceneStatus::Loading => return fail(&mut exit, "the man is still loading after 5 minutes"),
            SceneStatus::Failed(problem) => return fail(&mut exit, &format!("the man doesn't load: {problem}")),
        }
    }
    match studio.step {
        Step::Loading | Step::Saving => {}
        Step::Idle => {
            if let Some((view, _)) = studio.pictures.front() {
                stage.aim(view);
                let new_light = std::mem::take(&mut studio.new_light);
                if new_light {
                    stage.build(studio.light, studio.samples, &studio.target);
                }
                studio.step = Step::Settle(match studio.samples {
                    Samples::Taa => SETTLE_TAA,
                    _ if new_light => SETTLE_LIGHT,
                    _ => SETTLE,
                });
                return;
            }
            let Some(order) = next_order(studio) else {
                if studio.live.is_none() {
                    exit.write(AppExit::Success);
                } else {
                    // Waiting for someone to write. No need to redraw him all the time.
                    std::thread::sleep(Duration::from_millis(20));
                    studio.since = Instant::now();
                }
                return;
            };
            let done: Result<(), String> = match order {
                Order::Light(light) => {
                    studio.light = light;
                    studio.new_light = true;
                    Ok(())
                }
                Order::Samples(samples) => {
                    studio.samples = samples;
                    studio.new_light = true;
                    Ok(())
                }
                Order::Views(views) => {
                    studio.views = views;
                    Ok(())
                }
                Order::Pose(clip, at) => rig.pose(studio, &clip, at),
                Order::Look(left, up) => {
                    rig.commands.entity(studio.him).insert(Gaze::Fixed { left, up });
                    Ok(())
                }
                Order::Shape(name, value) => rig.shape(&stage.meshes, studio, &name, value),
                Order::Set(name, value) => {
                    look.set(&name, value);
                    Ok(())
                }
                Order::Detail(_) if args.detail == Detail::Plain => {
                    Err("plain can't change while he is on screen. Start again".into())
                }
                Order::Detail(new) => {
                    *detail = new;
                    Ok(())
                }
                Order::Spin(degrees) => {
                    studio.spin = degrees;
                    Ok(())
                }
                Order::Time(frames) => {
                    studio.time = frames;
                    Ok(())
                }
                Order::Shoot(name) => {
                    let light = format!("{:?}", studio.light).to_lowercase();
                    let name = name.map(|n| n + "_").unwrap_or_default();
                    for view in &studio.views {
                        let file = args.out.join(format!("{name}{light}_{view}.png"));
                        studio.pictures.push_back((view.clone(), file));
                    }
                    Ok(())
                }
                Order::Quit => {
                    exit.write(AppExit::Success);
                    Ok(())
                }
            };
            if let Err(problem) = done {
                complain(studio, &mut exit, &problem);
            }
        }
        Step::Settle(0) => {
            // Bevy only logs a broken shader and leaves the part out.
            let problems = problems.list();
            if !problems.is_empty() {
                return fail(&mut exit, &format!("the pictures can't be trusted:\n{}", problems.join("\n")));
            }
            let (_, file) = studio.pictures.front().cloned().expect("aimed at it");
            studio.step = Step::Saving;
            stage.commands.spawn(Screenshot::image(studio.target.clone())).observe(
                move |captured: On<ScreenshotCaptured>,
                      mut studio: ResMut<Studio>,
                      mut exit: MessageWriter<AppExit>| {
                    let saved = match captured.image.clone().try_into_dynamic() {
                        Ok(image) => image.to_rgb8().save(&file).map_err(|e| e.to_string()),
                        Err(error) => Err(error.to_string()),
                    };
                    if let Err(error) = saved {
                        return fail(&mut exit, &format!("{}: {error}", file.display()));
                    }
                    println!("wrote {}", file.display());
                    // The first frame after a picture still pays for saving it.
                    studio.step = if studio.time > 0 { Step::Timing(studio.time + 1, studio.time) } else { Step::Idle };
                    if studio.time == 0 {
                        finish_picture(&mut studio);
                    }
                },
            );
        }
        Step::Settle(left) => {
            studio.step = Step::Settle(left - 1);
            // The last frame before the picture is the one where he arrives.
            let turn = man.turn + (studio.spin * (left - 1) as f32).to_radians();
            if let Ok(mut place) = stage.places.get_mut(studio.him) {
                place.rotation = Quat::from_rotation_y(turn);
            }
        }
        Step::Timing(0, all) => {
            // Only good for comparing pictures taken on the same machine.
            let each = studio.frame.elapsed().as_secs_f32() * 1000. / all as f32;
            let (view, _) = studio.pictures.front().expect("just taken");
            let cost = stats.get();
            println!(
                "{view}: {each:.1} ms a frame, {} triangles in {} draws, {} more in shadows",
                cost.view.triangles, cost.view.draws, cost.shadows.triangles
            );
            studio.step = Step::Idle;
            finish_picture(studio);
        }
        Step::Timing(left, all) => {
            if left == all {
                studio.frame = Instant::now();
            }
            studio.step = Step::Timing(left - 1, all);
        }
    }
}

fn finish_picture(studio: &mut Studio) {
    studio.pictures.pop_front();
    if studio.pictures.is_empty() {
        println!("seconds: drawing {:.1}", lap(&mut studio.since));
    }
}

/// The next order, or none for now.
fn next_order(studio: &mut Studio) -> Option<Order> {
    if studio.todo.is_empty()
        && let Some(live) = &mut studio.live
    {
        match live.get_mut().expect("nothing panics while holding this").try_recv() {
            Ok(line) => match orders::read(&line) {
                Ok(orders) => studio.todo.extend(orders),
                Err(problem) => println!("not done: {problem}"),
            },
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => studio.live = None,
        }
    }
    studio.todo.pop_front()
}

/// A wrong order ends a single run. A live one goes on, but drops the rest of the line.
fn complain(studio: &mut Studio, exit: &mut MessageWriter<AppExit>, problem: &str) {
    if studio.live.is_some() {
        println!("not done: {problem}");
        studio.todo.clear();
    } else {
        fail(exit, problem);
    }
}

fn fail(exit: &mut MessageWriter<AppExit>, problem: &str) {
    eprintln!("{problem}");
    exit.write(AppExit::error());
}

/// Seconds since `since`, which starts again.
fn lap(since: &mut Instant) -> f32 {
    std::mem::replace(since, Instant::now()).elapsed().as_secs_f32()
}
