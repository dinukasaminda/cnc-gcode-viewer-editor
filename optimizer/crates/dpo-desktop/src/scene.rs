use crate::pick_index::{PickIndex, Ray};
use dpo_core::ValidationError;
use dpo_mesh::{Mesh, MeshReport};

pub const MAX_DISPLAY_TRIANGLES: usize = 250_000;
pub type Vertex = [f32; 10]; // position, normal, barycentric coordinates, face index

pub struct Scene {
    /// Half extents in normalized viewport coordinates.
    pub half_extent: [f32; 3],
    /// Source-frame millimetre centre and scale of the normalized display copy.
    pub center_mm: [f64; 3],
    pub scale_mm: f64,
    /// Normalized radius around the vertical axis and around the origin.
    pub footprint_radius: f32,
    pub bounding_radius: f32,
    pub vertices: Vec<Vertex>,
    pub bounds_lines: Vec<Vertex>,
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[usize; 3]>,
    picking: PickIndex,
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn face_info(mesh: &Mesh, index: usize) -> ([f64; 3], f64) {
    let [a, b, c] = mesh.triangles[index].map(|i| mesh.vertices_mm[i]);
    let normal = cross(sub(b, a), sub(c, a));
    let length = dot(normal, normal).sqrt();
    (
        if length > 0. {
            normal.map(|v| v / length)
        } else {
            [0.; 3]
        },
        length / 2.,
    )
}

impl Scene {
    /// Nearest face and ray parameter in normalized display space.
    pub(crate) fn cast(&self, ray: &Ray) -> Option<(usize, f64)> {
        let pick = self.picking.pick(&self.positions, &self.triangles, ray);
        pick.face.map(|face| (face, pick.distance))
    }

    pub fn build(mesh: &Mesh, report: &MeshReport) -> Result<Self, ValidationError> {
        Self::build_with_control(mesh, report, || false)
    }

    /// Prepare immutable display data on a worker, observing cancellation between batches.
    pub fn build_with_control(
        mesh: &Mesh,
        report: &MeshReport,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<Self, ValidationError> {
        let checkpoint = |cancelled: &mut dyn FnMut() -> bool| {
            if cancelled() {
                Err(ValidationError("Scene preparation cancelled".into()))
            } else {
                Ok(())
            }
        };
        checkpoint(&mut cancelled)?;
        mesh.validate()?;
        if mesh.triangles.len() > MAX_DISPLAY_TRIANGLES {
            return Err(ValidationError(format!(
                "viewer limit is {MAX_DISPLAY_TRIANGLES} triangles; use the CLI for larger models"
            )));
        }
        let size = report.bounds_mm.size();
        let scale = size.into_iter().fold(0., f64::max) / 2.;
        if scale <= 0. || !scale.is_finite() {
            return Err(ValidationError("model has no displayable extent".into()));
        }
        let center: [f64; 3] = std::array::from_fn(|i| report.bounds_mm.min[i] + size[i] / 2.);
        let mut positions = Vec::with_capacity(mesh.vertices_mm.len());
        for (index, vertex) in mesh.vertices_mm.iter().enumerate() {
            if index % 1024 == 0 {
                checkpoint(&mut cancelled)?;
            }
            positions.push(std::array::from_fn(|i| {
                ((vertex[i] - center[i]) / scale) as f32
            }));
        }
        if positions.iter().flatten().any(|v| !v.is_finite()) {
            return Err(ValidationError(
                "model coordinate range cannot be represented in the viewport".into(),
            ));
        }
        let picking = PickIndex::build(&positions, &mesh.triangles, &mut cancelled)?;
        let mut vertices = Vec::with_capacity(mesh.triangles.len() * 3);
        for (face, triangle) in mesh.triangles.iter().enumerate() {
            if face % 1024 == 0 {
                checkpoint(&mut cancelled)?;
            }
            let (normal, _) = face_info(mesh, face);
            for (corner, index) in triangle.iter().enumerate() {
                let p = positions[*index];
                let mut v = [
                    p[0],
                    p[1],
                    p[2],
                    normal[0] as f32,
                    normal[1] as f32,
                    normal[2] as f32,
                    0.,
                    0.,
                    0.,
                    face as f32,
                ];
                v[6 + corner] = 1.;
                vertices.push(v);
            }
        }
        let (footprint_radius, bounding_radius) =
            positions.iter().fold((0_f32, 0_f32), |(xy, all), p| {
                let horizontal = p[0] * p[0] + p[1] * p[1];
                (xy.max(horizontal), all.max(horizontal + p[2] * p[2]))
            });
        let half: [f32; 3] = size.map(|v| (v / 2. / scale) as f32);
        let corners: Vec<[f32; 3]> = (0..8)
            .map(|bits| {
                std::array::from_fn(|i| {
                    if bits & (1 << i) == 0 {
                        -half[i]
                    } else {
                        half[i]
                    }
                })
            })
            .collect();
        let mut bounds_lines = Vec::new();
        for i in 0..8 {
            for axis in 0..3 {
                if i & (1 << axis) == 0 {
                    for p in [corners[i], corners[i | (1 << axis)]] {
                        bounds_lines.push([p[0], p[1], p[2], 0., 0., 0., 0., 0., 0., -1.]);
                    }
                }
            }
        }
        checkpoint(&mut cancelled)?;
        Ok(Self {
            half_extent: half,
            center_mm: center,
            scale_mm: scale,
            footprint_radius: footprint_radius.sqrt(),
            bounding_radius: bounding_radius.sqrt(),
            picking,
            vertices,
            bounds_lines,
            positions,
            triangles: mesh.triangles.clone(),
        })
    }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
    pub pan: [f64; 2],
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.9,
            pitch: 0.45,
            zoom: 0.68,
            pan: [0.; 2],
        }
    }
}

impl Camera {
    pub fn fit(&mut self, scene: &Scene, aspect: f64) {
        let corners: Vec<[f64; 3]> = scene
            .bounds_lines
            .iter()
            .map(|v| [v[0] as f64, v[1] as f64, v[2] as f64])
            .collect();
        self.fit_points(&corners, aspect);
    }

    /// Centres and zooms so every point lies within 82% of the viewport.
    pub fn fit_points(&mut self, points: &[[f64; 3]], aspect: f64) {
        let [right, up, _] = self.basis();
        let mut range = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        for p in points {
            for (span, axis) in range.iter_mut().zip([right, up]) {
                let v = dot(*p, axis);
                span[0] = span[0].min(v);
                span[1] = span[1].max(v);
            }
        }
        if range
            .iter()
            .any(|[lo, hi]| !(lo.is_finite() && hi.is_finite()))
        {
            return;
        }
        let [horizontal, vertical] = range.map(|[lo, hi]| (hi - lo) / 2.);
        let extent = vertical.max(horizontal / aspect.max(0.01));
        self.pan = range.map(|[lo, hi]| (lo + hi) / 2.);
        self.zoom = (0.82 / extent.max(1e-6)).clamp(0.001, 30.);
    }
    pub fn basis(&self) -> [[f64; 3]; 3] {
        let toward = [
            self.pitch.cos() * self.yaw.cos(),
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
        ];
        let right = [-self.yaw.sin(), self.yaw.cos(), 0.];
        [right, cross(toward, right), toward]
    }
    pub fn orbit(&mut self, delta: [f64; 2]) {
        self.yaw -= delta[0] * 0.008;
        self.pitch = (self.pitch + delta[1] * 0.008).clamp(-1.55, 1.55);
    }
    pub fn pan_pixels(&mut self, delta: [f64; 2], height: f64) {
        self.pan[0] -= delta[0] * 2. / height.max(1.) / self.zoom;
        self.pan[1] += delta[1] * 2. / height.max(1.) / self.zoom;
    }
    pub fn zoom_by(&mut self, delta: f64) {
        self.zoom = (self.zoom * delta.exp()).clamp(0.05, 30.);
    }

    /// Uniform rows match the shader and CPU picking projection. Depth is in 0..1.
    pub fn uniform(&self, aspect: f64, mode: u32, selected: Option<usize>) -> [[f32; 4]; 5] {
        let [right, up, toward] = self.basis();
        let aspect = aspect.max(0.01);
        let row = |v: [f64; 3], scale: f64, offset: f64| {
            [
                (v[0] * scale) as f32,
                (v[1] * scale) as f32,
                (v[2] * scale) as f32,
                offset as f32,
            ]
        };
        [
            row(right, self.zoom / aspect, -self.pan[0] * self.zoom / aspect),
            row(up, self.zoom, -self.pan[1] * self.zoom),
            row(toward, -0.125, 0.5),
            [mode as f32, selected.map_or(-1., |i| i as f32), 0., 0.],
            [0.; 4],
        ]
    }

    /// Two-sided nearest-triangle picking; ndc uses X right, Y up in [-1,1].
    pub fn pick(&self, scene: &Scene, ndc: [f64; 2], aspect: f64) -> Option<usize> {
        let ray = self.ray(ndc, aspect)?;
        scene
            .picking
            .pick(&scene.positions, &scene.triangles, &ray)
            .face
    }

    /// Picks a scene displayed as `rotation * position` (row-major, about the origin).
    pub fn pick_posed(
        &self,
        scene: &Scene,
        ndc: [f64; 2],
        aspect: f64,
        rotation: &[[f64; 3]; 3],
    ) -> Option<usize> {
        let ray = self.posed_ray(ndc, aspect, rotation)?;
        scene.cast(&ray).map(|(face, _)| face)
    }

    /// Viewport ray expressed in the unrotated normalized model frame.
    pub(crate) fn posed_ray(
        &self,
        ndc: [f64; 2],
        aspect: f64,
        rotation: &[[f64; 3]; 3],
    ) -> Option<Ray> {
        let ray = self.ray(ndc, aspect)?;
        let inverse =
            |v: [f64; 3]| std::array::from_fn(|j| (0..3).map(|k| rotation[k][j] * v[k]).sum());
        Some(Ray {
            origin: inverse(ray.origin),
            direction: inverse(ray.direction),
        })
    }

    fn ray(&self, ndc: [f64; 2], aspect: f64) -> Option<Ray> {
        if !aspect.is_finite() || aspect <= 0. || !self.zoom.is_finite() || self.zoom <= 0. {
            return None;
        }
        let [right, up, toward] = self.basis();
        let x = ndc[0] * aspect / self.zoom + self.pan[0];
        let y = ndc[1] / self.zoom + self.pan[1];
        Some(Ray {
            origin: std::array::from_fn(|i| right[i] * x + up[i] * y + toward[i] * 4.),
            direction: toward.map(|v| -v),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpo_core::{LengthUnit, MeshFormat};
    fn cube() -> Mesh {
        dpo_io::import_bytes(
            include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
            MeshFormat::Obj,
            LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .unwrap()
    }

    #[test]
    fn normalization_preserves_source_and_produces_bounded_gpu_geometry() {
        let mesh = cube();
        let before = mesh.vertices_mm.clone();
        let scene = Scene::build(&mesh, &dpo_mesh::inspect(&mesh).unwrap()).unwrap();
        assert_eq!(mesh.vertices_mm, before);
        assert_eq!(scene.vertices.len(), 36);
        assert_eq!(scene.bounds_lines.len(), 24);
        assert!(scene.positions.iter().flatten().all(|v| v.abs() <= 1.));
        assert!(scene
            .vertices
            .iter()
            .all(|v| (v[3..6].iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-6));
    }

    #[test]
    fn picking_selects_nearest_front_surface_and_misses_outside() {
        let mesh = cube();
        let scene = Scene::build(&mesh, &dpo_mesh::inspect(&mesh).unwrap()).unwrap();
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Camera::default()
        };
        let face = camera.pick(&scene, [0.01, 0.02], 1.).unwrap();
        assert!(mesh.triangles[face]
            .iter()
            .all(|i| mesh.vertices_mm[*i][0] == 20.));
        assert!(camera.pick(&scene, [0.99, 0.99], 1.).is_none());
        let panned = Camera {
            pan: [0.2, 0.3],
            ..camera
        };
        assert!(panned
            .pick(&scene, [-0.2 * camera.zoom, -0.3 * camera.zoom], 1.)
            .is_some());
    }

    #[test]
    fn camera_basis_and_controls_stay_finite_at_extremes() {
        let mut camera = Camera::default();
        camera.orbit([1000., 1000.]);
        camera.zoom_by(10000.);
        assert_eq!(camera.zoom, 30.);
        camera.zoom_by(-10000.);
        assert_eq!(camera.zoom, 0.05);
        camera.pan_pixels([100., 100.], 0.);
        let [r, u, t] = camera.basis();
        assert!(dot(r, u).abs() < 1e-12 && dot(r, t).abs() < 1e-12 && dot(u, t).abs() < 1e-12);
        assert!(camera
            .uniform(0., 0, None)
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }

    #[test]
    fn scene_cancellation_preserves_source_and_rebuilds_successfully() {
        let mesh = cube();
        let original = mesh.vertices_mm.clone();
        let report = dpo_mesh::inspect(&mesh).expect("valid cube");
        for stop_at in [1, 2, 4, 6, 8] {
            let mut checkpoints = 0;
            let result = Scene::build_with_control(&mesh, &report, || {
                checkpoints += 1;
                checkpoints == stop_at
            });
            assert!(result
                .err()
                .expect("scene preparation cancels")
                .to_string()
                .contains("cancelled"));
            assert_eq!(checkpoints, stop_at);
        }
        assert_eq!(mesh.vertices_mm, original);
        let scene = Scene::build(&mesh, &report).expect("rebuild after cancellation");
        assert!(Camera::default().pick(&scene, [0., 0.], 1.).is_some());
    }

    #[test]
    fn indexed_camera_picks_match_linear_across_views_zoom_and_pan() {
        let mesh = cube();
        let scene = Scene::build(&mesh, &dpo_mesh::inspect(&mesh).expect("cube report"))
            .expect("cube scene");
        for yaw in [-3., -1.5, 0., 1.5] {
            for pitch in [
                -std::f64::consts::FRAC_PI_2,
                -0.3,
                0.,
                std::f64::consts::FRAC_PI_2,
            ] {
                for aspect in [0.2, 1., 3.] {
                    for zoom in [0.05, 1., 30.] {
                        let camera = Camera {
                            yaw,
                            pitch,
                            zoom,
                            pan: [0.2, -0.3],
                        };
                        for ndc in [[0., 0.], [-0.1, 0.2], [0.3, -0.7], [-1., 1.]] {
                            let ray = camera.ray(ndc, aspect).expect("finite projection");
                            assert_eq!(
                                camera.pick(&scene, ndc, aspect),
                                crate::pick_index::linear_pick(
                                    &scene.positions,
                                    &scene.triangles,
                                    &ray
                                )
                            );
                        }
                    }
                }
            }
        }
        for aspect in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(Camera::default().pick(&scene, [0., 0.], aspect), None);
        }
    }

    #[test]
    fn posed_picking_follows_the_display_rotation() {
        let mesh = cube();
        let scene = Scene::build(&mesh, &dpo_mesh::inspect(&mesh).unwrap()).unwrap();
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Camera::default()
        };
        let identity = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for ndc in [[0.01, 0.02], [0.2, -0.1], [0.99, 0.99]] {
            assert_eq!(
                camera.pick_posed(&scene, ndc, 1., &identity),
                camera.pick(&scene, ndc, 1.)
            );
        }
        // A quarter turn about Z shows the original -Y face towards a +X camera.
        let quarter = [[0., -1., 0.], [1., 0., 0.], [0., 0., 1.]];
        let face = camera
            .pick_posed(&scene, [0.01, 0.02], 1., &quarter)
            .expect("rotated cube is hit");
        assert!(mesh.triangles[face]
            .iter()
            .all(|i| mesh.vertices_mm[*i][1] == 0.));
    }

    #[test]
    fn fit_points_centres_an_offset_composition() {
        let mut camera = Camera {
            yaw: -std::f64::consts::FRAC_PI_2,
            pitch: 0.,
            ..Camera::default()
        };
        camera.fit_points(&[[0., 0., 1.], [0., 0., -3.], [1., 0., 0.]], 1.);
        assert!((camera.pan[1] + 1.).abs() < 1e-12, "vertical centre");
        assert!((camera.zoom - 0.41).abs() < 1e-12);
        let before = camera;
        camera.fit_points(&[], 1.);
        assert_eq!(camera.zoom, before.zoom);
    }

    #[test]
    fn fit_keeps_all_bounds_inside_wide_and_narrow_viewports() {
        let mesh = cube();
        let scene = Scene::build(&mesh, &dpo_mesh::inspect(&mesh).unwrap()).unwrap();
        for aspect in [0.2, 0.5, 1., 3.] {
            let mut camera = Camera::default();
            camera.fit(&scene, aspect);
            let uniforms = camera.uniform(aspect, 0, None);
            for vertex in &scene.bounds_lines {
                for row in &uniforms[..2] {
                    let clip =
                        row[0] * vertex[0] + row[1] * vertex[1] + row[2] * vertex[2] + row[3];
                    assert!(clip.abs() < 0.821);
                }
            }
        }
    }
}

#[cfg(test)]
mod display_limit_tests {
    use super::*;
    use dpo_mesh::ObjectGroup;

    // A generated indexed plane exercises the actual display limit without bundling a large asset.
    #[test]
    fn full_display_budget_builds_picks_and_rejects_one_extra_triangle() {
        let (nx, ny) = (500, 250);
        let mut mesh = Mesh {
            vertices_mm: Vec::new(),
            triangles: Vec::new(),
            objects: Vec::new(),
        };
        for y in 0..=ny {
            for x in 0..=nx {
                mesh.vertices_mm.push([x as f64, y as f64, 0.]);
            }
        }
        for y in 0..ny {
            for x in 0..nx {
                let a = y * (nx + 1) + x;
                mesh.triangles.push([a, a + 1, a + nx + 2]);
                mesh.triangles.push([a, a + nx + 2, a + nx + 1]);
            }
        }
        mesh.objects.push(ObjectGroup {
            name: "display-limit-plane".into(),
            first_triangle: 0,
            triangle_count: mesh.triangles.len(),
        });
        assert_eq!(mesh.triangles.len(), MAX_DISPLAY_TRIANGLES);
        let report = dpo_mesh::inspect(&mesh).unwrap();
        let topology = crate::selection::Topology::build(&mesh).unwrap();
        let selected = topology
            .grow(0, crate::selection::Tool::Shell, 15.)
            .unwrap();
        assert_eq!(selected.len(), MAX_DISPLAY_TRIANGLES);

        assert!(
            report.volume_mm3.is_none(),
            "open plane must not claim solid volume"
        );
        let scene = Scene::build(&mesh, &report).unwrap();
        assert_eq!(scene.vertices.len(), 3 * MAX_DISPLAY_TRIANGLES);
        assert_eq!(scene.positions.len(), (nx + 1) * (ny + 1));
        assert!(scene.vertices.iter().flatten().all(|v| v.is_finite()));
        let mut camera = Camera {
            pitch: std::f64::consts::FRAC_PI_2,
            ..Camera::default()
        };
        camera.fit(&scene, 1.);
        assert!(camera.pick(&scene, [0.013, 0.017], 1.).is_some());
        assert!(camera.pick(&scene, [0.99, 0.99], 1.).is_none());
        let rays: Vec<_> = (0..64)
            .map(|i| {
                let x = -0.79 + (i % 8) as f64 * 0.22;
                let y = -0.37 + (i / 8) as f64 * 0.10;
                camera.ray([x, y], 1.).expect("valid grid projection")
            })
            .collect();
        let started = std::time::Instant::now();
        let indexed: Vec<_> = rays
            .iter()
            .map(|ray| scene.picking.pick(&scene.positions, &scene.triangles, ray))
            .collect();
        let indexed_time = started.elapsed();
        let started = std::time::Instant::now();
        let reference: Vec<_> = rays
            .iter()
            .map(|ray| crate::pick_index::linear_pick(&scene.positions, &scene.triangles, ray))
            .collect();
        let linear_time = started.elapsed();
        for (hit, reference) in indexed.iter().zip(reference) {
            assert_eq!(
                hit.face, reference,
                "display-budget pick must match linear traversal"
            );
            assert!(
                hit.triangle_tests <= 64,
                "grid query should visit local leaves only: {} tests",
                hit.triangle_tests
            );
        }
        let miss = scene.picking.pick(
            &scene.positions,
            &scene.triangles,
            &camera.ray([0.99, 0.99], 1.).expect("valid miss"),
        );
        assert_eq!(
            miss.triangle_tests, 0,
            "off-model picks reject at the bounds"
        );
        assert_eq!(miss.bounds_tests, 1);
        eprintln!("250,000-triangle grid, 64 rays: indexed {:?}; linear {:?}; max triangle tests {}; max bounds tests {}", indexed_time, linear_time, indexed.iter().map(|p| p.triangle_tests).max().expect("64 queries"), indexed.iter().map(|p| p.bounds_tests).max().expect("64 queries"));
        mesh.triangles.push(mesh.triangles[0]);
        mesh.objects[0].triangle_count += 1;
        assert!(Scene::build(&mesh, &report)
            .err()
            .unwrap()
            .to_string()
            .contains("viewer limit"));
    }
}
