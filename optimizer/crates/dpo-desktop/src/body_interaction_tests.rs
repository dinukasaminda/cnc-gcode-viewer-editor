//! Model → Bodies: permission-gated add/cut bodies feeding later stages and 3MF export.
use super::Harness;
use crate::loader::Input;
use dpo_core::{LengthUnit, RegionMode};
use std::path::PathBuf;
use std::sync::Arc;

fn load(h: &mut Harness, path: PathBuf, unit: Option<LengthUnit>) {
    let ctx = h.ctx.clone();
    h.app.start_load_now(Input::File(path, unit), &ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
}

fn cube() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic/cube_20mm.obj")
}

/// Lets exterior edits happen everywhere the original region covers.
fn make_editable(h: &mut Harness) {
    let model = h.app.model.as_mut().expect("model");
    model.project.regions[0].mode = RegionMode::FullyEditable;
    h.app.regions = crate::regions::Editor::new(&model.project);
}

fn open_bodies(h: &mut Harness) {
    h.tool("Bodies");
}

fn volume(mesh: &dpo_mesh::Mesh) -> f64 {
    dpo_mesh::boolean::check_solid(mesh, "result").expect("closed solid");
    dpo_mesh::boolean::signed_volume(mesh)
}

fn polygon_area(radius: f64, n: usize) -> f64 {
    0.5 * n as f64 * radius * radius * (2. * std::f64::consts::PI / n as f64).sin()
}

/// An 8 mm hole through the 20 mm cube's centre.
fn drill(h: &mut Harness) {
    h.scroll_to("Box", -1.);
    h.click_text("Box");
    h.click_text("Cylinder");
    h.click_text("+ Add body");
    h.click_text("− Cut body");
    let draft = &mut h.app.bodies.draft;
    draft.name = "Hole".into();
    draft.diameter_mm = 8.;
    draft.height_mm = 30.;
    draft.center_mm = [10.; 3];
    h.frame(vec![]);
    h.scroll_to("Add to list", -1.);
    h.click_text("Add to list");
}

#[test]
fn a_cut_needs_permission_then_feeds_orientation_and_export() {
    let mut h = Harness::new();
    load(&mut h, cube(), Some(LengthUnit::Millimetres));
    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let vertices = source.vertices_mm.clone();
    open_bodies(&mut h);
    drill(&mut h);
    assert_eq!(h.app.bodies.list.len(), 1);
    h.scroll_to(
        "Hole: region 'original-model' — fully locked region forbids all local changes",
        -1.,
    );
    h.click_text("Apply bodies");
    assert!(h.app.pending.is_none(), "denied bodies are not applied");

    make_editable(&mut h);
    h.frame(vec![]);
    h.scroll_to("Apply bodies", -1.);
    h.click_text("Apply bodies");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let expected = 8000. - polygon_area(4., dpo_mesh::primitives::circle_segments(8.)) * 20.;
    let model = h.app.model.as_ref().expect("model");
    assert!(model.base.modified());
    assert!((volume(&model.base.mesh) - expected).abs() < 1e-6);
    assert!(
        Arc::ptr_eq(&source, &model.mesh) && source.vertices_mm == vertices,
        "source untouched"
    );
    assert!(!h.app.source_faces_shown(), "source-face tools pause");
    h.text("Model with bodies · mm · source preserved");
    let object = model.mesh.objects[0].name.clone();
    assert_eq!(
        model.base.body_reports[0].changed_objects,
        std::slice::from_ref(&object)
    );
    h.scroll_to(&format!("Hole: changed {object}"), -1.);

    // Orientation applies after the bodies.
    h.tool("Orient");
    h.scroll_to("X +90°", 1.);
    h.tool("Orient");
    h.click_text("X +90°");
    h.wait_job();
    let model = h.app.model.as_ref().expect("model");
    assert!(model.base.oriented() && model.base.modified());
    assert!((volume(&model.base.mesh) - expected).abs() < 1e-6);

    // The 3MF keeps the source frame and unit; orientation is not applied.
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("drilled.3mf");
    let ctx = h.ctx.clone();
    h.app.export_bodies_3mf(path.clone(), &ctx);
    h.wait_job();
    let imported = dpo_io::import_file_with_units(&path, None, dpo_io::ImportLimits::default())
        .expect("reimport");
    assert_eq!(imported.source().input_units, LengthUnit::Millimetres);
    assert!((volume(&imported.mesh) - expected).abs() < 1e-6);
    let report = dpo_mesh::inspect(&imported.mesh).expect("report");
    assert_eq!(report.bounds_mm.min, [0.; 3]);
    assert_eq!(report.bounds_mm.max, [20.; 3]);

    // Removing every body restores the source triangles under the same pose.
    h.tool("Bodies");
    h.scroll_to("Remove", -1.);
    h.click_text("Remove");
    h.scroll_to("Remove all bodies", -1.);
    h.click_text("Remove all bodies");
    h.wait_job();
    let model = h.app.model.as_ref().expect("model");
    assert!(!model.base.modified() && model.base.oriented());
    assert_eq!(model.base.mesh.triangles, source.triangles);
    assert!(h.app.source_faces_shown());
}

#[test]
fn inch_3mf_sources_export_in_inches_with_original_vertices() {
    let temp = tempfile::tempdir().expect("temp");
    let source_path = temp.path().join("block.3mf");
    let block =
        dpo_io::import_file_with_units(&cube(), Some(LengthUnit::Millimetres), Default::default())
            .expect("cube")
            .mesh;
    dpo_io::write_3mf_new(&source_path, &block, LengthUnit::Inches, "block").expect("inch 3MF");
    let mut h = Harness::new();
    load(&mut h, source_path, None);
    make_editable(&mut h);
    open_bodies(&mut h);
    let draft = &mut h.app.bodies.draft;
    draft.name = "Boss".into();
    draft.size_mm = [10., 10., 5.];
    draft.center_mm = [10., 10., 20.];
    h.frame(vec![]);
    h.scroll_to("Add to list", -1.);
    h.click_text("Add to list");
    // Half the boss sits above the original region: coverage is missing.
    h.scroll_to(
        "Boss: operation is not fully covered by authorized regions",
        -1.,
    );
    let regions = h.app.model.as_ref().expect("model").project.regions.len();
    h.click_text("Add editable region for these bodies");
    let project = &h.app.model.as_ref().expect("model").project;
    assert_eq!(project.regions.len(), regions + 1);
    assert_eq!(project.regions[regions].mode, RegionMode::FullyEditable);
    h.frame(vec![]);
    h.scroll_to("Apply bodies", -1.);
    h.click_text("Apply bodies");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let out = temp.path().join("boss.3mf");
    let ctx = h.ctx.clone();
    h.app.export_bodies_3mf(out.clone(), &ctx);
    h.wait_job();
    let imported =
        dpo_io::import_file_with_units(&out, None, Default::default()).expect("reimport");
    assert_eq!(
        imported.source().input_units,
        LengthUnit::Inches,
        "unit preserved"
    );
    // Untouched cube corners keep their size: 20 mm is written as 20/25.4 in.
    let corners = imported
        .mesh
        .vertices_mm
        .iter()
        .filter(|p| p.iter().all(|v| (v.abs() < 1e-9) || (v - 20.).abs() < 1e-9))
        .count();
    assert!(corners >= 4, "{corners} original corners");
    assert!(
        (volume(&imported.mesh) - (8000. + 250.)).abs() < 1e-6,
        "boss half above the top"
    );
}

#[test]
fn rotated_models_keep_their_optimization_history() {
    let mut h = Harness::new();
    let ctx = h.ctx.clone();
    h.app.start_load_now(Input::Demo, &ctx);
    h.wait_job();
    h.tool("Orient");
    h.click_text("X +90°");
    h.wait_job();
    assert!(h.app.model.as_ref().expect("ledge").base.oriented());
    h.click_text("2  Optimization");
    h.click_text("Allow whole-part rotation");
    super::stack_interaction_tests::add(&mut h);
    assert_eq!(
        h.app.stack.steps.len(),
        1,
        "history accepted for the rotated base"
    );
    assert!(h.app.stack_current());
}
