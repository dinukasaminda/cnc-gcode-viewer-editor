//! Shared primitive-shape editor and preview vertices for Bodies and Topology.
use crate::loader::Base;
use crate::prop_renderer::PropVertex;
use dpo_core::{BodyFeature, BodyOperation, BodyShape};
use dpo_mesh::Mesh;
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Box,
    Cylinder,
    Sphere,
    HollowBox,
    HollowCylinder,
}

impl ShapeKind {
    pub const ALL: [Self; 5] = [
        Self::Box,
        Self::Cylinder,
        Self::Sphere,
        Self::HollowBox,
        Self::HollowCylinder,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Cylinder => "Cylinder",
            Self::Sphere => "Sphere",
            Self::HollowBox => "Hollow box (square tube)",
            Self::HollowCylinder => "Hollow cylinder (tube)",
        }
    }
}

/// Editable body; every shape keeps its own values when switching shapes.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDraft {
    pub name: String,
    pub kind: ShapeKind,
    pub operation: BodyOperation,
    pub size_mm: [f64; 3],
    pub diameter_mm: f64,
    pub inner_diameter_mm: f64,
    pub height_mm: f64,
    pub wall_mm: f64,
    pub center_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
}

impl Default for BodyDraft {
    fn default() -> Self {
        Self {
            name: "Body 1".into(),
            kind: ShapeKind::Box,
            operation: BodyOperation::Add,
            size_mm: [10.; 3],
            diameter_mm: 10.,
            inner_diameter_mm: 6.,
            height_mm: 10.,
            wall_mm: 2.,
            center_mm: [0.; 3],
            rotation_deg: [0.; 3],
        }
    }
}

impl BodyDraft {
    pub fn feature(&self) -> BodyFeature {
        let shape = match self.kind {
            ShapeKind::Box => BodyShape::Box {
                size_mm: self.size_mm,
            },
            ShapeKind::Cylinder => BodyShape::Cylinder {
                diameter_mm: self.diameter_mm,
                height_mm: self.height_mm,
            },
            ShapeKind::Sphere => BodyShape::Sphere {
                diameter_mm: self.diameter_mm,
            },
            ShapeKind::HollowBox => BodyShape::HollowBox {
                size_mm: self.size_mm,
                wall_mm: self.wall_mm,
            },
            ShapeKind::HollowCylinder => BodyShape::HollowCylinder {
                outer_diameter_mm: self.diameter_mm,
                inner_diameter_mm: self.inner_diameter_mm,
                height_mm: self.height_mm,
            },
        };
        BodyFeature {
            name: self.name.trim().to_owned(),
            shape,
            operation: self.operation,
            center_mm: self.center_mm,
            rotation_deg: self.rotation_deg,
        }
    }

    pub fn load(&mut self, feature: &BodyFeature) {
        self.name.clone_from(&feature.name);
        self.operation = feature.operation;
        self.center_mm = feature.center_mm;
        self.rotation_deg = feature.rotation_deg;
        match feature.shape {
            BodyShape::Box { size_mm } => {
                self.kind = ShapeKind::Box;
                self.size_mm = size_mm;
            }
            BodyShape::Cylinder {
                diameter_mm,
                height_mm,
            } => {
                self.kind = ShapeKind::Cylinder;
                (self.diameter_mm, self.height_mm) = (diameter_mm, height_mm);
            }
            BodyShape::Sphere { diameter_mm } => {
                self.kind = ShapeKind::Sphere;
                self.diameter_mm = diameter_mm;
            }
            BodyShape::HollowBox { size_mm, wall_mm } => {
                self.kind = ShapeKind::HollowBox;
                (self.size_mm, self.wall_mm) = (size_mm, wall_mm);
            }
            BodyShape::HollowCylinder {
                outer_diameter_mm,
                inner_diameter_mm,
                height_mm,
            } => {
                self.kind = ShapeKind::HollowCylinder;
                self.diameter_mm = outer_diameter_mm;
                self.inner_diameter_mm = inner_diameter_mm;
                self.height_mm = height_mm;
            }
        }
    }
}

/// One-line description of a body.
pub fn describe(feature: &BodyFeature) -> String {
    let sign = match feature.operation {
        BodyOperation::Add => "+",
        BodyOperation::Subtract => "−",
    };
    let size = match feature.shape {
        BodyShape::Box { size_mm } => format!("{}×{}×{} mm", size_mm[0], size_mm[1], size_mm[2]),
        BodyShape::Cylinder {
            diameter_mm,
            height_mm,
        } => format!("Ø{diameter_mm}×{height_mm} mm"),
        BodyShape::Sphere { diameter_mm } => format!("Ø{diameter_mm} mm"),
        BodyShape::HollowBox { size_mm, wall_mm } => format!(
            "{}×{}×{} mm, wall {wall_mm} mm",
            size_mm[0], size_mm[1], size_mm[2]
        ),
        BodyShape::HollowCylinder {
            outer_diameter_mm,
            inner_diameter_mm,
            height_mm,
        } => format!("Ø{outer_diameter_mm}/Ø{inner_diameter_mm}×{height_mm} mm"),
    };
    let [x, y, z] = feature.center_mm;
    format!(
        "{sign} {} · {} {size} at ({x}, {y}, {z})",
        feature.name,
        feature.shape.label()
    )
}

pub fn shape_fields(ui: &mut egui::Ui, draft: &mut BodyDraft) {
    let length = |ui: &mut egui::Ui, value: &mut f64, label: &str| {
        ui.add(
            egui::DragValue::new(value)
                .speed(0.1)
                .range(dpo_core::MIN_BODY_SIZE_MM..=dpo_core::MAX_BODY_SIZE_MM)
                .prefix(format!("{label} "))
                .suffix(" mm"),
        );
    };
    ui.horizontal_wrapped(|ui| match draft.kind {
        ShapeKind::Box | ShapeKind::HollowBox => {
            for (value, axis) in draft.size_mm.iter_mut().zip(["X", "Y", "Z"]) {
                length(ui, value, axis);
            }
            if draft.kind == ShapeKind::HollowBox {
                length(ui, &mut draft.wall_mm, "Wall");
            }
        }
        ShapeKind::Cylinder => {
            length(ui, &mut draft.diameter_mm, "Ø");
            length(ui, &mut draft.height_mm, "Height");
        }
        ShapeKind::Sphere => length(ui, &mut draft.diameter_mm, "Ø"),
        ShapeKind::HollowCylinder => {
            length(ui, &mut draft.diameter_mm, "Outer Ø");
            length(ui, &mut draft.inner_diameter_mm, "Inner Ø");
            length(ui, &mut draft.height_mm, "Height");
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Centre");
        for (value, axis) in draft.center_mm.iter_mut().zip(["X", "Y", "Z"]) {
            ui.add(
                egui::DragValue::new(value)
                    .speed(0.25)
                    .prefix(format!("{axis} "))
                    .suffix(" mm"),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Rotate");
        for (value, axis) in draft.rotation_deg.iter_mut().zip(["X", "Y", "Z"]) {
            ui.add(
                egui::DragValue::new(value)
                    .speed(1.)
                    .range(-360.0..=360.0)
                    .prefix(format!("{axis} "))
                    .suffix("°"),
            );
        }
    });
}

/// Flat-shaded preview vertices of a source-frame mesh in the base frame (mm).
pub fn mesh_vertices(mesh: &Mesh, base: &Base) -> Vec<PropVertex> {
    let mut vertices = Vec::with_capacity(mesh.triangles.len() * 3);
    for t in &mesh.triangles {
        let p = t.map(|v| base.point(mesh.vertices_mm[v]));
        let n = crate::scene::cross(crate::scene::sub(p[1], p[0]), crate::scene::sub(p[2], p[0]));
        let length = crate::scene::dot(n, n).sqrt().max(f64::MIN_POSITIVE);
        for (corner, q) in p.iter().enumerate() {
            let mut v = [0f32; 12];
            for i in 0..3 {
                v[i] = q[i] as f32;
                v[3 + i] = (n[i] / length) as f32;
            }
            v[6 + corner] = 1.;
            vertices.push(v);
        }
    }
    vertices
}
