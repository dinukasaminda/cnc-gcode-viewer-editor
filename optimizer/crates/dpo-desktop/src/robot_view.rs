//! Robot lab drawing: link meshes posed by forward kinematics, shaded and
//! depth-sorted on the egui painter, with the ground, support polygon, centre
//! of mass and contact points overlaid.
//!
//! Orthographic orbit view. World frame: X forward, Y left, Z up, millimetres.
use dpo_mesh::Mesh;
use dpo_robot::kinematics::{Frame, V3};
use dpo_robot::model::RobotModel;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RobotCamera {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub zoom: f32,
    /// Pan of the view centre along the screen's right and up, in millimetres.
    pub pan_mm: [f64; 2],
}

impl Default for RobotCamera {
    /// Front three-quarter view from the robot's left, slightly above.
    fn default() -> Self {
        Self {
            yaw_deg: 35.,
            pitch_deg: 22.,
            zoom: 1.,
            pan_mm: [0., 0.],
        }
    }
}

impl RobotCamera {
    /// Orbit by a pointer drag in points.
    pub fn orbit(&mut self, delta: egui::Vec2) {
        self.yaw_deg -= delta.x * 0.4;
        self.pitch_deg = (self.pitch_deg + delta.y * 0.4).clamp(-10., 89.);
    }

    pub fn zoom_by(&mut self, scroll: f32) {
        self.zoom = (self.zoom * (1. + scroll * 0.002)).clamp(0.2, 8.);
    }

    /// Moves the view so the scene follows a pointer drag of `delta` points
    /// in a canvas `rect` showing a robot of `radius` millimetres.
    pub fn pan(&mut self, delta: egui::Vec2, rect: Rect, radius: f64) {
        let scale = view_scale(self, rect, radius);
        self.pan_mm[0] -= delta.x as f64 / scale;
        self.pan_mm[1] += delta.y as f64 / scale;
    }
}

/// Screen points per millimetre.
fn view_scale(camera: &RobotCamera, rect: Rect, radius: f64) -> f64 {
    0.42 * rect.width().min(rect.height()) as f64 / radius.max(1.) * camera.zoom as f64
}

/// What to draw besides the robot.
#[derive(Clone, Debug, Default)]
pub struct Overlays {
    pub support: Vec<[f64; 2]>,
    /// Height of the ground the support polygon lies on.
    pub ground_z: f64,
    pub com: Option<V3>,
    pub contacts: Vec<V3>,
    pub stable: bool,
}

/// View transform: world → (right, depth, up) in a camera orbiting `target`.
struct View {
    target: V3,
    right: V3,
    up: V3,
    forward: V3,
    scale: f64,
    center: Pos2,
}

impl View {
    fn new(camera: &RobotCamera, rect: Rect, target: V3, radius: f64) -> Self {
        let (sy, cy) = (camera.yaw_deg as f64).to_radians().sin_cos();
        let (sp, cp) = (camera.pitch_deg as f64).to_radians().sin_cos();
        // The camera sits at yaw/pitch around the target and looks at it.
        let forward = [-cp * cy, -cp * sy, -sp];
        let right = [-sy, cy, 0.];
        let up = [-sp * cy, -sp * sy, cp];
        let [px, py] = camera.pan_mm;
        let target = [
            target[0] + right[0] * px + up[0] * py,
            target[1] + right[1] * px + up[1] * py,
            target[2] + right[2] * px + up[2] * py,
        ];
        Self {
            target,
            right,
            up,
            forward,
            scale: view_scale(camera, rect, radius),
            center: rect.center(),
        }
    }

    /// View-space (right, depth, up) of a world point; depth grows away.
    fn view(&self, p: V3) -> V3 {
        let d = sub(p, self.target);
        [dot(d, self.right), dot(d, self.forward), dot(d, self.up)]
    }

    fn screen(&self, v: V3) -> Pos2 {
        Pos2::new(
            self.center.x + (v[0] * self.scale) as f32,
            self.center.y - (v[2] * self.scale) as f32,
        )
    }

    fn project(&self, p: V3) -> Pos2 {
        self.screen(self.view(p))
    }
}

fn link_color(model: &RobotModel, index: usize) -> [f32; 3] {
    let c = model.links[index].color.unwrap_or([180, 190, 200]);
    c.map(|v| v as f32 / 255.)
}

/// A posed robot to draw: link meshes (link frames), their world frames, and
/// the point and radius the view centres on.
pub struct Scene<'a> {
    pub model: &'a RobotModel,
    pub meshes: &'a [Mesh],
    pub frames: &'a [Frame],
    pub target: V3,
    pub radius: f64,
    pub overlays: &'a Overlays,
    /// Per link: each triangle's material colour (empty: the link colour).
    pub triangle_colors: &'a [Vec<[u8; 3]>],
    /// The world around the robot (replaces the ground grid).
    pub world: Option<&'a [WorldTriangle]>,
}

/// One triangle of the world, in world millimetres.
#[derive(Clone, Copy, Debug)]
pub struct WorldTriangle {
    pub points: [V3; 3],
    pub color: [u8; 3],
}

/// Paints `scene` into `rect`.
pub fn paint(painter: &egui::Painter, rect: Rect, camera: &RobotCamera, scene: &Scene) {
    let Scene {
        model,
        meshes,
        frames,
        target,
        radius,
        overlays,
        triangle_colors,
        world,
    } = *scene;
    let view = View::new(camera, rect, target, radius);
    // Flat-shaded triangles, farthest first.
    let mut triangles: Vec<(f64, [Pos2; 3], Color32)> = Vec::new();
    // Light from the viewer's upper left, in view space (right, depth, up).
    let light = normalize([-0.4, -0.7, 0.6]);
    match world {
        Some(world) => {
            for t in world {
                let color = t.color.map(|v| v as f32 / 255.);
                let [a, b, c] = t.points.map(|p| view.view(p));
                triangles.push(shaded([a, b, c], color, light, &view));
            }
        }
        None => paint_ground(painter, &view, target, radius),
    }
    for (index, (mesh, frame)) in meshes.iter().zip(frames).enumerate() {
        let color = link_color(model, index);
        let per_triangle = triangle_colors
            .get(index)
            .filter(|c| c.len() == mesh.triangles.len());
        let points: Vec<V3> = mesh
            .vertices_mm
            .iter()
            .map(|v| view.view(frame.point(*v)))
            .collect();
        for (n, t) in mesh.triangles.iter().enumerate() {
            let color = per_triangle.map_or(color, |c| c[n].map(|v| v as f32 / 255.));
            triangles.push(shaded(t.map(|i| points[i]), color, light, &view));
        }
    }
    triangles.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut mesh = egui::Mesh::default();
    for (_, [a, b, c], fill) in triangles {
        let base = mesh.vertices.len() as u32;
        for p in [a, b, c] {
            mesh.colored_vertex(p, fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(Shape::mesh(mesh));
    paint_overlays(painter, &view, overlays);
}

/// A view-space triangle's depth, screen points and flat-shaded colour.
fn shaded(t: [V3; 3], color: [f32; 3], light: V3, view: &View) -> (f64, [Pos2; 3], Color32) {
    let [a, b, c] = t;
    let normal = normalize(cross(sub(b, a), sub(c, a)));
    let shade = 0.32 + 0.68 * dot(normal, light).abs() as f32;
    let fill = Color32::from_rgb(
        (color[0] * shade * 255.) as u8,
        (color[1] * shade * 255.) as u8,
        (color[2] * shade * 255.) as u8,
    );
    ((a[1] + b[1] + c[1]) / 3., t.map(|p| view.screen(p)), fill)
}

fn paint_ground(painter: &egui::Painter, view: &View, target: V3, radius: f64) {
    let step = if radius > 150. { 50. } else { 20. };
    let extent = (radius * 1.6 / step).ceil() * step;
    let stroke = Stroke::new(1., Color32::from_rgba_unmultiplied(120, 140, 160, 60));
    let (cx, cy) = (
        (target[0] / step).round() * step,
        (target[1] / step).round() * step,
    );
    let mut k = -extent;
    while k <= extent + 1e-9 {
        let lines = [
            ([cx + k, cy - extent, 0.], [cx + k, cy + extent, 0.]),
            ([cx - extent, cy + k, 0.], [cx + extent, cy + k, 0.]),
        ];
        for (a, b) in lines {
            painter.line_segment([view.project(a), view.project(b)], stroke);
        }
        k += step;
    }
}

fn paint_overlays(painter: &egui::Painter, view: &View, overlays: &Overlays) {
    let green = if overlays.stable {
        Color32::from_rgb(90, 220, 130)
    } else {
        Color32::from_rgb(255, 120, 90)
    };
    if overlays.support.len() >= 2 {
        let mut points: Vec<Pos2> = overlays
            .support
            .iter()
            .map(|p| view.project([p[0], p[1], overlays.ground_z]))
            .collect();
        points.push(points[0]);
        painter.add(Shape::line(points, Stroke::new(2., green)));
    }
    for contact in &overlays.contacts {
        painter.circle_filled(view.project(*contact), 3.5, Color32::from_rgb(250, 210, 80));
    }
    if let Some(com) = overlays.com {
        let ground = view.project([com[0], com[1], overlays.ground_z]);
        let point = view.project(com);
        painter.line_segment(
            [point, ground],
            Stroke::new(1., Color32::from_rgb(255, 90, 90)),
        );
        painter.circle_filled(point, 5., Color32::from_rgb(255, 80, 80));
        painter.circle_stroke(ground, 5., Stroke::new(2., Color32::from_rgb(255, 80, 80)));
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(a: V3) -> V3 {
    let n = dot(a, a).sqrt();
    if n > 0. {
        [a[0] / n, a[1] / n, a[2] / n]
    } else {
        [0., 0., 1.]
    }
}
