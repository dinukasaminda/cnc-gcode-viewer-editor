//! Reproducible synthetic workspace for native reopen checks; no solver evidence.
use dpo_core::{
    BodyFeature, BodyOperation, BodyShape, LengthUnit, Project, RegionMask, RegionMode,
    SCHEMA_VERSION,
};
use dpo_io::workspace::{self, State, Workspace};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("provide a new .dpo output directory")?;
    let input = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/cube_20mm.obj");
    let imported = dpo_io::import_file(&input, LengthUnit::Millimetres, Default::default())?;
    let source = &imported.mesh;
    let project = Project {
        schema_version: SCHEMA_VERSION,
        name: "Synthetic saved workspace".into(),
        source: imported.source().clone(),
        face_sets: vec![],
        regions: vec![RegionMask {
            id: "Editable source".into(),
            mode: RegionMode::FullyEditable,
            bounds_mm: dpo_mesh::inspect(source)?.bounds_mm,
            boundary_tolerance_mm: 0.05,
            protected_features: vec![],
        }],
    };
    let mut generated = source.clone();
    generated.vertices_mm.iter_mut().for_each(|p| p[2] *= 0.8);
    let state = State {
        bodies: vec![BodyFeature {
            name: "Square through hole".into(),
            operation: BodyOperation::Subtract,
            shape: BodyShape::Box {
                size_mm: [4., 4., 30.],
            },
            center_mm: [10.; 3],
            rotation_deg: [0.; 3],
        }],
        ..State::default()
    };
    let (frame, _) = dpo_mesh::bodies::apply_bodies(&generated, &state.bodies, || false)?;
    let saved = Workspace::capture(
        &project,
        source,
        state,
        Some(&generated),
        dpo_mesh::geometry_sha256(&frame),
        &|| false,
    )?;
    workspace::save(
        &path,
        &project,
        imported.source_bytes(),
        Some([0., 0., 30.]),
        &saved,
        &|| false,
    )?;
    println!(
        "Saved {} triangles to {}",
        frame.triangles.len(),
        path.display()
    );
    Ok(())
}
