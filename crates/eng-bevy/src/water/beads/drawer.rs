//! The buffers, pictures and passes on the card.

use super::{
    Moment,
    handfuls::{HANDFUL, MOST},
    level::{SQUARE, squares},
};
use crate::water::liquid::{buffer, bytes};
use bevy::math::{IVec3, Mat4, UVec3, Vec3, proj};
use eng_ocean::pieces::{Kind, Piece, Tank};
use half::{f16, slice::HalfFloatSliceExt};
use wgpu::*;

const COLORS: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// Bytes of a bead that is kept, and of one that is drawn.
const EACH: u64 = 32;
/// Of a piece, see `move.wgsl`.
const PIECE: u64 = 64;
const NEAR: f32 = 0.05;
/// Of a square of lying water, see `level.wgsl`.
const CORNERS: u32 = 3 * 3 * 6;
/// Of the small cells that beads tell where they are. The shader has the same along one side.
const SMALL_CELLS: u64 = 64 * 64 * 64;

macro_rules! code {
    ($file:literal) => {
        concat!(include_str!("look.wgsl"), include_str!($file))
    };
}

/// Cells and what in them is wall.
pub struct Room {
    pub cells: UVec3,
    pub cell: f32,
    pub solid: Vec<bool>,
}

impl Room {
    pub fn of(tank: &Tank) -> Self {
        let cells = UVec3::from_array(tank.cells().count.map(|count| count as u32));
        let solid = (0..tank.cells().len()).map(|cell| tank.kind(cell) == Kind::Wall).collect();
        Self { cells, cell: tank.settings().cell, solid }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub at: Vec3,
    /// The picture's height in radians.
    pub lens: f32,
}

/// How loose water behaves.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    pub draws_together: f32,
    pub stirs: f32,
    /// As the box feels it, m/s.
    pub wind: Vec3,
    /// Beads go with the stretch and spin of their piece and let go of it, instead of all going at its one speed.
    pub rides: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { draws_together: 0.15, stirs: 0.5, wind: Vec3::ZERO, rides: true }
    }
}

/// What spares the card work. Each can be left out, to time what it brings.
#[derive(Clone, Copy, Debug)]
pub struct Spares {
    /// Solid plates hide what is behind them.
    pub plates: bool,
    /// Water that lies is one surface and gets no beads.
    pub level: bool,
    /// How many pixels wide one of the picture is that the beads are drawn to.
    pub coarse: u32,
}

impl Default for Spares {
    fn default() -> Self {
        Self { plates: true, level: true, coarse: 2 }
    }
}

/// A pass over a whole picture.
struct Filter {
    pipeline: RenderPipeline,
    group: BindGroup,
    to: Vec<TextureView>,
}

pub struct Drawer {
    size: UVec3,
    pub tuning: Tuning,
    spares: Spares,
    cells: UVec3,
    cell: f32,
    solid: Vec<bool>,
    /// Of steps.
    step: u32,
    seconds: f32,
    beads: u32,
    eye: Buffer,
    rules: Buffer,
    pieces: Buffer,
    handfuls: Buffer,
    flow: Texture,
    level: Texture,
    small_cells: Buffer,
    /// Tell the small cells, then move.
    moves: [(ComputePipeline, BindGroup); 2],
    wood: RenderPipeline,
    wood_group: BindGroup,
    boxes: Buffer,
    corners: u32,
    scene: [TextureView; 2],
    smaller: Filter,
    front: TextureView,
    /// Of water that lies.
    squares: Buffer,
    lying: u32,
    /// First the lying water, then the beads: as plates, then softly.
    plates: [(RenderPipeline, BindGroup); 2],
    soft: [(RenderPipeline, BindGroup); 2],
    sums: [TextureView; 2],
    evens: Vec<Filter>,
    color: Filter,
    drops: (RenderPipeline, BindGroup),
    #[cfg(test)]
    pub picture: Texture,
}

fn floats16(numbers: &[f32]) -> Vec<u8> {
    let mut out = vec![f16::ZERO; numbers.len()];
    out.convert_from_f32_slice(numbers);
    out.iter().flat_map(|number| number.to_ne_bytes()).collect()
}

/// Metres to the nearest wall from the middle of each cell, below zero inside one.
fn distances(room: &Room) -> Vec<f32> {
    let cells = room.cells.as_ivec3();
    let solid = |at: IVec3| {
        let inside = at.cmpge(IVec3::ZERO).all() && at.cmplt(cells).all();
        !inside || room.solid[(at.x + cells.x * (at.y + cells.y * at.z)) as usize]
    };
    let around: Vec<IVec3> = (0..125).map(|i| IVec3::new(i % 5, i / 5 % 5, i / 25) - 2).collect();
    let far = |by: &IVec3| (by.as_vec3().abs() - 0.5).max(Vec3::ZERO).length();
    let mut out = Vec::with_capacity(room.solid.len());
    for z in 0..cells.z {
        for y in 0..cells.y {
            for x in 0..cells.x {
                let at = IVec3::new(x, y, z);
                let here = solid(at);
                let other = around.iter().filter(|by| solid(at + **by) != here).map(far).fold(2.0, f32::min);
                out.push(if here { -other } else { other } * room.cell);
            }
        }
    }
    out
}

const ADD: BlendComponent =
    BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
const ADDS: Option<BlendState> = Some(BlendState { color: ADD, alpha: ADD });

struct Maker<'a> {
    device: &'a Device,
}

impl Maker<'_> {
    fn module(&self, label: &str, code: &str) -> ShaderModule {
        self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some(label),
            source: ShaderSource::Wgsl(code.into()),
        })
    }

    fn texture(&self, format: TextureFormat, size: UVec3, usage: TextureUsages) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: Some("beads"),
            size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
            mip_level_count: 1,
            sample_count: 1,
            dimension: if size.z > 1 { TextureDimension::D3 } else { TextureDimension::D2 },
            format,
            usage: usage | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    fn target(&self, format: TextureFormat, size: UVec3) -> TextureView {
        self.texture(format, size, TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())
    }

    fn group(&self, layout: &BindGroupLayout, resources: Vec<(u32, BindingResource)>) -> BindGroup {
        let entries: Vec<_> =
            resources.into_iter().map(|(binding, resource)| BindGroupEntry { binding, resource }).collect();
        self.device.create_bind_group(&BindGroupDescriptor { label: Some("beads"), layout, entries: &entries })
    }

    fn pipeline(
        &self,
        module: &ShaderModule,
        [vertex, fragment]: [Option<&str>; 2],
        buffers: &[Option<VertexBufferLayout>],
        targets: &[Option<ColorTargetState>],
        depth: Option<(CompareFunction, bool)>,
        topology: PrimitiveTopology,
    ) -> RenderPipeline {
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: fragment.or(vertex),
            layout: None,
            vertex: VertexState { module, entry_point: vertex, compilation_options: Default::default(), buffers },
            primitive: PrimitiveState { topology, ..Default::default() },
            depth_stencil: depth.map(|(compare, write)| DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: fragment.map(|name| FragmentState {
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// `resources` are numbered from 1 if there is an eye, which is number 0.
    fn filter(
        &self,
        module: &ShaderModule,
        fragment: &str,
        eye: Option<&Buffer>,
        resources: &[&TextureView],
        to: Vec<(TextureView, TextureFormat)>,
    ) -> Filter {
        let deep = to[0].1 == DEPTH;
        let targets: Vec<_> = if deep { vec![] } else { to.iter().map(|(_, format)| Some((*format).into())).collect() };
        let depth = deep.then_some((CompareFunction::Greater, true));
        let topology = PrimitiveTopology::TriangleList;
        let pipeline = self.pipeline(module, [Some("all_of_it"), Some(fragment)], &[], &targets, depth, topology);
        let views = (1..).zip(resources).map(|(i, view)| (i, BindingResource::TextureView(view)));
        let all = eye.map(|eye| (0, eye.as_entire_binding())).into_iter().chain(views).collect();
        let group = self.group(&pipeline.get_bind_group_layout(0), all);
        Filter { pipeline, group, to: to.into_iter().map(|(view, _)| view).collect() }
    }
}

fn onto(view: &TextureView, clear: Option<Color>) -> Option<RenderPassColorAttachment<'_>> {
    // On this kind of card it is quicker to say that nothing old is needed.
    let load = clear.map_or(LoadOp::Clear(Color::TRANSPARENT), LoadOp::Clear);
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations { load, store: StoreOp::Store },
    })
}

impl Filter {
    fn draw(&self, pass: &mut RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn run(&self, encoder: &mut CommandEncoder) {
        let colors: Vec<_> = self.to.iter().map(|view| onto(view, None)).collect();
        self.draw(&mut encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("a whole picture"),
            color_attachments: &colors,
            ..Default::default()
        }));
    }
}

impl Drawer {
    /// `slots` is above every piece's slot, `most` the most beads ever. `boxes` are corners: place and normal.
    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    pub fn new(
        device: &Device,
        queue: &Queue,
        room: &Room,
        slots: u32,
        most: u32,
        boxes: &[f32],
        size: (u32, u32),
        spares: Spares,
    ) -> Self {
        let make = Maker { device };
        let size = UVec3::new(size.0, size.1, 1);
        let small = UVec3::new(size.x.div_ceil(spares.coarse), size.y.div_ceil(spares.coarse), 1);
        let empty = |label, bytes: u64, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        let written = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let eye = empty("eye", 160, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let rules = empty("rules", 64, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let pieces = empty("pieces", slots as u64 * PIECE, written);
        // Every piece may keep four beads however little room there is.
        let most = most.max(slots * HANDFUL) + most / 20;
        let handfuls = empty("handfuls", (most / HANDFUL) as u64 * 4, written);
        let beads = empty("beads", (slots * MOST) as u64 * EACH, BufferUsages::STORAGE);
        let drawn = empty("drawn beads", most as u64 * EACH, BufferUsages::STORAGE);

        let [half4, half1] = [TextureFormat::Rgba16Float, TextureFormat::R16Float];
        let [flow, level] = [(); 2].map(|()| make.texture(half4, room.cells, TextureUsages::COPY_DST));
        let walls = make.texture(half1, room.cells, TextureUsages::COPY_DST);
        fill(queue, &walls, &floats16(&distances(room)));
        let smoothly = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let module = make.module("move beads", code!("move.wgsl"));
        let views = [&flow, &level, &walls].map(|texture| texture.create_view(&Default::default()));
        let small_cells = empty("small cells", SMALL_CELLS * 4, BufferUsages::STORAGE | BufferUsages::COPY_DST);
        let moves =
            [("gather", &[0, 1, 2, 3, 9][..]), ("move_beads", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9])].map(|(name, uses)| {
                let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some(name),
                    layout: None,
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                });
                let resource = |i: u32| match i {
                    0..5 => [&rules, &pieces, &handfuls, &beads, &drawn][i as usize].as_entire_binding(),
                    5..8 => BindingResource::TextureView(&views[i as usize - 5]),
                    8 => BindingResource::Sampler(&smoothly),
                    _ => small_cells.as_entire_binding(),
                };
                let all = uses.iter().map(|i| (*i, resource(*i))).collect();
                let group = make.group(&pipeline.get_bind_group_layout(0), all);
                (pipeline, group)
            });

        let attributes = [0, 1].map(|i| VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: i * 12,
            shader_location: i as u32,
        });
        let corner =
            VertexBufferLayout { array_stride: 24, step_mode: VertexStepMode::Vertex, attributes: &attributes };
        let wood = make.pipeline(
            &make.module("wood", code!("scene.wgsl")),
            [Some("corner"), Some("wood")],
            &[Some(corner)],
            &[Some(half4.into())],
            Some((CompareFunction::Greater, true)),
            PrimitiveTopology::TriangleList,
        );
        let wood_group = make.group(&wood.get_bind_group_layout(0), vec![(0, eye.as_entire_binding())]);
        let scene = [make.target(half4, size), make.target(DEPTH, size)];

        let skin = make.module("skin", code!("skin.wgsl"));
        let front = make.target(DEPTH, small);
        let smaller = make.filter(&skin, "scene_smaller", Some(&eye), &[&scene[1]], vec![(front.clone(), DEPTH)]);

        let (list, strip) = (PrimitiveTopology::TriangleList, PrimitiveTopology::TriangleStrip);
        let squares = empty("lying water", (room.cells.x * room.cells.z * 2) as u64 * SQUARE, written);
        let parts = [("lying", code!("level.wgsl"), &squares, list), ("beads", code!("beads.wgsl"), &drawn, strip)];
        let hides = if spares.plates { CompareFunction::GreaterEqual } else { CompareFunction::Always };
        let adds =
            [(); 2].map(|()| Some(ColorTargetState { format: half4, blend: ADDS, write_mask: ColorWrites::ALL }));
        let [mut plates, mut soft] = [vec![], vec![]];
        for (name, code, buffer, topology) in parts {
            let module = make.module(name, code);
            let mut all = vec![(0, eye.as_entire_binding()), (1, buffer.as_entire_binding())];
            // The card's own depth test, no colors and no work for a pixel: so it hides quickest.
            let depth = Some((CompareFunction::Greater, true));
            let plate = make.pipeline(&module, [Some("plate"), None], &[], &[], depth, topology);
            plates.push((plate.clone(), make.group(&plate.get_bind_group_layout(0), all.clone())));
            all.push((2, BindingResource::TextureView(&front)));
            let names = [Some("corner"), Some("close_behind")];
            let close = make.pipeline(&module, names, &[], &adds, Some((hides, false)), topology);
            soft.push((close.clone(), make.group(&close.get_bind_group_layout(0), all)));
        }
        let sums = [(); 2].map(|()| make.target(half4, small));

        let far = [(); 2].map(|()| make.target(TextureFormat::R32Float, small));
        let [a, b] = far.each_ref().map(|view| (view.clone(), TextureFormat::R32Float));
        let shapes = [(); 2].map(|()| make.target(half4, small));
        let even = |name: &str, source: &TextureView, to| {
            make.filter(&skin, name, Some(&eye), &[source, &sums[0], &sums[1]], vec![to])
        };
        let evens = vec![
            make.filter(&skin, "join", Some(&eye), &[&front, &sums[0]], vec![a.clone()]),
            even("even_across", &far[0], b),
            even("even_down", &far[1], a),
            make.filter(
                &skin,
                "shape",
                Some(&eye),
                &[&far[0], &sums[0], &sums[1]],
                shapes.each_ref().map(|view| (view.clone(), half4)).to_vec(),
            ),
        ];
        let picture = make.texture(COLORS, size, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
        let color = make.filter(
            &make.module("color", code!("color.wgsl")),
            "color",
            Some(&eye),
            &[&scene[0], &scene[1], &far[0], &shapes[0], &shapes[1]],
            vec![(picture.create_view(&Default::default()), COLORS)],
        );
        let module = make.module("drops", code!("drops.wgsl"));
        let over = ColorTargetState {
            format: COLORS,
            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: ColorWrites::ALL,
        };
        let drops = make.pipeline(&module, [Some("corner"), Some("drop")], &[], &[Some(over)], None, strip);
        let all = vec![
            (0, eye.as_entire_binding()),
            (1, drawn.as_entire_binding()),
            (2, BindingResource::TextureView(&scene[1])),
            (4, BindingResource::TextureView(&scene[0])),
            (3, BindingResource::TextureView(&far[0])),
        ];
        let drops_group = make.group(&drops.get_bind_group_layout(0), all);
        let two = |all: Vec<_>| all.try_into().expect("two were made");
        Self {
            size,
            tuning: Tuning::default(),
            spares,
            cells: room.cells,
            cell: room.cell,
            solid: room.solid.to_vec(),
            step: 1,
            seconds: 0.0,
            beads: 0,
            eye,
            rules,
            pieces,
            handfuls,
            flow,
            level,
            small_cells,
            moves,
            wood,
            wood_group,
            boxes: buffer(device, "boxes", BufferUsages::VERTEX, &bytes(boxes.iter().copied())),
            corners: boxes.len() as u32 / 6,
            scene,
            smaller,
            front,
            squares,
            lying: 0,
            plates: two(plates),
            soft: two(soft),
            sums,
            evens,
            color,
            drops: (drops, drops_group),
            #[cfg(test)]
            picture,
        }
    }

    pub fn look(&self, queue: &Queue, view: View) {
        let ahead = (view.at - view.eye).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let up = right.cross(ahead);
        let to_eye =
            Mat4::from_cols(right.extend(0.0), up.extend(0.0), -ahead.extend(0.0), view.eye.extend(1.0)).inverse();
        let wide = self.size.x as f32 / self.size.y as f32;
        let high = (view.lens / 2.0).tan();
        // A pixel of the smaller picture, at a distance of 1.
        let coarse = self.spares.coarse as f32;
        let pixel = 2.0 * coarse * high / self.size.y as f32;
        let mut numbers = (proj::perspective_infinite_reverse(view.lens, wide, NEAR) * to_eye).to_cols_array().to_vec();
        let sun = Vec3::new(0.4, 0.7, -0.5).normalize();
        let rest = [
            right.extend(high * wide),
            up.extend(high),
            ahead.extend(NEAR),
            view.eye.extend(coarse),
            sun.extend(pixel),
        ];
        numbers.extend(rest.iter().flat_map(|v| v.to_array()));
        queue.write_buffer(&self.eye, 0, &bytes(numbers));
    }

    /// The next step of the water. Every piece in `moment` needs an entry in `handfuls` to be seen.
    pub fn take(&mut self, queue: &Queue, moment: &Moment, handfuls: &[u32]) {
        self.step += 1;
        self.beads = handfuls.len() as u32 * HANDFUL;
        let mut rules: Vec<u8> =
            self.cells.extend(self.beads).to_array().into_iter().flat_map(u32::to_ne_bytes).collect();
        rules.extend(bytes([moment.pull.x, moment.pull.y, moment.pull.z, moment.seconds, self.cell]));
        rules.extend(self.step.to_ne_bytes());
        let Tuning { draws_together, stirs, wind, rides } = self.tuning;
        rules.extend(bytes([draws_together, stirs, wind.x, wind.y, wind.z, if rides { 1.0 } else { 0.0 }]));
        queue.write_buffer(&self.rules, 0, &rules);
        let packed: Vec<u8> = handfuls.iter().flat_map(|handful| handful.to_ne_bytes()).collect();
        assert!(packed.len() as u64 <= self.handfuls.size(), "more beads than there is room for");
        queue.write_buffer(&self.handfuls, 0, &packed);
        self.seconds += moment.seconds;
        queue.write_buffer(&self.eye, 144, &bytes([self.seconds, 0.0, 0.0, 0.0]));
        self.lying = 0;
        if self.spares.level {
            let data = squares(moment, self.cells, self.cell, &self.solid);
            let room = (self.squares.size() / SQUARE) as usize;
            self.lying = (data.len() / SQUARE as usize).min(room) as u32;
            queue.write_buffer(&self.squares, 0, &data[..self.lying as usize * SQUARE as usize]);
        }
        queue.write_buffer(&self.pieces, 0, &self.packed(&moment.pieces));
        let flow = moment.waters.iter().map(|water| (water.speed * water.full).extend(water.full).to_array());
        let flow: Vec<f32> = flow.flatten().collect();
        fill(queue, &self.flow, &floats16(&flow));
        fill(queue, &self.level, &floats16(self.levels(moment).as_flattened()));
    }

    fn packed(&self, pieces: &[Piece]) -> Vec<u8> {
        let slots = pieces.iter().map(|piece| piece.slot as usize + 1).max().unwrap_or(0);
        assert!(slots as u64 * PIECE <= self.pieces.size(), "more pieces than slots");
        let mut out = vec![0; slots * PIECE as usize];
        for piece in pieces {
            let part = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u32;
            let holds = piece.amount.min(0xffff) | part(piece.air) << 16 | part(piece.rests) << 24;
            let [p, v] = [piece.place, piece.speed].map(|v| v.to_array().map(f32::to_bits));
            let words = [p[0], p[1], p[2], piece.id, v[0], v[1], v[2], holds];
            let to = &mut out[piece.slot as usize * PIECE as usize..][..PIECE as usize];
            to[..32].copy_from_slice(&words.map(u32::to_ne_bytes).concat());
            for (to, part) in to[32..].chunks_exact_mut(2).zip(piece.stretch.iter().flat_map(Vec3::to_array)) {
                to.copy_from_slice(&f16::from_f32(part.clamp(-20.0, 20.0)).to_ne_bytes());
            }
        }
        out
    }

    /// For each cell the height of the water that lies in its column, from the cell's middle, and how deep it is, both
    /// times how much that counts beside its neighbours, then that, then how firmly the cell rests.
    fn levels(&self, moment: &Moment) -> Vec<[f32; 4]> {
        let [nx, ny, nz] = self.cells.to_array().map(|n| n as usize);
        let mut out = vec![[0.0; 4]; self.solid.len()];
        let waters = &moment.waters;
        for z in 0..nz {
            for x in 0..nx {
                let at = |y: usize| x + nx * (y + ny * z);
                let mut y = 0;
                while y < ny {
                    if self.solid[at(y)] {
                        y += 1;
                        continue;
                    }
                    let floor = y;
                    let roof = (y..ny).find(|y| self.solid[at(*y)]).unwrap_or(ny);
                    let deep: f32 =
                        (floor..roof).map(|y| waters[at(y)].full).take_while(|full| *full > 0.01).sum::<f32>()
                            * self.cell;
                    let counts = if deep > 0.0 { waters[at(floor)].rests + 0.02 } else { 0.01 };
                    for y in floor..roof {
                        let top = floor as f32 * self.cell + deep - (y as f32 + 0.5) * self.cell;
                        out[at(y)] = [top * counts, deep * counts, counts, waters[at(y)].rests];
                    }
                    y = roof;
                }
            }
        }
        out
    }

    pub fn move_beads(&self, encoder: &mut CommandEncoder) {
        encoder.clear_buffer(&self.small_cells, 0, None);
        let mut pass =
            encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("move beads"), ..Default::default() });
        for (pipeline, group) in &self.moves {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(self.beads.div_ceil(64), 1, 1);
        }
    }

    /// What stands around the water. Not a part of its cost.
    pub fn draw_scene(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("wood"),
            color_attachments: &[onto(&self.scene[0], None)],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.scene[1],
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.wood);
        pass.set_bind_group(0, &self.wood_group, &[]);
        pass.set_vertex_buffer(0, self.boxes.slice(..));
        pass.draw(0..self.corners, 0..1);
    }

    fn draw_all(&self, pass: &mut RenderPass, parts: &[(RenderPipeline, BindGroup); 2], corners: u32) {
        for ((pipeline, group), (corners, count)) in parts.iter().zip([(CORNERS, self.lying), (corners, self.beads)]) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..corners, 0..count);
        }
    }

    fn front(&self, depth_ops: Option<Operations<f32>>) -> Option<RenderPassDepthStencilAttachment<'_>> {
        Some(RenderPassDepthStencilAttachment { view: &self.front, depth_ops, stencil_ops: None })
    }

    /// How near the water is, roughly.
    pub fn draw_plates(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("plates"),
            depth_stencil_attachment: self.front(Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store })),
            ..Default::default()
        });
        // The scene last: a shader that writes depth keeps this kind of card from hiding early.
        self.draw_all(&mut pass, &self.plates, 6);
        self.smaller.draw(&mut pass);
    }

    /// All close behind that, added up.
    pub fn draw_softly(&self, encoder: &mut CommandEncoder) {
        let [one, two] = &self.sums;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("close behind the front"),
            color_attachments: &[onto(one, None), onto(two, None)],
            depth_stencil_attachment: self.front(None),
            ..Default::default()
        });
        self.draw_all(&mut pass, &self.soft, 4);
    }

    pub fn even_out(&self, encoder: &mut CommandEncoder) {
        self.evens.iter().for_each(|filter| filter.run(encoder));
    }

    pub fn color(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("colors"),
            color_attachments: &[onto(&self.color.to[0], None)],
            ..Default::default()
        });
        self.color.draw(&mut pass);
        pass.set_pipeline(&self.drops.0);
        pass.set_bind_group(0, &self.drops.1, &[]);
        pass.draw(0..4, 0..self.beads);
    }
}

fn fill(queue: &Queue, texture: &Texture, data: &[u8]) {
    let size = texture.size();
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(data.len() as u32 / size.height / size.depth_or_array_layers),
        rows_per_image: Some(size.height),
    };
    queue.write_texture(texture.as_image_copy(), data, layout, size);
}
