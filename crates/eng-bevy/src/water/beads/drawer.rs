//! The buffers, pictures and passes on the card.

use super::{
    Moment, Piece,
    handfuls::{HANDFUL, MOST},
};
use crate::water::liquid::{buffer, bytes};
use bevy::math::{IVec3, Mat4, UVec3, Vec3, proj};
use half::f16;
use wgpu::*;

const COLORS: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// Bytes of a piece, of a bead that is kept, and of one that is drawn.
const EACH: u64 = 32;
const NEAR: f32 = 0.05;
/// Of the small cells that beads tell where they are. The shader has the same along one side.
const SMALL_CELLS: u64 = 64 * 64 * 64;

macro_rules! code {
    ($file:literal) => {
        concat!(include_str!("look.wgsl"), include_str!($file))
    };
}

/// Cells and what in them is wall.
pub struct Room<'a> {
    pub cells: UVec3,
    pub cell: f32,
    pub solid: &'a [bool],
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
}

impl Default for Tuning {
    fn default() -> Self {
        Self { draws_together: 0.7, stirs: 0.5 }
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
    cells: UVec3,
    cell: f32,
    solid: Vec<bool>,
    /// Of steps.
    step: u32,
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
    small_depth: TextureView,
    nearest: RenderPipeline,
    nearest_group: BindGroup,
    front: TextureView,
    behind: RenderPipeline,
    behind_group: BindGroup,
    sums: [TextureView; 2],
    evens: Vec<Filter>,
    color: Filter,
    #[cfg(test)]
    pub picture: Texture,
}

fn floats16(numbers: impl IntoIterator<Item = f32>) -> Vec<u8> {
    numbers.into_iter().flat_map(|number| f16::from_f32(number).to_ne_bytes()).collect()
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

fn blend(operation: BlendOperation) -> Option<BlendState> {
    let part = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation };
    Some(BlendState { color: part, alpha: part })
}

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
        [vertex, fragment]: [&str; 2],
        buffers: &[Option<VertexBufferLayout>],
        targets: &[Option<ColorTargetState>],
        depth: Option<(CompareFunction, bool)>,
        topology: PrimitiveTopology,
    ) -> RenderPipeline {
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(fragment),
            layout: None,
            vertex: VertexState { module, entry_point: Some(vertex), compilation_options: Default::default(), buffers },
            primitive: PrimitiveState { topology, ..Default::default() },
            depth_stencil: depth.map(|(compare, write)| DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module,
                entry_point: Some(fragment),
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
        let depth = deep.then_some((CompareFunction::Always, true));
        let topology = PrimitiveTopology::TriangleList;
        let pipeline = self.pipeline(module, ["all_of_it", fragment], &[], &targets, depth, topology);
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
    fn run(&self, encoder: &mut CommandEncoder) {
        self.run_onto(encoder, false);
    }

    fn run_onto(&self, encoder: &mut CommandEncoder, deep: bool) {
        let colors: Vec<_> = if deep { vec![] } else { self.to.iter().map(|view| onto(view, None)).collect() };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("a whole picture"),
            color_attachments: &colors,
            depth_stencil_attachment: deep.then(|| RenderPassDepthStencilAttachment {
                view: &self.to[0],
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Drawer {
    /// `slots` is above every piece's slot, `most` the most beads ever. `boxes` are corners: place and normal.
    #[allow(clippy::too_many_lines)]
    pub fn new(
        device: &Device,
        queue: &Queue,
        room: &Room,
        slots: u32,
        most: u32,
        boxes: &[f32],
        size: (u32, u32),
    ) -> Self {
        let make = Maker { device };
        let size = UVec3::new(size.0, size.1, 1);
        let small = UVec3::new(size.x.div_ceil(2), size.y.div_ceil(2), 1);
        let empty = |label, bytes: u64, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        let written = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let eye = empty("eye", 144, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let rules = empty("rules", 48, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let pieces = empty("pieces", slots as u64 * EACH, written);
        // Every piece may keep four beads however little room there is.
        let most = most.max(slots * HANDFUL);
        let handfuls = empty("handfuls", (most / HANDFUL) as u64 * 4, written);
        let beads = empty("beads", (slots * MOST) as u64 * EACH, BufferUsages::STORAGE);
        let drawn = empty("drawn beads", most as u64 * EACH, BufferUsages::STORAGE);

        let [half4, half1] = [TextureFormat::Rgba16Float, TextureFormat::R16Float];
        let [flow, level] = [(); 2].map(|()| make.texture(half4, room.cells, TextureUsages::COPY_DST));
        let walls = make.texture(half1, room.cells, TextureUsages::COPY_DST);
        fill(queue, &walls, &floats16(distances(room)));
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
            ["corner", "wood"],
            &[Some(corner)],
            &[Some(half4.into())],
            Some((CompareFunction::Greater, true)),
            PrimitiveTopology::TriangleList,
        );
        let wood_group = make.group(&wood.get_bind_group_layout(0), vec![(0, eye.as_entire_binding())]);
        let scene = [make.target(half4, size), make.target(DEPTH, size)];

        let skin = make.module("skin", code!("skin.wgsl"));
        let small_depth = make.target(DEPTH, small);
        let smaller = make.filter(&skin, "scene_smaller", None, &[&scene[1]], vec![(small_depth.clone(), DEPTH)]);

        let module = make.module("beads", code!("beads.wgsl"));
        let strip = PrimitiveTopology::TriangleStrip;
        let target = |format, how| Some(ColorTargetState { format, blend: blend(how), write_mask: ColorWrites::ALL });
        let hidden = Some((CompareFunction::Greater, false));
        let nearest =
            make.pipeline(&module, ["corner", "nearest"], &[], &[target(half1, BlendOperation::Max)], hidden, strip);
        let buffers = || vec![(0, eye.as_entire_binding()), (1, drawn.as_entire_binding())];
        let nearest_group = make.group(&nearest.get_bind_group_layout(0), buffers());
        let front = make.target(half1, small);
        let adds = [(); 2].map(|()| target(half4, BlendOperation::Add));
        let behind = make.pipeline(&module, ["corner", "close_behind"], &[], &adds, hidden, strip);
        let mut all = buffers();
        all.push((2, BindingResource::TextureView(&front)));
        let behind_group = make.group(&behind.get_bind_group_layout(0), all);
        let sums = [(); 2].map(|()| make.target(half4, small));

        let far = [(); 2].map(|()| make.target(TextureFormat::R32Float, small));
        let [a, b] = far.each_ref().map(|view| (view.clone(), TextureFormat::R32Float));
        let shapes = [(); 2].map(|()| make.target(half4, small));
        let even = |name: &str, source: &TextureView, to| {
            make.filter(&skin, name, Some(&eye), &[source, &sums[0], &sums[1]], vec![to])
        };
        let evens = vec![
            make.filter(&skin, "join", None, &[&front, &sums[0]], vec![a.clone()]),
            even("even_across_1", &far[0], b.clone()),
            even("even_down_1", &far[1], a.clone()),
            even("even_across_2", &far[0], b),
            even("even_down_2", &far[1], a),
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
        Self {
            size,
            tuning: Tuning::default(),
            cells: room.cells,
            cell: room.cell,
            solid: room.solid.to_vec(),
            step: 1,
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
            small_depth,
            nearest,
            nearest_group,
            front,
            behind,
            behind_group,
            sums,
            evens,
            color,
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
        // A pixel of the half-size picture, at a distance of 1.
        let pixel = 4.0 * high / self.size.y as f32;
        let mut numbers = (proj::perspective_infinite_reverse(view.lens, wide, NEAR) * to_eye).to_cols_array().to_vec();
        let sun = Vec3::new(0.4, 0.7, -0.5).normalize();
        let rest =
            [right.extend(high * wide), up.extend(high), ahead.extend(NEAR), view.eye.extend(0.0), sun.extend(pixel)];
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
        rules.extend(bytes([self.tuning.draws_together, self.tuning.stirs]));
        queue.write_buffer(&self.rules, 0, &rules);
        let packed: Vec<u8> = handfuls.iter().flat_map(|handful| handful.to_ne_bytes()).collect();
        queue.write_buffer(&self.handfuls, 0, &packed);
        queue.write_buffer(&self.pieces, 0, &self.packed(&moment.pieces));
        let cells = moment.cells.speed.iter().zip(&moment.cells.full);
        fill(queue, &self.flow, &floats16(cells.flat_map(|(speed, full)| (*speed * *full).extend(*full).to_array())));
        fill(queue, &self.level, &floats16(self.levels(moment).into_iter().flatten()));
    }

    fn packed(&self, pieces: &[Piece]) -> Vec<u8> {
        let slots = pieces.iter().map(|piece| piece.slot as usize + 1).max().unwrap_or(0);
        assert!(slots as u64 * EACH <= self.pieces.size(), "more pieces than slots");
        let mut out = vec![0; slots * EACH as usize];
        for piece in pieces {
            let part = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u32;
            let holds = piece.millilitres.min(0xffff) | part(piece.air) << 16 | part(piece.dense) << 24;
            let [p, v] = [piece.place, piece.speed].map(|v| v.to_array().map(f32::to_bits));
            let words = [p[0], p[1], p[2], piece.name, v[0], v[1], v[2], holds];
            let to = &mut out[piece.slot as usize * EACH as usize..][..EACH as usize];
            to.copy_from_slice(&words.map(u32::to_ne_bytes).concat());
        }
        out
    }

    /// For each cell the height of the water that lies in its column, from the cell's middle, and how deep it is, both
    /// times how much that counts beside its neighbours, then that, then how firmly the cell rests.
    fn levels(&self, moment: &Moment) -> Vec<[f32; 4]> {
        let [nx, ny, nz] = self.cells.to_array().map(|n| n as usize);
        let mut out = vec![[0.0; 4]; self.solid.len()];
        let (full, rests) = (&moment.cells.full, &moment.cells.rests);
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
                        (floor..roof).map(|y| full[at(y)]).take_while(|full| *full > 0.01).sum::<f32>() * self.cell;
                    let counts = if deep > 0.0 { rests[at(floor)] + 0.02 } else { 0.01 };
                    for y in floor..roof {
                        let top = floor as f32 * self.cell + deep - (y as f32 + 0.5) * self.cell;
                        out[at(y)] = [top * counts, deep * counts, counts, rests[at(y)]];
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

    pub fn draw_beads(&self, encoder: &mut CommandEncoder) {
        self.smaller.run_onto(encoder, true);
        let [one, two] = &self.sums;
        let nearest = [onto(&self.front, None)];
        let behind = [onto(one, None), onto(two, None)];
        for (colors, pipeline, group) in
            [(&nearest[..], &self.nearest, &self.nearest_group), (&behind[..], &self.behind, &self.behind_group)]
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("beads"),
                color_attachments: colors,
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.small_depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..4, 0..self.beads);
        }
    }

    pub fn even_out(&self, encoder: &mut CommandEncoder) {
        self.evens.iter().for_each(|filter| filter.run(encoder));
    }

    pub fn color(&self, encoder: &mut CommandEncoder) {
        self.color.run(encoder);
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
