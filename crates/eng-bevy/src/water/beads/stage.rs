//! Wood, a plain sky and a stand-in for the sea's light, to see the water in without an engine. Only for trials.

use super::drawer::{Around, DEPTH, Drawer, FAR, HALF, Look, Maker, Spares, TILES, onto, run, run_wet};
use crate::water::liquid::{buffer, bytes};
use bevy::math::{Mat4, UVec2, UVec3, Vec3, proj};
use wgpu::*;

#[cfg(test)]
const COLORS: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const NEAR: f32 = 0.05;

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub at: Vec3,
    /// The picture's height in radians.
    pub lens: f32,
}

impl View {
    pub fn ahead(&self) -> Vec3 {
        (self.at - self.eye).normalize()
    }

    pub fn look(&self, size: UVec2) -> Look {
        let ahead = self.ahead();
        let right = ahead.cross(Vec3::Y).normalize();
        let up = right.cross(ahead);
        Look {
            clip_from_view: proj::perspective_infinite_reverse(self.lens, size.x as f32 / size.y as f32, NEAR),
            box_from_view: Mat4::from_cols(right.extend(0.0), up.extend(0.0), -ahead.extend(0.0), self.eye.extend(1.0)),
            sun: Vec3::new(0.4, 0.7, -0.5).normalize(),
            light: 1.0,
        }
    }
}

pub struct Stage {
    pub around: Around,
    heaven: RenderPipeline,
    wood: RenderPipeline,
    boxes: Buffer,
    corners: u32,
    color: RenderPipeline,
    lay: (RenderPipeline, BindGroup),
    tiles: UVec2,
    lit: TextureView,
    #[cfg(test)]
    develop: (RenderPipeline, BindGroup),
    #[cfg(test)]
    pub picture: Texture,
}

impl Stage {
    /// What the drops are drawn onto.
    pub const LIT: TextureFormat = HALF;

    /// `boxes` are corners: place and normal.
    pub fn new(device: &Device, queue: &Queue, boxes: &[f32], size: UVec2, spares: Spares) -> Self {
        let make = Maker { device };
        let small = spares.small(size);
        let cube = device.create_texture(&TextureDescriptor {
            label: Some("a plain sky"),
            size: Extent3d { width: 1, height: 1, depth_or_array_layers: 6 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) };
        queue.write_texture(cube.as_image_copy(), &[230; 24], layout, cube.size());
        let sky = cube
            .create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..Default::default() });
        let whole = make.texture(TextureFormat::Rgba8Unorm, UVec3::new(1, 1, 2), TextureUsages::COPY_DST);
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) };
        queue.write_texture(whole.as_image_copy(), &[0, 0, 0, 255, 0, 0, 0, 255], layout, whole.size());
        let opens = whole.create_view(&Default::default());
        let around = Around {
            size,
            color: make.target(HALF, size),
            depth: make.target(DEPTH, size),
            sky,
            copy: make.target(HALF, small),
            far: make.target(FAR, small),
            shapes: [(); 2].map(|()| make.target(HALF, small)),
            tiles: make.target(TILES, spares.tiles(size)),
            opens,
        };
        let attributes = [0, 1].map(|i| VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: i * 12,
            shader_location: i as u32,
        });
        let corner =
            VertexBufferLayout { array_stride: 24, step_mode: VertexStepMode::Vertex, attributes: &attributes };
        let module = make.module("wood", concat!(include_str!("look.wgsl"), include_str!("scene.wgsl")));
        let list = PrimitiveTopology::TriangleList;
        let drawn = |names, buffers: &[_], how| make.pipeline(&module, names, buffers, &[Some(HALF.into())], how, list);
        let wood = drawn([Some("corner"), Some("wood")], &[Some(corner)], Some((CompareFunction::Greater, true)));
        let heaven = drawn([Some("all_of_it"), Some("heaven")], &[], Some((CompareFunction::Always, false)));
        let module = make.module("color", concat!(include_str!("look.wgsl"), include_str!("color.wgsl")));
        let color = make.wet(&module, "color", &[HALF]);
        let lay = make.filter(&module, "lay", &[HALF]);
        let lit = make.target(HALF, size);
        #[cfg(test)]
        let develop = make.filter(&module, "develop", &[COLORS]);
        #[cfg(test)]
        let picture = make.texture(COLORS, size.extend(1), TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
        Self {
            lay: (lay.clone(), make.filters(&lay, None, &[&around.color])),
            tiles: spares.tiles(size),
            around,
            heaven,
            wood,
            boxes: buffer(device, "boxes", BufferUsages::VERTEX, &bytes(boxes.iter().copied())),
            corners: boxes.len() as u32 / 6,
            color,
            #[cfg(test)]
            develop: (develop.clone(), make.filters(&develop, None, &[&lit])),
            lit,
            #[cfg(test)]
            picture,
        }
    }

    /// What stands around the water. Not a part of its cost.
    pub fn draw_scene(&self, device: &Device, drawer: &Drawer, encoder: &mut CommandEncoder) {
        let eye = [&self.heaven, &self.wood].map(|pipeline| Maker { device }.filters(pipeline, Some(&drawer.eye), &[]));
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("wood"),
            color_attachments: &[onto(&self.around.color, None)],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.around.depth,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.heaven);
        pass.set_bind_group(0, &eye[0], &[]);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.wood);
        pass.set_bind_group(0, &eye[1], &[]);
        pass.set_vertex_buffer(0, self.boxes.slice(..));
        pass.draw(0..self.corners, 0..1);
        drop(pass);
        run(encoder, &self.lay.0, &self.lay.1, &[&self.lit]);
    }

    /// In place of the engine's own light.
    pub fn color(&self, device: &Device, drawer: &Drawer, encoder: &mut CommandEncoder) {
        let Around { color, depth, far, shapes: [shape, water], tiles, .. } = &self.around;
        let group = Maker { device }.filters(&self.color, Some(&drawer.eye), &[color, depth, far, shape, water, tiles]);
        let ops = Operations { load: LoadOp::Load, store: StoreOp::Store };
        let to = RenderPassColorAttachment { view: &self.lit, depth_slice: None, resolve_target: None, ops };
        run_wet(encoder, &self.color, &group, self.tiles, &[Some(to)]);
        drawer.draw_drops(encoder, &self.lit);
    }

    #[cfg(test)]
    pub fn develop(&self, encoder: &mut CommandEncoder) {
        let view = self.picture.create_view(&Default::default());
        run(encoder, &self.develop.0, &self.develop.1, &[&view]);
    }
}
