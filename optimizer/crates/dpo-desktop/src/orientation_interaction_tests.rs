//! Model-stage orientation feeding later stages, and the Render tool's preview toggle.
use super::Harness;
use std::sync::Arc;

fn bounds(mesh: &dpo_mesh::Mesh) -> ([f64; 3], [f64; 3]) {
    mesh.vertices_mm.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    )
}

/// The bundled 30 × 10 × 40 mm ledge makes rotations visible in its extents.
fn ledge() -> Harness {
    let mut h = Harness::new();
    let ctx = h.ctx.clone();
    h.app.start_load_now(crate::loader::Input::Demo, &ctx);
    h.wait_job();
    h
}

#[test]
fn quarter_turns_lay_flat_and_reset_rotate_only_the_base() {
    let mut h = ledge();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let vertices = source.vertices_mm.clone();
    h.tool("Orient");
    h.click_text("X +90°");
    h.wait_job();
    let model = h.app.model.as_ref().unwrap();
    assert!(model.base.oriented());
    assert_eq!(model.base.orientation.rotation_deg, [90., 0., 0.]);
    let (lo, hi) = bounds(&model.base.mesh);
    assert_eq!(lo, [0.; 3], "rests on the bed at the origin");
    assert!(
        (hi[0] - 30.).abs() < 1e-9 && (hi[1] - 40.).abs() < 1e-9 && (hi[2] - 10.).abs() < 1e-9,
        "{hi:?}"
    );
    assert!(
        Arc::ptr_eq(&source, &model.mesh) && source.vertices_mm == vertices,
        "source untouched"
    );
    assert!(Arc::ptr_eq(
        &h.app.displayed_mesh().unwrap().clone(),
        &model.base.mesh
    ));
    h.text("Oriented model · mm · source preserved");

    // Lay the face pointing +Y in the source (any face) onto the bed.
    let face = (0..source.triangles.len())
        .find(|f| crate::scene::face_info(&source, *f).0[1] > 0.99)
        .expect("a +Y face");
    h.app.selected = Some(face);
    h.frame(vec![]);
    h.click_text("Lay selected face on bed");
    h.wait_job();
    let base = &h.app.model.as_ref().unwrap().base;
    let normal = crate::scene::face_info(&base.mesh, face).0;
    assert!(
        (normal[2] + 1.).abs() < 1e-9,
        "selected face now points down: {normal:?}"
    );
    let [a, b, c] = base.mesh.triangles[face].map(|v| base.mesh.vertices_mm[v][2]);
    assert!(
        a.abs() < 1e-9 && b.abs() < 1e-9 && c.abs() < 1e-9,
        "and touches the bed"
    );

    h.click_text("Reset orientation");
    h.wait_job();
    let model = h.app.model.as_ref().unwrap();
    assert!(!model.base.oriented());
    assert!(
        Arc::ptr_eq(&model.base.mesh, &model.mesh),
        "identity shares the source"
    );
}

#[test]
fn screening_previews_and_exports_start_from_the_chosen_pose() {
    let mut h = ledge();
    // A named face set must keep validating against the rotated base.
    let model = h.app.model.as_mut().unwrap();
    model.project.face_sets.push(dpo_core::FaceSet {
        name: "Mount".into(),
        geometry_sha256: model.geometry_sha256.clone(),
        triangle_count: model.mesh.triangles.len() as u32,
        faces: vec![0, 1],
    });
    h.app.face_sets = crate::face_sets::Editor::new(&h.app.model.as_ref().unwrap().project);
    h.tool("Orient");
    h.click_text("Y +90°");
    h.wait_job();
    let base_hash = h.app.model.as_ref().unwrap().base.geometry_sha256.clone();
    h.click_text("2  Optimization");
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let report = h.app.optimizer.result.clone().expect("screened");
    assert_eq!(
        report.source_geometry_sha256, base_hash,
        "baseline is the chosen pose"
    );
    assert!(report
        .warnings
        .iter()
        .any(|w| w.starts_with("Input pose: Model-stage orientation X 0.000°, Y 90.000°")));
    assert!(
        !h.app.search_settings_changed(),
        "rebound face sets still match the project"
    );
    // Only the baseline is screened without rotation permission, so it is also Pareto.
    h.click_text("Candidate 01 · Baseline · Pareto");
    h.wait_job();
    let preview = h.app.preview.as_ref().expect("baseline preview");
    let (_, hi) = bounds(&preview.mesh);
    assert!(
        (hi[2] - 30.).abs() < 1e-9,
        "baseline keeps the 30 mm-tall pose: {hi:?}"
    );

    let dir = tempfile::tempdir().expect("export folder");
    h.click_text("6  Export");
    h.app.export_path = dir.path().join("posed.obj").display().to_string();
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    let exported = dpo_io::import_file(
        &dir.path().join("posed.obj"),
        dpo_core::LengthUnit::Millimetres,
        Default::default(),
    )
    .expect("exported pose");
    let (lo, hi) = bounds(&exported.mesh);
    assert_eq!(lo[2], 0.);
    assert!(
        (hi[2] - 30.).abs() < 1e-6,
        "export uses the Model-stage pose: {hi:?}"
    );
    h.app.export_oriented = false;
    h.app.export_path = dir.path().join("source.obj").display().to_string();
    h.frame(vec![]);
    h.click_text("Export OBJ in mm");
    h.wait_job();
    let source = dpo_io::import_file(
        &dir.path().join("source.obj"),
        dpo_core::LengthUnit::Millimetres,
        Default::default(),
    )
    .expect("exported source");
    assert!(
        (bounds(&source.mesh).1[2] - 40.).abs() < 1e-6,
        "untick for the source pose"
    );
}

#[test]
fn history_locks_orientation_and_stale_results_are_discarded() {
    let mut h = ledge();
    h.app.stack.steps.push(dpo_optimize::stack::Step {
        method: dpo_optimize::stack::Method::LowestHeight,
        options: h.app.optimizer.options.clone(),
    });
    h.frame(vec![]);
    h.tool("Orient");
    h.text("Clear the optimization history first; its steps start from the current orientation.");
    h.click_text("Z +90°");
    assert!(h.app.pending.is_none(), "locked buttons start nothing");
    assert!(!h.app.model.as_ref().unwrap().base.oriented());
    h.app.stack.steps.clear();
    let model = h.app.model.as_ref().unwrap();
    let task = crate::loader::OrientTask::new(model);
    let base = task
        .run(
            dpo_optimize::orientation::ManualOrientation {
                rotation_deg: [0., 0., 90.],
            },
            &Default::default(),
        )
        .expect("rotated base");
    h.app
        .accept_orientation(super::super::orientation_panel::Ready {
            source_sha256: "0".repeat(64),
            base,
        });
    assert!(
        !h.app.model.as_ref().unwrap().base.oriented(),
        "results for another source are ignored"
    );
}

#[test]
fn render_tool_previews_the_image_and_toggles_back_to_the_work_view() {
    let mut h = ledge();
    let scene = h.app.model.as_ref().unwrap().scene.clone();
    h.app.mode = 1;
    h.click_text("3  Inspection");
    h.click_text("Render");
    assert!(
        h.app.render_preview_active(),
        "Render opens in the rendered preview"
    );
    let preview = h.app.mesh_callback(&scene, 1.5);
    assert_eq!(preview.uniform[3][0], 0., "no edge lines unless chosen");
    assert!(!preview.show_bounds && preview.face_overlay.is_none());
    h.app.still.settings.include_model = false;
    assert!(
        !h.app.mesh_callback(&scene, 1.5).show_model,
        "follows the include checkboxes"
    );
    h.click_text("Work view");
    assert!(!h.app.render_preview_active());
    let work = h.app.mesh_callback(&scene, 1.5);
    assert!(work.show_model && work.uniform[3][0] == 1. && work.show_bounds);
    h.click_text("Rendered preview");
    h.click_text("Symmetry");
    assert!(
        !h.app.render_preview_active(),
        "other tools keep the work view"
    );
}

#[test]
fn project_copies_save_and_restore_the_model_orientation() {
    let mut h = ledge();
    assert!(!h.app.has_unsaved_project_changes());
    h.tool("Orient");
    h.click_text("X +90°");
    h.wait_job();
    assert!(
        h.app.has_unsaved_project_changes(),
        "a new pose is unsaved work"
    );
    let dir = tempfile::tempdir().expect("project folder");
    let path = dir.path().join("posed.dpo");
    h.app.project_out = path.display().to_string();
    let ctx = h.ctx.clone();
    h.app.save_project(&ctx);
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    assert!(path.join("orientation.json").is_file());
    assert!(!h.app.has_unsaved_project_changes(), "saved");

    h.app
        .start_load_now(crate::loader::Input::File(path, None), &ctx);
    h.wait_job();
    let model = h.app.model.as_ref().expect("reopened");
    assert_eq!(model.base.orientation.rotation_deg, [90., 0., 0.]);
    let (_, hi) = bounds(&model.base.mesh);
    assert!(
        (hi[2] - 10.).abs() < 1e-9,
        "reopened in the saved pose: {hi:?}"
    );
    assert_eq!(
        h.app.orientation.degrees,
        [90., 0., 0.],
        "angle fields show the restored pose"
    );
    assert!(!h.app.has_unsaved_project_changes());
    h.click_text("Reset orientation");
    h.wait_job();
    assert!(
        h.app.has_unsaved_project_changes(),
        "returning to the source pose differs from the saved one"
    );
}

#[test]
fn square_to_axes_lines_a_skewed_footprint_up_with_x_and_y() {
    let mut h = ledge();
    h.tool("Orient");
    h.click_text("Square to X/Y axes");
    h.wait_job();
    assert!(
        !h.app.model.as_ref().unwrap().base.oriented(),
        "an already square part stays as imported"
    );
    h.app.orientation.degrees = [0., 0., 25.];
    h.frame(vec![]);
    h.click_text("Apply angles");
    h.wait_job();
    let (lo, hi) = bounds(&h.app.model.as_ref().unwrap().base.mesh);
    assert!(
        hi[0] - lo[0] > 30.5,
        "skewed footprint is wider than the part"
    );
    h.tool("Orient");
    h.click_text("Square to X/Y axes");
    h.wait_job();
    let (lo, hi) = bounds(&h.app.model.as_ref().unwrap().base.mesh);
    let mut footprint = [hi[0] - lo[0], hi[1] - lo[1]];
    footprint.sort_by(f64::total_cmp);
    assert!(
        (footprint[0] - 10.).abs() < 1e-6 && (footprint[1] - 30.).abs() < 1e-6,
        "{footprint:?}"
    );
    assert!((hi[2] - lo[2] - 40.).abs() < 1e-9, "height unchanged");
    assert_eq!(
        h.app.orientation.degrees,
        h.app.model.as_ref().unwrap().base.orientation.rotation_deg
    );
}
