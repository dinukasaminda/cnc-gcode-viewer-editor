use crate::prop_renderer::{PropDraw, PropResources};
use crate::scene::{Scene, Vertex};
use eframe::egui;
use egui_wgpu::{
    wgpu::{self, util::DeviceExt},
    CallbackResources, CallbackTrait, ScreenDescriptor,
};
use std::sync::Arc;

/// Camera rows plus showroom rows; see `Uniforms` in mesh.wgsl.
const UNIFORM_ROWS: usize = 13;
/// Identity model rotation with the showroom and heatmap disabled.
pub const PLAIN_PRESENTATION: [[f32; 4]; 7] = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0.; 4],
    [0.; 4],
    [0.; 4],
    [0.; 4],
];

struct Resources {
    surface: wgpu::RenderPipeline,
    props: PropResources,
    table_pipeline: wgpu::RenderPipeline,
    table_buffer: wgpu::Buffer,
    table_vertices: u32,
    deviation_buffer: wgpu::Buffer,
    deviation: Option<Arc<Vec<f32>>>,
    cap_pipeline: wgpu::RenderPipeline,
    cap: Option<Arc<Vec<Vertex>>>,
    cap_buffer: Option<wgpu::Buffer>,
    lines: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    selection_buffer: wgpu::Buffer,
    selection: Option<Arc<Vec<u32>>>,
    bind_group: wgpu::BindGroup,
    vertex_buffer: Option<wgpu::Buffer>,
    line_buffer: Option<wgpu::Buffer>,
    scene: Option<Arc<Scene>>,
}

pub fn initialize(state: &egui_wgpu::RenderState) {
    let device = &state.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("DPO mesh shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("DPO camera layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("DPO pipeline layout"),
        bind_group_layouts: &[&layout],
        push_constant_ranges: &[],
    });
    let make_pipeline = |layout: &wgpu::PipelineLayout, topology, vertex, fragment, depth_write| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("DPO mesh pipeline"), layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader, entry_point: Some(vertex), compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32],
            }],
        },
        fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(fragment),
            compilation_options: Default::default(), targets: &[Some(state.target_format.into())] }),
        primitive: wgpu::PrimitiveState { topology, cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: depth_write, depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: Default::default(), bias: Default::default() }),
        multisample: Default::default(), multiview: None, cache: None,
    })
    };
    let triangles = wgpu::PrimitiveTopology::TriangleList;
    let main = &pipeline_layout;
    let surface = make_pipeline(main, triangles, "vs_main", "fs_main", true);
    let table_pipeline = make_pipeline(main, triangles, "vs_table", "fs_table", true);
    let cap_pipeline = make_pipeline(main, triangles, "vs_main", "fs_cap", true);
    let lines_topology = wgpu::PrimitiveTopology::LineList;
    let lines = make_pipeline(main, lines_topology, "vs_main", "fs_bounds", false);
    let props = PropResources::new(device, &state.queue, &shader, &layout, state.target_format);
    let table = table_vertices();
    let table_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("DPO showroom table"),
        contents: bytemuck::cast_slice(&table),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let deviation_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("DPO symmetry deviation per face"),
        size: (crate::scene::MAX_DISPLAY_TRIANGLES * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("DPO camera"),
        contents: bytemuck::cast_slice(&[[0_f32; 4]; UNIFORM_ROWS]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let selection_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("DPO selected source faces"),
        size: (crate::scene::MAX_DISPLAY_TRIANGLES * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("DPO camera bindings"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: selection_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: deviation_buffer.as_entire_binding(),
            },
        ],
    });
    state.renderer.write().callback_resources.insert(Resources {
        surface,
        props,
        table_pipeline,
        table_buffer,
        table_vertices: table.len() as u32,
        deviation_buffer,
        deviation: None,
        cap_pipeline,
        cap: None,
        cap_buffer: None,
        lines,
        uniform,
        selection_buffer,
        selection: None,
        bind_group,
        vertex_buffer: None,
        line_buffer: None,
        scene: None,
    });
}

pub struct MeshCallback {
    pub scene: Arc<Scene>,
    pub cap: Option<Arc<Vec<Vertex>>>,
    pub uniform: [[f32; 4]; 5],
    pub show_bounds: bool,
    pub selection: Arc<Vec<u32>>,
    pub show_selection: bool,
    /// Showroom rows from `showroom::Showroom::uniform_rows`, or `PLAIN_PRESENTATION`.
    pub presentation: [[f32; 4]; 7],
    /// Per-face colouring for the displayed scene (symmetry or overhang map).
    pub face_overlay: Option<FaceOverlay>,
    /// Display-only reference model parts, at most `prop_renderer::MAX_PROP_DRAWS`.
    pub props: Vec<PropDraw>,
    /// Offscreen renders may omit the model or table while keeping showroom lighting.
    pub show_model: bool,
    pub show_table: bool,
    /// Linear RGB replacing the default model colour (Inspection highlight).
    pub model_color: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    /// Millimetre deviation coloured against `scale` (the tolerance).
    Deviation,
    /// -1 bed contact, 0 self-supporting, (0, 1] overhang severity.
    Overhang,
    /// -1 fixed support, 0 unused, 1 loaded face.
    Loads,
}

/// One value per displayed face; uploaded once per `Arc`.
pub struct FaceOverlay {
    pub values: Arc<Vec<f32>>,
    pub scale: f32,
    pub kind: OverlayKind,
}

impl MeshCallback {
    fn showroom(&self) -> bool {
        self.presentation[3][0] > 0.5
    }
}

/// Unit cylinder: radius 1, top cap at z = 0 and side wall down to z = -1.
fn table_vertices() -> Vec<Vertex> {
    const SEGMENTS: usize = 96;
    let point = |i: usize| {
        let a = i as f32 * std::f32::consts::TAU / SEGMENTS as f32;
        (a.cos(), a.sin())
    };
    let vertex = |x: f32, y: f32, z: f32, n: [f32; 3]| [x, y, z, n[0], n[1], n[2], 0., 0., 0., -2.];
    let mut vertices = Vec::with_capacity(SEGMENTS * 9);
    for i in 0..SEGMENTS {
        let ((x0, y0), (x1, y1)) = (point(i), point(i + 1));
        let up = [0., 0., 1.];
        vertices.extend([
            vertex(0., 0., 0., up),
            vertex(x0, y0, 0., up),
            vertex(x1, y1, 0., up),
        ]);
        let (n0, n1) = ([x0, y0, 0.], [x1, y1, 0.]);
        vertices.extend([
            vertex(x0, y0, 0., n0),
            vertex(x0, y0, -1., n0),
            vertex(x1, y1, 0., n1),
            vertex(x1, y1, 0., n1),
            vertex(x0, y0, -1., n0),
            vertex(x1, y1, -1., n1),
        ]);
    }
    vertices
}

impl CallbackTrait for MeshCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let r = resources
            .get_mut::<Resources>()
            .expect("renderer initialized");
        if !r
            .scene
            .as_ref()
            .is_some_and(|scene| Arc::ptr_eq(scene, &self.scene))
        {
            let buffer = |data: &[Vertex]| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("DPO geometry"),
                    contents: bytemuck::cast_slice(data),
                    usage: wgpu::BufferUsages::VERTEX,
                })
            };
            r.vertex_buffer = Some(buffer(&self.scene.vertices));
            r.line_buffer = Some(buffer(&self.scene.bounds_lines));
            r.scene = Some(self.scene.clone());
        }
        if !r
            .selection
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &self.selection))
        {
            if !self.selection.is_empty() {
                queue.write_buffer(
                    &r.selection_buffer,
                    0,
                    bytemuck::cast_slice(&self.selection),
                );
            }
            r.selection = Some(self.selection.clone());
        }
        let same_cap = match (&r.cap, &self.cap) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same_cap {
            r.cap_buffer = self.cap.as_ref().filter(|v| !v.is_empty()).map(|vertices| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("DPO section fill"),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                })
            });
            r.cap = self.cap.clone();
        }
        if let Some(overlay) = &self.face_overlay {
            if !r
                .deviation
                .as_ref()
                .is_some_and(|d| Arc::ptr_eq(d, &overlay.values))
            {
                if !overlay.values.is_empty() {
                    queue.write_buffer(
                        &r.deviation_buffer,
                        0,
                        bytemuck::cast_slice(&overlay.values),
                    );
                }
                r.deviation = Some(overlay.values.clone());
            }
        }
        r.props.prepare(device, queue, &self.props);
        let mut uniform = [[0_f32; 4]; UNIFORM_ROWS];
        uniform[..5].copy_from_slice(&self.uniform);
        uniform[5..12].copy_from_slice(&self.presentation);
        if let Some([r, g, b]) = self.model_color {
            uniform[12] = [r, g, b, 1.];
        }
        uniform[3][2] = if self.show_selection {
            self.selection.len() as f32
        } else {
            0.
        };
        let face_count = self.scene.triangles.len();
        if let Some(overlay) = &self.face_overlay {
            uniform[10][0] = overlay.values.len().min(face_count) as f32;
            uniform[10][1] = overlay.scale;
            uniform[3][3] = match overlay.kind {
                OverlayKind::Deviation => 0.,
                OverlayKind::Overhang => 1.,
                OverlayKind::Loads => 2.,
            };
        }
        queue.write_buffer(&r.uniform, 0, bytemuck::cast_slice(&uniform));
        vec![]
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let r = resources.get::<Resources>().expect("renderer initialized");
        pass.set_bind_group(0, &r.bind_group, &[]);
        if self.show_table && self.showroom() {
            pass.set_pipeline(&r.table_pipeline);
            pass.set_vertex_buffer(0, r.table_buffer.slice(..));
            pass.draw(0..r.table_vertices, 0..1);
        }
        r.props.paint(pass, &self.props);
        if !self.show_model {
            return;
        }
        pass.set_pipeline(&r.surface);
        pass.set_vertex_buffer(0, r.vertex_buffer.as_ref().unwrap().slice(..));
        pass.draw(0..self.scene.vertices.len() as u32, 0..1);
        if let (Some(vertices), Some(buffer)) = (&r.cap, &r.cap_buffer) {
            pass.set_pipeline(&r.cap_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..vertices.len() as u32, 0..1);
        }
        if self.show_bounds {
            pass.set_pipeline(&r.lines);
            pass.set_vertex_buffer(0, r.line_buffer.as_ref().unwrap().slice(..));
            pass.draw(0..self.scene.bounds_lines.len() as u32, 0..1);
        }
    }
}
