//! Draws the pieces as plain shaded balls, and walls as boxes, into a picture of its own.

use super::{Liquid, buffer, bytes};
use bevy::math::{Mat4, Vec3, proj};
use std::mem::size_of;
use wgpu::*;

const COLORS: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;

/// A box to see, from one corner to the opposite one.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub from: Vec3,
    pub to: Vec3,
    pub color: Vec3,
}

impl Block {
    fn corners(self) -> impl Iterator<Item = f32> {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let sides = (0..3).flat_map(move |a| [1.0, -1.0].map(|s| (axes[a] * s, axes[(a + 1) % 3], axes[(a + 2) % 3])));
        sides.flat_map(move |(out, u, v)| {
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            corners.into_iter().flat_map(move |(a, b)| {
                let place = (self.from + self.to) / 2.0 + (self.to - self.from) / 2.0 * (out + u * a + v * b);
                [place, out, self.color].into_iter().flat_map(|v| v.to_array())
            })
        })
    }
}

pub struct Balls {
    size: (u32, u32),
    eye: Buffer,
    group: BindGroup,
    ball: RenderPipeline,
    wall: RenderPipeline,
    walls: Buffer,
    corners: u32,
    color: Texture,
    depth: Texture,
}

impl Balls {
    pub fn new(device: &Device, liquid: &Liquid, blocks: &[Block], size: (u32, u32)) -> Self {
        let numbers: Vec<f32> = blocks.iter().flat_map(|block| block.corners()).collect();
        let walls = buffer(device, "blocks", BufferUsages::VERTEX, &bytes(numbers.iter().copied()));
        let eye = device.create_buffer(&BufferDescriptor {
            label: Some("eye"),
            size: 112,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("balls"),
            entries: &[entry(0, BufferBindingType::Uniform), entry(1, BufferBindingType::Storage { read_only: true })],
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("balls"),
            layout: &layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: eye.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: liquid.pieces.as_entire_binding() },
            ],
        });
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("liquid balls"),
            source: ShaderSource::Wgsl(include_str!("balls.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("balls"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let float = size_of::<f32>() as u64;
        let attributes = [0, 1, 2].map(|i| VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: i * 3 * float,
            shader_location: i as u32,
        });
        let corners =
            VertexBufferLayout { array_stride: 9 * float, step_mode: VertexStepMode::Vertex, attributes: &attributes };
        let pipeline = |vertex: &str, fragment: &str, buffers: &[_], topology| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(COLORS.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let ball = pipeline("ball", "ball_color", &[], PrimitiveTopology::TriangleStrip);
        let wall = pipeline("wall", "wall_color", &[Some(corners)], PrimitiveTopology::TriangleList);
        let texture = |format, usage| {
            device.create_texture(&TextureDescriptor {
                label: Some("balls"),
                size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            })
        };
        Self {
            size,
            eye,
            group,
            ball,
            wall,
            walls,
            corners: (numbers.len() / 9) as u32,
            color: texture(COLORS, TextureUsages::COPY_SRC),
            depth: texture(DEPTH, TextureUsages::empty()),
        }
    }

    /// `lens` is the picture's height in radians.
    pub fn look(&self, queue: &Queue, from: Vec3, at: Vec3, lens: f32, radius: f32) {
        let ahead = (at - from).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let up = right.cross(ahead);
        let to_eye = Mat4::from_cols(right.extend(0.0), up.extend(0.0), -ahead.extend(0.0), from.extend(1.0)).inverse();
        let lens = proj::perspective_infinite_reverse(lens, self.size.0 as f32 / self.size.1 as f32, 0.05);
        let mut numbers = (lens * to_eye).to_cols_array().to_vec();
        numbers.extend([right.extend(radius), up.extend(0.0), from.extend(0.0)].iter().flat_map(|v| v.to_array()));
        queue.write_buffer(&self.eye, 0, &bytes(numbers));
    }

    pub fn draw(&self, encoder: &mut CommandEncoder, pieces: u32) {
        let [color, depth] = [&self.color, &self.depth].map(|texture| texture.create_view(&Default::default()));
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("balls"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color { r: 0.3, g: 0.36, b: 0.42, a: 1.0 }),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.wall);
        pass.set_vertex_buffer(0, self.walls.slice(..));
        pass.draw(0..self.corners, 0..1);
        pass.set_pipeline(&self.ball);
        pass.draw(0..4, 0..pieces);
    }

    #[cfg(test)]
    /// Four bytes a pixel. The width must be a multiple of 64. Waits for the card.
    pub fn picture(&self, device: &Device, queue: &Queue) -> Vec<u8> {
        let row = self.size.0 * 4;
        let size = (row * self.size.1) as u64;
        let to = device.create_buffer(&BufferDescriptor {
            label: Some("picture"),
            size,
            usage: BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &to,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            self.color.size(),
        );
        queue.submit([encoder.finish()]);
        super::read(device, queue, &to, size)
    }
}
