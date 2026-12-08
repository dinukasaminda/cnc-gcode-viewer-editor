//! Structural Analysis → Topology: load-case driven generative variants and export.
use super::Harness;
use crate::loader::Input;
use dpo_core::{FaceSet, LengthUnit, Load, LoadCase, LoadKind};

/// The 20 mm cube with "Wall" (x = 0) fixed and 10 N down on "Tip" (x = 20).
pub(super) fn loaded_cube() -> Harness {
    let mut h = Harness::new();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/cube_20mm.obj");
    let ctx = h.ctx.clone();
    h.app
        .start_load_now(Input::File(path, Some(LengthUnit::Millimetres)), &ctx);
    h.wait_job();
    let model = h.app.model.as_mut().expect("cube");
    let mesh = model.mesh.clone();
    for (name, x) in [("Wall", 0.), ("Tip", 20.)] {
        model.project.face_sets.push(FaceSet {
            name: name.into(),
            geometry_sha256: model.geometry_sha256.clone(),
            triangle_count: mesh.triangles.len() as u32,
            faces: (0..mesh.triangles.len() as u32)
                .filter(|f| {
                    mesh.triangles[*f as usize]
                        .iter()
                        .all(|v| mesh.vertices_mm[*v][0] == x)
                })
                .collect(),
        });
    }
    h.app.loads.cases.push(LoadCase {
        fixed: vec!["Wall".into()],
        loads: vec![Load {
            face_set: "Tip".into(),
            applied: LoadKind::Force {
                newtons: [0., 0., -10.],
            },
        }],
        ..LoadCase::new("Tip load")
    });
    h.click_text("4  Structural analysis");
    h.tool("Topology");
    h
}

#[test]
fn generative_variants_meet_their_fractions_show_and_export() {
    let mut h = loaded_cube();
    h.app.topology.settings.voxel_mm = 2.;
    h.app.topology.settings.max_iterations = 4;
    h.frame(vec![]);
    h.scroll_to("Single result", -1.);
    h.click_text("Single result");
    h.click_text("Generative: target ±10 % material");
    h.scroll_to("Optimize", -1.);
    h.click_text("Optimize");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let result = h.app.topology.result.as_ref().expect("variants");
    let fractions: Vec<f64> = result.variants.iter().map(|v| v.fraction).collect();
    assert_eq!(fractions, [0.2, 0.3, 0.4]);
    assert_eq!(h.app.topology.selected, 1, "the target is shown first");
    for variant in &result.variants {
        let o = &variant.outcome;
        assert!(
            (o.volume_fraction - variant.fraction).abs() < 0.01,
            "{}",
            o.volume_fraction
        );
        assert_eq!(o.grid.cells, [10, 10, 10]);
    }
    // More material is stiffer for the same load.
    let compliance: Vec<f64> = result
        .variants
        .iter()
        .map(|v| v.outcome.compliance_nmm)
        .collect();
    assert!(
        compliance[0] > compliance[1] && compliance[1] > compliance[2],
        "{compliance:?}"
    );
    let o = &result.variants[1].outcome;
    let label = format!(
        "30 % material · compliance {:.4} N·mm · max displacement {:.4} mm · {:.0} mm³ · {} iterations (iteration limit)",
        o.compliance_nmm, o.max_displacement_mm, o.solid_volume_mm3, o.iterations
    );
    let triangles = o.mesh.triangles.len();
    h.scroll_to(&label, -1.);
    let scene = h.app.model.as_ref().expect("model").base.scene.clone();
    assert_eq!(
        h.app.topology_draws(&scene).len(),
        1,
        "the orange result is drawn"
    );
    h.scroll_to("Hide model", -1.);
    h.click_text("Hide model");
    assert!(h.app.topology_hides_model());
    h.click_text("1  Model");
    assert!(!h.app.topology_hides_model(), "only in Structural Analysis");

    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("topology.3mf");
    let ctx = h.ctx.clone();
    h.app.export_topology_3mf(path.clone(), &ctx);
    h.wait_job();
    let imported =
        dpo_io::import_file_with_units(&path, None, Default::default()).expect("reimport");
    assert_eq!(imported.source().input_units, LengthUnit::Millimetres);
    assert_eq!(imported.mesh.triangles.len(), triangles);
}

#[test]
fn optimizing_needs_a_load_case_and_keep_regions_are_listed() {
    let mut h = loaded_cube();
    h.app.loads.cases.clear();
    h.frame(vec![]);
    h.scroll_to(
        "Define a load case first (Loads tool): fixed faces and loads on saved face sets.",
        -1.,
    );
    let ctx = h.ctx.clone();
    h.app.start_topology(&ctx);
    h.frame(vec![]);
    assert!(h.app.pending.is_none());
    assert!(h
        .app
        .error
        .as_deref()
        .is_some_and(|e| e.contains("load case")));
    h.scroll_to("Keep regions · 0", -1.);
    h.click_text("Keep regions · 0");
    h.tool("Topology");
    h.scroll_to("Add keep region", -1.);
    h.tool("Topology");
    h.click_text("Add keep region");
    assert_eq!(h.app.topology.regions.len(), 1);
    assert_eq!(
        h.app.topology.regions[0].role,
        dpo_topology::RegionRole::KeepEmpty
    );
}
