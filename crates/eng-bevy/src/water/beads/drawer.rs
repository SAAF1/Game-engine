//! The buffers, pictures and passes on the card.

use super::card::bytes;
use super::{
    Moment,
    field::{Field, Part, Room},
    handfuls::{Asks, HANDFUL, MOST, handfuls},
    hidden::Hidden,
    level::{SQUARE, squares},
    sheets::{Patch, Sheets},
};
use bevy::math::{IVec3, Mat4, UVec2, UVec3, Vec3, Vec4Swizzles};
use eng_ocean::pieces::Piece;
use half::{f16, slice::HalfFloatSliceExt};
use wgpu::*;

/// Of the pictures it draws to, that somebody else makes: of the scene made smaller and of the water's shape, and how
/// far away the water is.
pub const HALF: TextureFormat = TextureFormat::Rgba16Float;
pub const FAR: TextureFormat = TextureFormat::R32Float;
pub const TILES: TextureFormat = TextureFormat::R8Unorm;
pub(super) const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// Pixels of the smaller picture along the side of a tile, as in `look.wgsl`.
const TILE: u32 = 16;
/// Bytes of a bead that is kept, and of one that is drawn.
const EACH: u64 = 32;
/// Of a piece, see `move.wgsl`.
const PIECE: u64 = 64;
/// Of a square of lying water, see `level.wgsl`.
const CORNERS: u32 = 3 * 3 * 6;
/// Of the small cells that beads tell where they are. The shader has the same along one side.
const SMALL_CELLS: u64 = 64 * 64 * 64;

macro_rules! code {
    ($file:literal) => {
        concat!(include_str!("look.wgsl"), include_str!($file))
    };
}

/// Where the picture is seen from. The box is the space of the pieces, whose zero is the low corner of the cells.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// With an infinite far end and the depth reversed, as Bevy has it.
    pub clip_from_view: Mat4,
    /// Only turned and moved.
    pub box_from_view: Mat4,
    /// Toward the brightest light, in the box.
    pub sun: Vec3,
    /// What the picture has for a 1 in the light of the sky.
    pub light: f32,
}

/// What stands around the water, and where its own pictures go.
#[derive(Clone, PartialEq)]
pub struct Around {
    /// Pixels of `color` and `depth`.
    pub size: UVec2,
    pub color: TextureView,
    pub depth: TextureView,
    /// A cube, how bright the sky makes what is white and faces that way.
    pub sky: TextureView,
    /// The next three have the size that [`Spares::small`] says. `color` made smaller, [`HALF`].
    pub copy: TextureView,
    /// Metres to the water along the way the eye looks, 0 without any, [`FAR`].
    pub far: TextureView,
    /// See `Shape` in `skin.wgsl`, [`HALF`].
    pub shapes: [TextureView; 2],
    /// Which tiles of the picture have water, [`Spares::tiles`] of them, [`TILES`].
    pub tiles: TextureView,
    /// See `open.rs`.
    pub opens: TextureView,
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
    /// Where there is much of it, falling water keeps together.
    pub keeps: bool,
    /// See [`super::field::Field::only_at_rest`].
    pub rests: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { draws_together: 0.15, stirs: 0.5, wind: Vec3::ZERO, rides: true, keeps: true, rests: true }
    }
}

/// What spares the card work. Each can be left out, to time what it brings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spares {
    /// Tiles of the picture without water are left out when the skin is worked out.
    pub wet: bool,
    /// How many pixels wide one of the picture is that the beads are drawn to.
    pub coarse: u32,
    /// Where the water is smooth already it isn't evened out.
    pub smooth: bool,
}

impl Spares {
    pub fn small(&self, size: UVec2) -> UVec2 {
        UVec2::new(size.x.div_ceil(self.coarse), size.y.div_ceil(self.coarse))
    }

    pub fn tiles(&self, size: UVec2) -> UVec2 {
        let UVec2 { x, y } = self.small(size);
        UVec2::new(x.div_ceil(TILE), y.div_ceil(TILE))
    }
}

impl Default for Spares {
    fn default() -> Self {
        Self { wet: true, coarse: 2, smooth: true }
    }
}

/// Passes over whole pictures. Those from `join` on leave out tiles without water.
struct Filters {
    tell: RenderPipeline,
    smaller: RenderPipeline,
    copy: RenderPipeline,
    join: RenderPipeline,
    across: RenderPipeline,
    down: RenderPipeline,
    shape: RenderPipeline,
}

/// Pictures that are only needed on the way.
struct Drafts {
    size: UVec2,
    /// How far away the nearest is, plates and scene.
    front: TextureView,
    sums: [TextureView; 2],
    far: TextureView,
}

struct Groups {
    tell: BindGroup,
    smaller: BindGroup,
    copy: BindGroup,
    soft: [BindGroup; 2],
    join: BindGroup,
    across: BindGroup,
    down: BindGroup,
    shape: BindGroup,
    drops: BindGroup,
}

pub struct Drawer {
    pub tuning: Tuning,
    pub spares: Spares,
    field: Field,
    hidden: Hidden,
    sheets: Sheets,
    /// Of steps.
    step: u32,
    seconds: f32,
    /// Pieces that there is room for.
    slots: u32,
    beads: u32,
    pub(super) eye: Buffer,
    rules: Buffer,
    pieces: Buffer,
    handfuls: Buffer,
    drawn: Buffer,
    flow: Texture,
    level: Texture,
    small_cells: Buffer,
    /// Tell the small cells, then move.
    moves: [(ComputePipeline, BindGroup); 2],
    /// Of water that lies.
    squares: Buffer,
    lying: u32,
    /// First the lying water, then the beads: as plates, then softly.
    plates: [(RenderPipeline, BindGroup); 2],
    soft: [RenderPipeline; 2],
    filters: Filters,
    drops: RenderPipeline,
    smoothly: Sampler,
    drafts: Option<Drafts>,
    around: Option<(Around, Groups)>,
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

pub(super) struct Maker<'a> {
    pub device: &'a Device,
}

impl Maker<'_> {
    pub fn module(&self, label: &str, code: &str) -> ShaderModule {
        self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some(label),
            source: ShaderSource::Wgsl(code.into()),
        })
    }

    pub fn texture(&self, format: TextureFormat, size: UVec3, usage: TextureUsages) -> Texture {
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

    pub fn target(&self, format: TextureFormat, size: UVec2) -> TextureView {
        self.texture(format, size.extend(1), TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())
    }

    pub fn group(&self, layout: &BindGroupLayout, resources: Vec<(u32, BindingResource)>) -> BindGroup {
        let entries: Vec<_> =
            resources.into_iter().map(|(binding, resource)| BindGroupEntry { binding, resource }).collect();
        self.device.create_bind_group(&BindGroupDescriptor { label: Some("beads"), layout, entries: &entries })
    }

    pub fn pipeline(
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

    /// Over a whole picture.
    pub fn filter(&self, module: &ShaderModule, fragment: &str, to: &[TextureFormat]) -> RenderPipeline {
        let deep = to[0] == DEPTH;
        let targets: Vec<_> = if deep { vec![] } else { to.iter().map(|format| Some((*format).into())).collect() };
        let depth = deep.then_some((CompareFunction::Greater, true));
        let names = [Some("all_of_it"), Some(fragment)];
        self.pipeline(module, names, &[], &targets, depth, PrimitiveTopology::TriangleList)
    }

    /// Over the tiles that have water.
    pub fn wet(&self, module: &ShaderModule, fragment: &str, to: &[TextureFormat]) -> RenderPipeline {
        let targets: Vec<_> = to.iter().map(|format| Some((*format).into())).collect();
        let names = [Some("wet"), Some(fragment)];
        self.pipeline(module, names, &[], &targets, None, PrimitiveTopology::TriangleStrip)
    }

    /// `views` are numbered from 1.
    pub fn filters(&self, pipeline: &RenderPipeline, eye: Option<&Buffer>, views: &[&TextureView]) -> BindGroup {
        let views = (1..).zip(views).map(|(i, view)| (i, BindingResource::TextureView(view)));
        let all = eye.map(|eye| (0, eye.as_entire_binding())).into_iter().chain(views).collect();
        self.group(&pipeline.get_bind_group_layout(0), all)
    }
}

pub(super) fn onto(view: &TextureView, clear: Option<Color>) -> Option<RenderPassColorAttachment<'_>> {
    // On this kind of card it is quicker to say that nothing old is needed.
    let load = clear.map_or(LoadOp::Clear(Color::TRANSPARENT), LoadOp::Clear);
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations { load, store: StoreOp::Store },
    })
}

pub(super) fn filter(pass: &mut RenderPass, pipeline: &RenderPipeline, group: &BindGroup) {
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

/// For [`Maker::wet`]. `count` is how many tiles there are.
pub(super) fn run_wet(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    count: UVec2,
    to: &[Option<RenderPassColorAttachment>],
) {
    let label = Some("where water is");
    let mut pass =
        encoder.begin_render_pass(&RenderPassDescriptor { label, color_attachments: to, ..Default::default() });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..4, 0..count.element_product());
}

pub(super) fn run(encoder: &mut CommandEncoder, pipeline: &RenderPipeline, group: &BindGroup, to: &[&TextureView]) {
    let colors: Vec<_> = to.iter().map(|view| onto(view, None)).collect();
    let label = Some("a whole picture");
    let to = RenderPassDescriptor { label, color_attachments: &colors, ..Default::default() };
    filter(&mut encoder.begin_render_pass(&to), pipeline, group);
}

impl Drawer {
    /// `slots` is above every piece's slot, `most` the most beads ever. Drops go onto a finished picture of format `onto`.
    #[allow(clippy::too_many_lines)]
    pub fn new(
        device: &Device,
        queue: &Queue,
        room: Room,
        [slots, most]: [u32; 2],
        onto: TextureFormat,
        spares: Spares,
    ) -> Self {
        let make = Maker { device };
        let empty = |label, bytes: u64, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        let written = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let eye = empty("eye", 176, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let rules = empty("rules", 80, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let pieces = empty("pieces", slots as u64 * PIECE, written);
        // Every piece may keep four beads however little room there is.
        let most = most.max(slots * HANDFUL) + most / 20;
        let handfuls = empty("handfuls", (most / HANDFUL) as u64 * 4, written);
        let beads = empty("beads", (slots * MOST) as u64 * EACH, BufferUsages::STORAGE);
        let drawn = empty("drawn beads", most as u64 * EACH, BufferUsages::STORAGE);

        let [half4, half1] = [HALF, TextureFormat::R16Float];
        let [flow, level] = [(); 2].map(|()| make.texture(half4, room.cells, TextureUsages::COPY_DST));
        let walls = make.texture(half1, room.cells, TextureUsages::COPY_DST);
        let whole = Part { low: UVec3::ZERO, high: room.cells };
        fill(queue, &walls, whole, &floats16(&distances(&room)));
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

        let skin = make.module("skin", code!("skin.wgsl"));
        let filters = Filters {
            smaller: make.filter(&skin, "scene_smaller", &[DEPTH]),
            copy: make.filter(&skin, "copy", &[HALF]),
            tell: make.filter(&skin, if spares.wet { "tell" } else { "tell_all" }, &[TILES]),
            join: make.wet(&skin, "join", &[FAR]),
            across: make.wet(&skin, if spares.smooth { "even_across_sparing" } else { "even_across" }, &[FAR]),
            down: make.wet(&skin, if spares.smooth { "even_down_sparing" } else { "even_down" }, &[FAR]),
            shape: make.wet(&skin, "shape", &[HALF, HALF]),
        };

        let (list, strip) = (PrimitiveTopology::TriangleList, PrimitiveTopology::TriangleStrip);
        let squares = empty("lying water", (room.cells.x * room.cells.z * 2) as u64 * SQUARE, written);
        let parts = [("lying", code!("level.wgsl"), &squares, list), ("beads", code!("beads.wgsl"), &drawn, strip)];
        let adds =
            [(); 2].map(|()| Some(ColorTargetState { format: half4, blend: ADDS, write_mask: ColorWrites::ALL }));
        let (mut plates, mut soft) = (vec![], vec![]);
        for (name, code, buffer, topology) in parts {
            let module = make.module(name, code);
            let all = vec![(0, eye.as_entire_binding()), (1, buffer.as_entire_binding())];
            // The card's own depth test, no colors and no work for a pixel: so it hides quickest.
            let depth = Some((CompareFunction::Greater, true));
            let plate = make.pipeline(&module, [Some("plate"), None], &[], &[], depth, topology);
            plates.push((plate.clone(), make.group(&plate.get_bind_group_layout(0), all)));
            let names = [Some("corner"), Some("close_behind")];
            soft.push(make.pipeline(
                &module,
                names,
                &[],
                &adds,
                Some((CompareFunction::GreaterEqual, false)),
                topology,
            ));
        }
        let module = make.module("drops", code!("drops.wgsl"));
        let over = ColorTargetState {
            format: onto,
            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: ColorWrites::ALL,
        };
        let drops = make.pipeline(&module, [Some("corner"), Some("drop")], &[], &[Some(over)], None, strip);
        let mut drawer = Self {
            tuning: Tuning::default(),
            hidden: Hidden::default(),
            spares,
            field: Field::new(room),
            sheets: Sheets::default(),
            step: 1,
            seconds: 0.0,
            slots,
            beads: 0,
            eye,
            rules,
            pieces,
            handfuls,
            drawn,
            flow,
            level,
            small_cells,
            moves,
            squares,
            lying: 0,
            plates: plates.try_into().expect("two were made"),
            soft: soft.try_into().expect("two were made"),
            filters,
            drops,
            smoothly,
            drafts: None,
            around: None,
        };
        drawer.field.changed = whole;
        drawer.fill_cells(queue);
        drawer.field.changed = Part { low: UVec3::MAX, high: UVec3::ZERO };
        drawer
    }

    /// What it draws from and onto from now on. It costs nothing if all is as before.
    pub fn stand(&mut self, device: &Device, around: Around) {
        if self.around.as_ref().is_some_and(|(old, _)| *old == around) {
            return;
        }
        let make = Maker { device };
        let small = self.spares.small(around.size);
        if self.drafts.as_ref().is_none_or(|drafts| drafts.size != small) {
            self.drafts = Some(Drafts {
                size: small,
                front: make.target(DEPTH, small),
                sums: [(); 2].map(|()| make.target(HALF, small)),
                far: make.target(FAR, small),
            });
        }
        let Drafts { front, sums, far, .. } = self.drafts.as_ref().expect("just made");
        let [one, two] = sums;
        let (eye, filters) = (Some(&self.eye), &self.filters);
        let sources = [&self.squares, &self.drawn];
        let soft = [0, 1].map(|i| {
            let all = vec![
                (0, self.eye.as_entire_binding()),
                (1, sources[i].as_entire_binding()),
                (2, BindingResource::TextureView(front)),
            ];
            make.group(&self.soft[i].get_bind_group_layout(0), all)
        });
        let drops = vec![
            (0, self.eye.as_entire_binding()),
            (1, self.drawn.as_entire_binding()),
            (2, BindingResource::TextureView(&around.depth)),
            (3, BindingResource::TextureView(&around.far)),
            (4, BindingResource::TextureView(&around.copy)),
            (5, BindingResource::TextureView(&around.sky)),
            (6, BindingResource::Sampler(&self.smoothly)),
            (7, BindingResource::TextureView(&around.opens)),
        ];
        let flow = self.flow.create_view(&Default::default());
        let shape = vec![
            (0, self.eye.as_entire_binding()),
            (1, BindingResource::TextureView(&around.far)),
            (2, BindingResource::TextureView(one)),
            (3, BindingResource::TextureView(two)),
            (4, BindingResource::TextureView(&flow)),
            (5, BindingResource::Sampler(&self.smoothly)),
            (6, BindingResource::TextureView(&around.tiles)),
        ];
        let wet = |pipeline: &RenderPipeline, views: &[&TextureView]| {
            let views = (1..).zip(views.iter().copied()).chain([(6, &around.tiles)]);
            let views = views.map(|(i, view)| (i, BindingResource::TextureView(view)));
            let all = std::iter::once((0, self.eye.as_entire_binding())).chain(views).collect();
            make.group(&pipeline.get_bind_group_layout(0), all)
        };
        let tell = if self.spares.wet {
            vec![(1, BindingResource::TextureView(one)), (5, BindingResource::Sampler(&self.smoothly))]
        } else {
            vec![]
        };
        let groups = Groups {
            smaller: make.filters(&filters.smaller, eye, &[&around.depth]),
            copy: make.filters(&filters.copy, eye, &[&around.color]),
            soft,
            tell: make.group(&filters.tell.get_bind_group_layout(0), tell),
            join: wet(&filters.join, &[front, one]),
            across: wet(&filters.across, &[&around.far, one, two]),
            down: wet(&filters.down, &[far, one, two]),
            shape: make.group(&filters.shape.get_bind_group_layout(0), shape),
            drops: make.group(&self.drops.get_bind_group_layout(0), drops),
        };
        self.around = Some((around, groups));
    }

    /// Call it after [`Drawer::stand`].
    pub fn look(&self, queue: &Queue, look: Look) {
        let size = self.around().0.size.as_vec2();
        let Look { clip_from_view, box_from_view, sun, light } = look;
        let (x, y, z, place) = (box_from_view.x_axis, box_from_view.y_axis, box_from_view.z_axis, box_from_view.w_axis);
        let to_clip = clip_from_view * box_from_view.inverse();
        let [wide, high] = [clip_from_view.x_axis.x, clip_from_view.y_axis.y].map(|scale| 1.0 / scale);
        let coarse = self.spares.coarse as f32;
        let near = clip_from_view.w_axis.z;
        let room = self.field.room.cells.as_vec3() * self.field.room.cell;
        let mut numbers = to_clip.to_cols_array().to_vec();
        let pixel = 2.0 * coarse * high / size.y;
        let rest = [
            x.xyz().extend(wide),
            y.xyz().extend(high),
            (-z.xyz()).extend(near),
            place.xyz().extend(coarse),
            sun.extend(pixel),
        ];
        numbers.extend(rest.iter().flat_map(|v| v.to_array()));
        queue.write_buffer(&self.eye, 0, &bytes(numbers));
        // Smoothing over frames moves the picture by less than a pixel.
        queue.write_buffer(
            &self.eye,
            148,
            &bytes([clip_from_view.z_axis.x, clip_from_view.z_axis.y, light, room.x, room.y, room.z]),
        );
    }

    fn around(&self) -> &(Around, Groups) {
        self.around.as_ref().expect("`stand` was called")
    }

    /// All beads begin again from their pieces.
    pub fn forget(&mut self) {
        self.step += 2;
    }

    pub fn beads(&self) -> u32 {
        self.beads
    }

    /// The next step of the water.
    pub fn take(&mut self, queue: &Queue, moment: &Moment, asks: &Asks) {
        self.step += 1;
        self.field.only_at_rest = self.tuning.rests;
        self.field.take(moment);
        let handfuls = handfuls(moment, &self.field, &mut self.hidden, asks);
        self.beads = handfuls.len() as u32 * HANDFUL;
        let mut rules: Vec<u8> =
            self.field.room.cells.extend(self.beads).to_array().into_iter().flat_map(u32::to_ne_bytes).collect();
        rules.extend(bytes([moment.pull.x, moment.pull.y, moment.pull.z, moment.seconds, self.field.room.cell]));
        rules.extend(self.step.to_ne_bytes());
        let Tuning { draws_together, stirs, wind, rides, keeps, .. } = self.tuning;
        let [rides, keeps] = [rides, keeps].map(|on| if on { 1.0 } else { 0.0 });
        rules.extend(bytes([draws_together, stirs, wind.x, wind.y, wind.z, rides, keeps, 0.0, 0.0, 0.0]));
        queue.write_buffer(&self.rules, 0, &rules);
        let packed: Vec<u8> = handfuls.iter().flat_map(|handful| handful.to_ne_bytes()).collect();
        assert!(packed.len() as u64 <= self.handfuls.size(), "more beads than there is room for");
        queue.write_buffer(&self.handfuls, 0, &packed);
        self.seconds += moment.seconds;
        queue.write_buffer(&self.eye, 144, &bytes([self.seconds]));
        let data = squares(&self.field);
        let room = (self.squares.size() / SQUARE) as usize;
        self.lying = (data.len() / SQUARE as usize).min(room) as u32;
        queue.write_buffer(&self.squares, 0, &data[..self.lying as usize * SQUARE as usize]);
        let patches = self.sheets.take(moment, &self.field);
        queue.write_buffer(&self.pieces, 0, &self.packed(&moment.pieces, &patches));
        self.fill_cells(queue);
    }

    /// Tells the card what changed in the cells.
    fn fill_cells(&self, queue: &Queue) {
        let Field { room, waters, changed, .. } = &self.field;
        if changed.is_empty() {
            return;
        }
        let size = (changed.high - changed.low).element_product() as usize;
        let mut flow = Vec::with_capacity(size);
        for z in changed.low.z..changed.high.z {
            for y in changed.low.y..changed.high.y {
                let first = room.index(UVec3::new(changed.low.x, y, z));
                let row = &waters[first..first + (changed.high.x - changed.low.x) as usize];
                flow.extend(row.iter().map(|water| (water.speed * water.full).extend(water.full).to_array()));
            }
        }
        fill(queue, &self.flow, *changed, &floats16(flow.as_flattened()));
        fill(queue, &self.level, *changed, &floats16(self.levels().as_flattened()));
    }

    fn packed(&self, pieces: &[Piece], patches: &[Patch]) -> Vec<u8> {
        let slots = pieces.iter().map(|piece| piece.slot as usize + 1).max().unwrap_or(0);
        assert!(slots <= self.slots as usize, "more pieces than slots");
        let mut out = vec![0; slots * PIECE as usize];
        for (piece, patch) in pieces.iter().zip(patches) {
            let part = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u32;
            let holds = piece.amount.min(0xffff) | part(piece.air) << 16 | part(self.field.lies(piece)) << 24;
            let [p, v] = [piece.place, piece.speed].map(|v| v.to_array().map(f32::to_bits));
            let words = [p[0], p[1], p[2], piece.id, v[0], v[1], v[2], holds];
            let to = &mut out[piece.slot as usize * PIECE as usize..][..PIECE as usize];
            to[..32].copy_from_slice(&words.map(u32::to_ne_bytes).concat());
            let stretch = piece.stretch.iter().flat_map(Vec3::to_array).map(|part| part.clamp(-20.0, 20.0));
            let numbers = (stretch.chain([patch.holds])).chain(patch.across.to_array()).chain(patch.along.to_array());
            for (to, part) in to[32..].chunks_exact_mut(2).zip(numbers) {
                to.copy_from_slice(&f16::from_f32(part).to_ne_bytes());
            }
        }
        out
    }

    /// For each cell that changed the height of the water that lies in its column, from the cell's middle, and how deep it
    /// is, both times how much that counts beside its neighbours, then that, then how firmly the cell rests.
    fn levels(&self) -> Vec<[f32; 4]> {
        let Field { room, waters, changed: Part { low, high }, .. } = &self.field;
        let size = high - low;
        let mut out = vec![[0.0; 4]; size.element_product() as usize];
        for z in low.z..high.z {
            for x in low.x..high.x {
                let at = |y: u32| room.index(UVec3::new(x, y, z));
                let mut y = 0;
                while y < high.y {
                    if room.solid[at(y)] {
                        y += 1;
                        continue;
                    }
                    let floor = y;
                    let roof = (y..room.cells.y).find(|y| room.solid[at(*y)]).unwrap_or(room.cells.y);
                    let deep: f32 =
                        (floor..roof).map(|y| waters[at(y)].full).take_while(|full| *full > 0.01).sum::<f32>()
                            * room.cell;
                    let counts = if deep > 0.0 { waters[at(floor)].rests + 0.02 } else { 0.01 };
                    for y in floor.max(low.y)..roof.min(high.y) {
                        let top = floor as f32 * room.cell + deep - (y as f32 + 0.5) * room.cell;
                        let to = (x - low.x) + size.x * ((y - low.y) + size.y * (z - low.z));
                        out[to as usize] = [top * counts, deep * counts, counts, waters[at(y)].rests];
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

    fn draw_all(&self, pass: &mut RenderPass, parts: [(&RenderPipeline, &BindGroup); 2], corners: u32) {
        for ((pipeline, group), (corners, count)) in
            parts.into_iter().zip([(CORNERS, self.lying), (corners, self.beads)])
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..corners, 0..count);
        }
    }

    fn drafts(&self) -> &Drafts {
        self.drafts.as_ref().expect("`stand` was called")
    }

    fn front(&self, depth_ops: Option<Operations<f32>>) -> Option<RenderPassDepthStencilAttachment<'_>> {
        Some(RenderPassDepthStencilAttachment { view: &self.drafts().front, depth_ops, stencil_ops: None })
    }

    /// The scene as water shows it, bent. Again before the drops, if anything was drawn since.
    pub fn copy_scene(&self, encoder: &mut CommandEncoder) {
        let (around, groups) = self.around();
        run(encoder, &self.filters.copy, &groups.copy, &[&around.copy]);
    }

    /// How near the water is, roughly.
    pub fn draw_plates(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("plates"),
            depth_stencil_attachment: self.front(Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store })),
            ..Default::default()
        });
        // The scene last: a shader that writes depth keeps this kind of card from hiding early.
        self.draw_all(&mut pass, self.plates.each_ref().map(|(pipeline, group)| (pipeline, group)), 6);
        filter(&mut pass, &self.filters.smaller, &self.around().1.smaller);
    }

    /// All close behind that, added up.
    pub fn draw_softly(&self, encoder: &mut CommandEncoder) {
        let [one, two] = &self.drafts().sums;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("close behind the front"),
            color_attachments: &[onto(one, None), onto(two, None)],
            depth_stencil_attachment: self.front(None),
            ..Default::default()
        });
        let groups = &self.around().1.soft;
        self.draw_all(&mut pass, [0, 1].map(|i| (&self.soft[i], &groups[i])), 4);
    }

    pub fn even_out(&self, encoder: &mut CommandEncoder) {
        let ((around, groups), Drafts { far, .. }) = (self.around(), self.drafts());
        run(encoder, &self.filters.tell, &groups.tell, &[&around.tiles]);
        let count = self.spares.tiles(around.size);
        let mut each = |pipeline, group, to: &[&TextureView]| {
            let to: Vec<_> = to.iter().map(|view| onto(view, None)).collect();
            run_wet(encoder, pipeline, group, count, &to);
        };
        each(&self.filters.join, &groups.join, &[&around.far]);
        each(&self.filters.across, &groups.across, &[far]);
        each(&self.filters.down, &groups.down, &[&around.far]);
        each(&self.filters.shape, &groups.shape, &around.shapes.each_ref());
    }

    /// Over the finished picture.
    pub fn draw_drops(&self, encoder: &mut CommandEncoder, to: &TextureView) {
        let ops = Operations { load: LoadOp::Load, store: StoreOp::Store };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("drops"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops,
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.drops);
        pass.set_bind_group(0, &self.around().1.drops, &[]);
        pass.draw(0..4, 0..self.beads);
    }
}

/// `data` is what all cells of `part` hold, or as many places of it.
fn fill(queue: &Queue, texture: &Texture, part: Part, data: &[u8]) {
    let size = part.high - part.low;
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(data.len() as u32 / size.y / size.z),
        rows_per_image: Some(size.y),
    };
    let origin = Origin3d { x: part.low.x, y: part.low.y, z: part.low.z };
    let to = TexelCopyTextureInfo { texture, mip_level: 0, origin, aspect: TextureAspect::All };
    queue.write_texture(to, data, layout, Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z });
}
