//! GPU resources for display-only reference models (one draw per material part).
use egui_wgpu::wgpu::{self, util::DeviceExt};
use std::sync::Arc;

/// Position, normal, barycentric coordinates, texture UV and padding.
pub type PropVertex = [f32; 12];
/// Upper bound on material parts drawn per frame across all reference models.
pub const MAX_PROP_DRAWS: usize = 256;
const ROW_BYTES: u64 = 64;

/// Decoded sRGB RGBA8 base-colour texture.
pub struct TextureImage {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// One material part: local vertices, display rows and optional base-colour texture.
pub struct PropDraw {
    pub vertices: Arc<Vec<PropVertex>>,
    /// Local-mm → display rows, then linear base colour and selection flag.
    pub rows: [[f32; 4]; 4],
    pub texture: Option<Arc<TextureImage>>,
}

pub struct PropResources {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    stride: u64,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::BindGroup,
    buffers: Vec<(Arc<Vec<PropVertex>>, wgpu::Buffer)>,
    textures: Vec<(Arc<TextureImage>, wgpu::BindGroup)>,
}

impl PropResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shader: &wgpu::ShaderModule,
        camera_layout: &wgpu::BindGroupLayout,
        target: wgpu::TextureFormat,
    ) -> Self {
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("DPO reference model transform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(ROW_BYTES),
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("DPO reference model texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("DPO reference model pipeline layout"),
            bind_group_layouts: &[camera_layout, &uniform_layout, &texture_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("DPO reference model pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_prop"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PropVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_prop"),
                compilation_options: Default::default(),
                targets: &[Some(target.into())],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = ROW_BYTES.div_ceil(alignment) * alignment;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DPO reference model transforms"),
            size: stride * MAX_PROP_DRAWS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("DPO reference model transform bindings"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform,
                    offset: 0,
                    size: wgpu::BufferSize::new(ROW_BYTES),
                }),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("DPO reference model sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white_image = TextureImage {
            size: [1, 1],
            rgba: vec![255; 4],
        };
        let white = texture_group(device, queue, &texture_layout, &sampler, &white_image);
        Self {
            pipeline,
            uniform,
            uniform_group,
            stride,
            texture_layout,
            sampler,
            white,
            buffers: Vec::new(),
            textures: Vec::new(),
        }
    }

    /// Uploads new geometry/textures, drops unused ones and writes per-draw rows.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[PropDraw]) {
        let draws = &draws[..draws.len().min(MAX_PROP_DRAWS)];
        self.buffers
            .retain(|(v, _)| draws.iter().any(|d| Arc::ptr_eq(v, &d.vertices)));
        self.textures.retain(|(t, _)| {
            draws
                .iter()
                .any(|d| d.texture.as_ref().is_some_and(|x| Arc::ptr_eq(t, x)))
        });
        for (index, draw) in draws.iter().enumerate() {
            if !self
                .buffers
                .iter()
                .any(|(v, _)| Arc::ptr_eq(v, &draw.vertices))
            {
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("DPO reference model part"),
                    contents: bytemuck::cast_slice(&draw.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                self.buffers.push((draw.vertices.clone(), buffer));
            }
            if let Some(texture) = &draw.texture {
                if !self.textures.iter().any(|(t, _)| Arc::ptr_eq(t, texture)) {
                    let group =
                        texture_group(device, queue, &self.texture_layout, &self.sampler, texture);
                    self.textures.push((texture.clone(), group));
                }
            }
            queue.write_buffer(
                &self.uniform,
                index as u64 * self.stride,
                bytemuck::cast_slice(&draw.rows),
            );
        }
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>, draws: &[PropDraw]) {
        if draws.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        for (index, draw) in draws.iter().take(MAX_PROP_DRAWS).enumerate() {
            let Some((_, buffer)) = self
                .buffers
                .iter()
                .find(|(v, _)| Arc::ptr_eq(v, &draw.vertices))
            else {
                continue;
            };
            let texture = draw
                .texture
                .as_ref()
                .and_then(|t| self.textures.iter().find(|(x, _)| Arc::ptr_eq(x, t)))
                .map_or(&self.white, |(_, group)| group);
            let offset = (index as u64 * self.stride) as u32;
            pass.set_bind_group(1, &self.uniform_group, &[offset]);
            pass.set_bind_group(2, texture, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..draw.vertices.len() as u32, 0..1);
        }
    }
}

fn texture_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    image: &TextureImage,
) -> wgpu::BindGroup {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("DPO reference model texture"),
            size: wgpu::Extent3d {
                width: image.size[0],
                height: image.size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &image.rgba,
    );
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("DPO reference model texture bindings"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
