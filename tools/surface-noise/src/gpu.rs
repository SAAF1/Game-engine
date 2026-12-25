//! Headless `wgpu 30.0.2` Vulkan/Lavapipe renderer and benchmark harness.

use std::collections::BTreeMap;
use std::time::Instant;

use crate::noise_tex::generate_noise_volume;
use crate::scene::{BENCH_RUNS, SceneUniforms, SurfaceOrientation, WARMUP_RUNS};
use crate::shaders::{NoiseVariant, build_layers_shader, build_noise_only_shader, build_wall_shader};
use crate::stats::TimingStats;

/// Per-pixel float output for all 7 surface noise layers plus `pixel` filter width.
#[derive(Clone, Debug)]
pub struct LayerMaps {
    pub width: u32,
    pub height: u32,
    pub broad: Vec<f32>,
    pub patches: Vec<f32>,
    pub grain: Vec<f32>,
    pub sound: Vec<f32>,
    pub run: Vec<f32>,
    pub hollow: Vec<f32>,
    pub chips: Vec<f32>,
    pub pixel: Vec<f32>,
}

/// Headless GPU context holding device, queue, shared 3D noise texture, and compiled pipelines.
pub struct SurfaceNoiseGpu {
    pub adapter_info: wgpu::AdapterInfo,
    pub tex_size: u32,
    device: wgpu::Device,
    queue: wgpu::Queue,
    uniform_buf: wgpu::Buffer,
    scene_bind_group: wgpu::BindGroup,
    empty_bind_group: wgpu::BindGroup,
    noise_bind_group: wgpu::BindGroup,
    wall_pipelines: BTreeMap<u8, wgpu::RenderPipeline>,
    layer_pipelines: BTreeMap<u8, wgpu::RenderPipeline>,
    noise_only_pipelines: BTreeMap<u8, wgpu::RenderPipeline>,
}

impl SurfaceNoiseGpu {
    /// Initializes a headless `wgpu` device (preferring Vulkan/Lavapipe on Linux), uploads the
    /// deterministic `tex_size^3` `R8Unorm` 3D noise volume, and pre-compiles all variant pipelines.
    pub fn new(tex_size: u32) -> Result<Self, String> {
        futures_lite::future::block_on(Self::new_async(tex_size))
    }

    async fn new_async(tex_size: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::METAL | wgpu::Backends::DX12,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .or_else(|_| {
                futures_lite::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: true,
                    ..Default::default()
                }))
            })
            .map_err(|e| format!("no suitable wgpu adapter found: {e}"))?;

        let adapter_info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("surface-noise-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .map_err(|e| format!("request_device failed: {e}"))?;

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene-uniforms"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let empty_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("empty-group-1-bgl"),
            entries: &[],
        });

        // Group 2 bindings 101 & 102 match `tools/surface-noise/surface_noise.wesl` verbatim.
        let noise_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("noise-tex-group-2-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 101,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 102,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let volume = generate_noise_volume(tex_size);
        let noise_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface-noise-3d-r8unorm"),
            size: wgpu::Extent3d { width: tex_size, height: tex_size, depth_or_array_layers: tex_size },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &noise_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &volume,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(tex_size), rows_per_image: Some(tex_size) },
            wgpu::Extent3d { width: tex_size, height: tex_size, depth_or_array_layers: tex_size },
        );

        let noise_view = noise_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let noise_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("surface-noise-linear-repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene-bg"),
            layout: &scene_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() }],
        });

        let empty_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("empty-bg"),
            layout: &empty_bgl,
            entries: &[],
        });

        let noise_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("noise-bg"),
            layout: &noise_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 101, resource: wgpu::BindingResource::TextureView(&noise_view) },
                wgpu::BindGroupEntry { binding: 102, resource: wgpu::BindingResource::Sampler(&noise_sampler) },
            ],
        });

        let layout_no_tex = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layout-no-tex"),
            bind_group_layouts: &[Some(&scene_bgl)],
            immediate_size: 0,
        });
        let layout_with_tex = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layout-with-tex"),
            bind_group_layouts: &[Some(&scene_bgl), Some(&empty_bgl), Some(&noise_bgl)],
            immediate_size: 0,
        });

        let mut wall_pipelines = BTreeMap::new();
        let mut layer_pipelines = BTreeMap::new();
        let mut noise_only_pipelines = BTreeMap::new();

        for variant in NoiseVariant::ALL {
            let layout = if variant.uses_texture() { &layout_with_tex } else { &layout_no_tex };
            let wall_src = build_wall_shader(variant, tex_size);
            let wall_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(variant.name()),
                source: wgpu::ShaderSource::Wgsl(wall_src.into()),
            });
            let wall_pipe =
                create_quad_pipeline(&device, layout, &wall_mod, wgpu::TextureFormat::Rgba8UnormSrgb, variant.name());
            wall_pipelines.insert(variant_key(variant), wall_pipe);

            let layers_src = build_layers_shader(variant, tex_size);
            let layers_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(variant.name()),
                source: wgpu::ShaderSource::Wgsl(layers_src.into()),
            });
            let layers_pipe =
                create_quad_pipeline(&device, layout, &layers_mod, wgpu::TextureFormat::Rgba32Float, variant.name());
            layer_pipelines.insert(variant_key(variant), layers_pipe);

            let noise_src = build_noise_only_shader(variant, tex_size);
            let noise_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(variant.name()),
                source: wgpu::ShaderSource::Wgsl(noise_src.into()),
            });
            let noise_pipe =
                create_quad_pipeline(&device, layout, &noise_mod, wgpu::TextureFormat::Rgba8UnormSrgb, variant.name());
            noise_only_pipelines.insert(variant_key(variant), noise_pipe);
        }

        Ok(Self {
            adapter_info,
            tex_size,
            device,
            queue,
            uniform_buf,
            scene_bind_group,
            empty_bind_group,
            noise_bind_group,
            wall_pipelines,
            layer_pipelines,
            noise_only_pipelines,
        })
    }

    /// Renders the shaded 20 m plank wall into an `Rgba8UnormSrgb` image and reads it back to CPU.
    pub fn render_wall_rgba(
        &self,
        variant: NoiseVariant,
        distance_m: f32,
        orientation: SurfaceOrientation,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let uniforms = SceneUniforms::for_wall(distance_m, orientation, 0);
        self.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let color_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wall-color-target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = color_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let pipeline = &self.wall_pipelines[&variant_key(variant)];

        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("wall-render-encoder") });
        self.record_quad_pass(&mut encoder, &view, pipeline, variant);
        self.queue.submit(Some(encoder.finish()));

        self.readback_texture_bytes(&color_tex, width, height, 4)
    }

    /// Renders both `Rgba32Float` diagnostic passes and returns all 7 noise layers + `pixel`.
    pub fn render_layers(
        &self,
        variant: NoiseVariant,
        distance_m: f32,
        orientation: SurfaceOrientation,
        width: u32,
        height: u32,
    ) -> Result<LayerMaps, String> {
        self.render_layers_shifted(variant, distance_m, orientation, width, height, [0.0, 0.0, 0.0])
    }

    /// Same as [`Self::render_layers`] with a model-space origin shift in metres.
    pub fn render_layers_shifted(
        &self,
        variant: NoiseVariant,
        distance_m: f32,
        orientation: SurfaceOrientation,
        width: u32,
        height: u32,
        offset_m: [f32; 3],
    ) -> Result<LayerMaps, String> {
        let pass0 = self.render_layer_pass(variant, distance_m, orientation, width, height, 0, offset_m)?;
        let pass1 = self.render_layer_pass(variant, distance_m, orientation, width, height, 1, offset_m)?;
        let n = (width * height) as usize;
        let mut broad = Vec::with_capacity(n);
        let mut patches = Vec::with_capacity(n);
        let mut grain = Vec::with_capacity(n);
        let mut sound = Vec::with_capacity(n);
        let mut run = Vec::with_capacity(n);
        let mut hollow = Vec::with_capacity(n);
        let mut chips = Vec::with_capacity(n);
        let mut pixel = Vec::with_capacity(n);

        for chunk in pass0.chunks_exact(4) {
            broad.push(chunk[0]);
            patches.push(chunk[1]);
            grain.push(chunk[2]);
            sound.push(chunk[3]);
        }
        for chunk in pass1.chunks_exact(4) {
            run.push(chunk[0]);
            hollow.push(chunk[1]);
            chips.push(chunk[2]);
            pixel.push(chunk[3]);
        }

        Ok(LayerMaps { width, height, broad, patches, grain, sound, run, hollow, chips, pixel })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_layer_pass(
        &self,
        variant: NoiseVariant,
        distance_m: f32,
        orientation: SurfaceOrientation,
        width: u32,
        height: u32,
        pass_idx: u32,
        offset_m: [f32; 3],
    ) -> Result<Vec<f32>, String> {
        let uniforms = SceneUniforms::for_wall_shifted(distance_m, orientation, pass_idx, offset_m);
        self.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("layers-f32-target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let pipeline = &self.layer_pipelines[&variant_key(variant)];

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("layers-render-encoder") });
        self.record_quad_pass(&mut encoder, &view, pipeline, variant);
        self.queue.submit(Some(encoder.finish()));

        let bytes = self.readback_texture_bytes(&tex, width, height, 16)?;
        Ok(bytemuck::cast_slice::<u8, f32>(&bytes).to_vec())
    }

    /// Benchmarks `BENCH_RUNS` full-frame renders interleaved across all 4 variants at `width x height`
    /// after `WARMUP_RUNS` untimed warmup frames per variant. Interleaving eliminates systematic
    /// CPU-load drift between variants on shared cloud hosts.
    pub fn benchmark_all_variants(
        &self,
        distance_m: f32,
        width: u32,
        height: u32,
        noise_only: bool,
    ) -> Result<[(NoiseVariant, TimingStats); 6], String> {
        let uniforms = SceneUniforms::for_wall(distance_m, SurfaceOrientation::VerticalWall, 0);
        self.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-color-target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let pipelines = if noise_only { &self.noise_only_pipelines } else { &self.wall_pipelines };

        for variant in NoiseVariant::ALL {
            let pipeline = &pipelines[&variant_key(variant)];
            for _ in 0..WARMUP_RUNS {
                let mut encoder =
                    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench-warmup") });
                self.record_quad_pass(&mut encoder, &view, pipeline, variant);
                let idx = self.queue.submit(Some(encoder.finish()));
                self.wait_submission(idx)?;
            }
        }

        let mut samples: [Vec<f64>; 6] = std::array::from_fn(|_| Vec::with_capacity(BENCH_RUNS));
        for _ in 0..BENCH_RUNS {
            for (vi, &variant) in NoiseVariant::ALL.iter().enumerate() {
                let pipeline = &pipelines[&variant_key(variant)];
                let mut encoder =
                    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench-run") });
                self.record_quad_pass(&mut encoder, &view, pipeline, variant);
                let cmd = encoder.finish();
                let start = Instant::now();
                let idx = self.queue.submit(Some(cmd));
                self.wait_submission(idx)?;
                samples[vi].push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }

        Ok(std::array::from_fn(|i| (NoiseVariant::ALL[i], TimingStats::from_runs(samples[i].clone()))))
    }

    /// Benchmarks a single `(variant, distance_m)` pair (used for texture-size ablations).
    pub fn benchmark_wall(
        &self,
        variant: NoiseVariant,
        distance_m: f32,
        width: u32,
        height: u32,
    ) -> Result<TimingStats, String> {
        let uniforms = SceneUniforms::for_wall(distance_m, SurfaceOrientation::VerticalWall, 0);
        self.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-color-target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let pipeline = &self.wall_pipelines[&variant_key(variant)];

        for _ in 0..WARMUP_RUNS {
            let mut encoder =
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench-warmup") });
            self.record_quad_pass(&mut encoder, &view, pipeline, variant);
            let idx = self.queue.submit(Some(encoder.finish()));
            self.wait_submission(idx)?;
        }

        let mut runs_ms = Vec::with_capacity(BENCH_RUNS);
        for _ in 0..BENCH_RUNS {
            let mut encoder =
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench-run") });
            self.record_quad_pass(&mut encoder, &view, pipeline, variant);
            let cmd = encoder.finish();
            let start = Instant::now();
            let idx = self.queue.submit(Some(cmd));
            self.wait_submission(idx)?;
            runs_ms.push(start.elapsed().as_secs_f64() * 1000.0);
        }

        Ok(TimingStats::from_runs(runs_ms))
    }

    fn record_quad_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        variant: NoiseVariant,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("wall-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.scene_bind_group, &[]);
        if variant.uses_texture() {
            pass.set_bind_group(1, &self.empty_bind_group, &[]);
            pass.set_bind_group(2, &self.noise_bind_group, &[]);
        }
        pass.draw(0..6, 0..1);
    }

    fn wait_submission(&self, idx: wgpu::SubmissionIndex) -> Result<(), String> {
        self.device
            .poll(wgpu::PollType::Wait { submission_index: Some(idx), timeout: None })
            .map(|_| ())
            .map_err(|e| format!("device poll failed: {e}"))
    }

    fn readback_texture_bytes(
        &self,
        tex: &wgpu::Texture,
        width: u32,
        height: u32,
        bytes_per_pixel: u32,
    ) -> Result<Vec<u8>, String> {
        let unpadded_row = width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_row = unpadded_row.div_ceil(align) * align;
        let buf_size = u64::from(padded_row) * u64::from(height);

        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback-staging"),
            size: buf_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback-copy") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let idx = self.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.wait_submission(idx)?;
        rx.recv().map_err(|e| format!("map_async recv failed: {e}"))?.map_err(|e| format!("map_async failed: {e}"))?;

        let mapped = slice.get_mapped_range().map_err(|e| format!("get_mapped_range failed: {e}"))?;
        let mut out = Vec::with_capacity((unpadded_row * height) as usize);
        for row in 0..height as usize {
            let start = row * padded_row as usize;
            out.extend_from_slice(&mapped[start..start + unpadded_row as usize]);
        }
        drop(mapped);
        staging.unmap();
        Ok(out)
    }
}

fn create_quad_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

const fn variant_key(v: NoiseVariant) -> u8 {
    match v {
        NoiseVariant::Old => 0,
        NoiseVariant::Tex3d => 1,
        NoiseVariant::Tex3dSkip => 2,
        NoiseVariant::HashSkip => 3,
        NoiseVariant::VecHashSkip => 4,
        NoiseVariant::FastHashSkip => 5,
    }
}
