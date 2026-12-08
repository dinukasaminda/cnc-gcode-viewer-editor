use crate::scene::{Scene, MAX_DISPLAY_TRIANGLES};
use dpo_core::{
    BodyFeature, Bounds, LengthUnit, MeshFormat, Project, RegionMask, RegionMode, SourceAsset,
    DEFAULT_BOUNDARY_TOLERANCE_MM, SCHEMA_VERSION,
};
use dpo_io::{import_bytes, import_file_with_units, ImportLimits};
use dpo_mesh::bodies::FeatureReport;
use dpo_mesh::{inspect, Mesh, MeshReport};
use dpo_optimize::orientation::ManualOrientation;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub enum Input {
    File(PathBuf, Option<LengthUnit>),
    Demo,
}

/// The geometry later stages start from: the source as imported, optionally
/// with added/cut bodies (Model → Bodies, source frame), then optionally rotated
/// to rest on the bed (Model → Orientation). Without bodies the triangle order
/// matches the source.
#[derive(Clone)]
pub struct Replacement {
    pub mesh: Arc<Mesh>,
    pub bounds: Bounds,
}

pub struct Base {
    /// Validated topology geometry in the source frame; source bytes stay immutable.
    pub replacement: Option<Replacement>,
    pub orientation: ManualOrientation,
    /// base = rotation · source + translation_mm
    pub rotation: [[f64; 3]; 3],
    pub translation_mm: [f64; 3],
    pub mesh: Arc<Mesh>,
    pub scene: Arc<Scene>,
    pub geometry_sha256: String,
    /// Bodies applied in the source frame before orientation, in order.
    pub bodies: Vec<BodyFeature>,
    /// Source-frame geometry with the bodies applied; `None` without bodies.
    pub body_mesh: Option<Arc<Mesh>>,
    pub body_reports: Vec<FeatureReport>,
    /// Hash of the source-frame geometry (with bodies) the orientation applies to.
    pub frame_sha256: String,
}

impl Base {
    fn identity(mesh: &Arc<Mesh>, scene: &Arc<Scene>, geometry_sha256: &str) -> Self {
        Self {
            replacement: None,
            orientation: ManualOrientation::default(),
            rotation: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            translation_mm: [0.; 3],
            mesh: mesh.clone(),
            scene: scene.clone(),
            geometry_sha256: geometry_sha256.to_owned(),
            bodies: Vec::new(),
            body_mesh: None,
            body_reports: Vec::new(),
            frame_sha256: geometry_sha256.to_owned(),
        }
    }

    /// Bodies changed the geometry; source triangle indices no longer apply.
    pub fn modified(&self) -> bool {
        self.replacement.is_some() || !self.bodies.is_empty()
    }

    /// A rotated copy is in use; identity orientations share the source mesh.
    pub fn oriented(&self) -> bool {
        !self.orientation.is_identity()
    }

    /// Source-frame point in base coordinates.
    pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| {
            (0..3).map(|k| self.rotation[i][k] * p[k]).sum::<f64>() + self.translation_mm[i]
        })
    }
}

/// Inputs for building a base on a worker without borrowing the model.
pub struct OrientTask {
    mesh: Arc<Mesh>,
    scene: Arc<Scene>,
    pub geometry_sha256: String,
    bodies: Vec<BodyFeature>,
    replacement: Option<Replacement>,
    /// Already computed source-frame body geometry for `bodies`, if any.
    frame: Option<(Arc<Mesh>, Vec<FeatureReport>)>,
}

impl OrientTask {
    /// Keeps the model's current bodies (and their computed geometry).
    pub fn new(model: &Model) -> Self {
        Self {
            mesh: model.mesh.clone(),
            scene: model.scene.clone(),
            geometry_sha256: model.geometry_sha256.clone(),
            bodies: model.base.bodies.clone(),
            replacement: model.base.replacement.clone(),
            frame: model
                .base
                .body_mesh
                .clone()
                .map(|mesh| (mesh, model.base.body_reports.clone())),
        }
    }

    /// Replaces the bodies; their geometry is computed by `run`.
    pub fn with_bodies(model: &Model, bodies: Vec<BodyFeature>) -> Self {
        Self {
            bodies,
            frame: None,
            ..Self::new(model)
        }
    }

    /// Replace only the generated base, keeping original source ownership intact.
    pub fn with_replacement(model: &Model, replacement: Option<Replacement>) -> Self {
        Self {
            replacement,
            bodies: Vec::new(),
            frame: None,
            ..Self::new(model)
        }
    }

    pub fn run_replacement(
        mut self,
        replacement: Option<Replacement>,
        orientation: ManualOrientation,
        cancel: &AtomicBool,
    ) -> Result<Base, String> {
        self.replacement = replacement;
        self.run(orientation, cancel)
    }

    /// `orientation` turned about Z so the footprint is square to X/Y.
    pub fn squared(&self, orientation: ManualOrientation) -> Result<ManualOrientation, String> {
        let mesh = self.frame.as_ref().map_or(&self.mesh, |(mesh, _)| mesh);
        dpo_optimize::footprint::square_to_axes(mesh, orientation).map_err(|e| e.to_string())
    }

    /// Applies the bodies (source frame), then the orientation. Without bodies,
    /// identity reuses the source; other orientations rotate and rest on the bed.
    pub fn run(&self, orientation: ManualOrientation, cancel: &AtomicBool) -> Result<Base, String> {
        if orientation.is_identity() && self.bodies.is_empty() && self.replacement.is_none() {
            return Ok(Base::identity(
                &self.mesh,
                &self.scene,
                &self.geometry_sha256,
            ));
        }
        checkpoint(cancel)?;
        let input = self
            .replacement
            .as_ref()
            .map_or(&self.mesh, |replacement| &replacement.mesh);
        let (frame, reports) = match (&self.frame, self.bodies.is_empty()) {
            (_, true) => (input.clone(), Vec::new()),
            (Some((mesh, reports)), false) => (mesh.clone(), reports.clone()),
            (None, false) => {
                let (mesh, reports) = dpo_mesh::bodies::apply_bodies(input, &self.bodies, || {
                    cancel.load(Ordering::Relaxed)
                })
                .map_err(|e| e.to_string())?;
                if mesh.triangles.len() > MAX_DISPLAY_TRIANGLES {
                    return Err(format!(
                        "The result has more than {MAX_DISPLAY_TRIANGLES} triangles"
                    ));
                }
                (Arc::new(mesh), reports)
            }
        };
        checkpoint(cancel)?;
        let (rotation, translation_mm, mesh) = if orientation.is_identity() {
            (
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                [0.; 3],
                frame.clone(),
            )
        } else {
            let oriented = dpo_optimize::orientation::orient(&frame, orientation)
                .map_err(|e| e.to_string())?;
            (
                oriented.rotation,
                oriented.translation_mm,
                Arc::new(oriented.mesh),
            )
        };
        checkpoint(cancel)?;
        let report = inspect(&mesh).map_err(|e| e.to_string())?;
        let scene = Scene::build_with_control(&mesh, &report, || cancel.load(Ordering::Relaxed))
            .map_err(|e| e.to_string())?;
        checkpoint(cancel)?;
        let modified = self.replacement.is_some() || !self.bodies.is_empty();
        let frame_sha256 = if modified {
            dpo_mesh::geometry_sha256(&frame)
        } else {
            self.geometry_sha256.clone()
        };
        Ok(Base {
            replacement: self.replacement.clone(),
            frame_sha256,
            orientation,
            rotation,
            translation_mm,
            geometry_sha256: dpo_mesh::geometry_sha256(&mesh),
            mesh,
            scene: Arc::new(scene),
            bodies: self.bodies.clone(),
            body_mesh: modified.then_some(frame),
            body_reports: reports,
        })
    }
}

pub struct Model {
    pub workspace: Option<dpo_io::workspace::State>,
    pub source: SourceAsset,
    pub source_bytes: Arc<[u8]>,
    pub project: Project,
    pub geometry_sha256: String,
    pub mesh: Arc<Mesh>,
    pub report: MeshReport,
    pub scene: Arc<Scene>,
    pub topology: crate::selection::Topology,
    pub base: Base,
}

impl Model {
    /// Source-frame geometry the base starts from: the source, or it with bodies.
    pub fn frame_mesh(&self) -> &Arc<Mesh> {
        self.base.body_mesh.as_ref().unwrap_or(&self.mesh)
    }

    /// The project as passed to the engine with the base geometry: unchanged for
    /// the source, face sets rebound (validation copy only) for a rotated base,
    /// and without face sets for bodied geometry, whose triangles they do not
    /// describe. The project itself is never changed.
    pub fn engine_project(&self) -> Result<Project, String> {
        if self.base.modified() {
            return Ok(self.bodied_project());
        }
        if !self.base.oriented() {
            return Ok(self.project.clone());
        }
        dpo_optimize::orientation::frame_project(&self.project, &self.mesh, &self.base.mesh)
            .map_err(|e| e.to_string())
    }

    fn bodied_project(&self) -> Project {
        let mut project = self.project.clone();
        project.face_sets.clear();
        project
    }

    /// Whether a recorded engine input still describes the current project and base.
    pub fn matches_engine_project(&self, recorded: &Project) -> bool {
        if self.base.modified() {
            return *recorded == self.bodied_project();
        }
        if self.base.oriented() {
            dpo_optimize::orientation::matches_frame(
                recorded,
                &self.project,
                &self.base.geometry_sha256,
            )
        } else {
            *recorded == self.project
        }
    }
}

fn checkpoint(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Load cancelled".into())
    } else {
        Ok(())
    }
}

pub fn load(input: Input, cancel: &AtomicBool) -> Result<Model, String> {
    checkpoint(cancel)?;
    let limits = ImportLimits {
        max_triangles: MAX_DISPLAY_TRIANGLES,
        ..Default::default()
    };
    let mut saved_rotation = None;
    let mut saved_workspace = None;
    let (mesh, source, source_bytes, project) = match input {
        Input::File(path, unit) if crate::is_project(&path) => {
            let (project, imported) =
                dpo_io::load_project_source(&path, limits).map_err(|e| e.to_string())?;
            if unit.is_some_and(|u| u != project.source.input_units) {
                return Err("Supplied units conflict with saved project units".into());
            }
            saved_rotation =
                dpo_io::load_project_orientation(&path, &project).map_err(|e| e.to_string())?;
            saved_workspace = dpo_io::workspace::load(&path).map_err(|e| e.to_string())?;
            let source = imported.source().clone();
            let bytes = imported.source_bytes().to_vec();
            (imported.mesh, source, bytes, Some(project))
        }
        Input::File(path, unit) => {
            let imported =
                import_file_with_units(&path, unit, limits).map_err(|e| e.to_string())?;
            let source = imported.source().clone();
            let bytes = imported.source_bytes().to_vec();
            (imported.mesh, source, bytes, None)
        }
        Input::Demo => {
            let bytes = include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj");
            let mesh = import_bytes(bytes, MeshFormat::Obj, LengthUnit::Millimetres, limits)
                .map_err(|e| e.to_string())?;
            let source = SourceAsset {
                original_name: "Synthetic overhang ledge".into(),
                sha256: dpo_io::sha256(bytes),
                byte_length: bytes.len() as u64,
                format: MeshFormat::Obj,
                input_units: LengthUnit::Millimetres,
            };
            (mesh, source, bytes.to_vec(), None)
        }
    };
    checkpoint(cancel)?;
    let report = inspect(&mesh).map_err(|e| e.to_string())?;
    checkpoint(cancel)?;
    let scene = Scene::build_with_control(&mesh, &report, || cancel.load(Ordering::Relaxed))
        .map_err(|e| e.to_string())?;
    checkpoint(cancel)?;
    let topology =
        crate::selection::Topology::build_with_control(&mesh, || cancel.load(Ordering::Relaxed))?;
    checkpoint(cancel)?;
    let project = project.unwrap_or_else(|| Project {
        schema_version: SCHEMA_VERSION,
        face_sets: Vec::new(),
        name: source.original_name.clone(),
        source: source.clone(),
        regions: vec![RegionMask {
            id: "original-model".into(),
            bounds_mm: report.bounds_mm,
            mode: RegionMode::FullyLocked,
            boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
            protected_features: vec![],
        }],
    });
    let geometry_sha256 = dpo_mesh::geometry_sha256(&mesh);
    let mesh = Arc::new(mesh);
    let scene = Arc::new(scene);
    let mut model = Model {
        workspace: None,
        source,
        source_bytes: source_bytes.into(),
        project,
        base: Base::identity(&mesh, &scene, &geometry_sha256),
        geometry_sha256,
        mesh,
        report,
        scene,
        topology,
    };
    let mut task = OrientTask::new(&model);
    if let Some(workspace) = saved_workspace {
        let restored = workspace
            .restore(&model.project, &model.mesh, &|| {
                cancel.load(Ordering::Relaxed)
            })
            .map_err(|e| e.to_string())?;
        task.bodies = restored.state.bodies.clone();
        task.replacement = restored
            .generated
            .map(|mesh| {
                let bounds = inspect(&mesh).map_err(|e| e.to_string())?.bounds_mm;
                Ok::<_, String>(Replacement {
                    mesh: Arc::new(mesh),
                    bounds,
                })
            })
            .transpose()?;
        task.frame = Some((Arc::new(restored.frame), restored.reports));
        model.workspace = Some(restored.state);
    }
    model.base = task.run(
        ManualOrientation {
            rotation_deg: saved_rotation.unwrap_or([0.; 3]),
        },
        cancel,
    )?;
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_and_missing_sources_fail_without_a_model() {
        assert!(load(Input::Demo, &AtomicBool::new(true))
            .err()
            .unwrap()
            .contains("cancelled"));
        assert!(load(
            Input::File(
                PathBuf::from("missing-model.obj"),
                Some(LengthUnit::Millimetres)
            ),
            &AtomicBool::new(false)
        )
        .is_err());
    }
    #[test]
    fn demo_uses_real_mesh_inspection() {
        let model = load(Input::Demo, &AtomicBool::new(false)).unwrap();
        assert_eq!(model.report.triangle_count, 20);
        assert_eq!(model.report.volume_mm3, Some(6000.));
        assert_eq!(model.scene.triangles, model.mesh.triangles);
    }

    #[test]
    fn three_mf_uses_embedded_units_in_desktop_loader() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/synthetic/cube_20mm.3mf");
        let model = load(Input::File(path, None), &AtomicBool::new(false)).unwrap();
        assert_eq!(model.source.format, MeshFormat::ThreeMf);
        assert_eq!(model.source.input_units, LengthUnit::Millimetres);
        assert_eq!(model.report.dimensions_mm, [20.; 3]);
        assert!((model.report.volume_mm3.unwrap() - 8000.).abs() < 1e-8);
    }

    #[test]
    fn file_import_converts_explicit_units_without_changing_source() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("cube.obj");
        let bytes = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");
        std::fs::write(&path, bytes).unwrap();
        let model = load(
            Input::File(path.clone(), Some(LengthUnit::Centimetres)),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(model.report.dimensions_mm, [200.; 3]);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert_eq!(model.source.sha256, dpo_io::sha256(bytes));
    }
    #[test]
    fn saved_project_survives_missing_original_and_rejects_conflicting_units() {
        let temp = tempfile::tempdir().unwrap();
        let source_path = temp.path().join("source.obj");
        let bytes = include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj");
        std::fs::write(&source_path, bytes).unwrap();
        let model = load(
            Input::File(source_path.clone(), Some(LengthUnit::Centimetres)),
            &AtomicBool::new(false),
        )
        .unwrap();
        std::fs::remove_file(&source_path).unwrap();
        let project_path = temp.path().join("preserved.dpo");
        dpo_io::save_project(&project_path, &model.project, &model.source_bytes).unwrap();
        let reopened = load(
            Input::File(project_path.clone(), None),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(reopened.project, model.project);
        assert_eq!(reopened.mesh.vertices_mm, model.mesh.vertices_mm);
        assert_eq!(reopened.source_bytes.as_ref(), bytes);
        assert!(load(
            Input::File(project_path.clone(), Some(LengthUnit::Millimetres)),
            &AtomicBool::new(false)
        )
        .err()
        .unwrap()
        .contains("conflict"));
        std::fs::write(project_path.join("source.bin"), b"changed").unwrap();
        assert!(
            load(Input::File(project_path, None), &AtomicBool::new(false))
                .err()
                .unwrap()
                .contains("integrity")
        );
    }
}
