//! Structural Analysis: load cases on saved face sets and rigid-body reactions.
use super::Harness;
use crate::loader::Input;
use dpo_core::{FaceSet, LoadKind, STANDARD_GRAVITY};

/// The 20 mm cube with its −X face saved as "Wall" and its +X face as "Tip".
fn cube() -> Harness {
    let mut h = Harness::new();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/cube_20mm.obj");
    let ctx = h.ctx.clone();
    h.app.start_load_now(
        Input::File(path, Some(dpo_core::LengthUnit::Millimetres)),
        &ctx,
    );
    h.wait_job();
    let model = h.app.model.as_mut().expect("cube");
    let mesh = model.mesh.clone();
    let faces = |x: f64| -> Vec<u32> {
        (0..mesh.triangles.len() as u32)
            .filter(|f| {
                mesh.triangles[*f as usize]
                    .iter()
                    .all(|v| mesh.vertices_mm[*v][0] == x)
            })
            .collect()
    };
    for (name, x) in [("Wall", 0.), ("Tip", 20.)] {
        let set = FaceSet {
            name: name.into(),
            geometry_sha256: model.geometry_sha256.clone(),
            triangle_count: mesh.triangles.len() as u32,
            faces: faces(x),
        };
        assert_eq!(set.faces.len(), 2, "{name}");
        model.project.face_sets.push(set);
    }
    h.click_text("4  Structural analysis");
    h
}

fn new_case(h: &mut Harness, name: &str) {
    h.app.loads.new_name = name.into();
    h.frame(vec![]);
    h.tool("Loads");
    h.scroll_to("New load case", -1.);
    h.tool("Loads");
    h.click_text("New load case");
}

#[test]
fn hanging_mass_on_a_cube_reports_weight_reaction_and_moment() {
    let mut h = cube();
    new_case(&mut h, "Coat");
    assert_eq!(h.app.loads.cases.len(), 1);
    h.scroll_to("Not used", -1.);
    // "Wall" is listed first, so its dropdown is the first "Not used".
    h.click_text("Not used");
    h.click_text("Fixed support");
    h.click_text("Not used");
    h.click_text("Hanging mass (kg)");
    let case = &h.app.loads.cases[0];
    assert_eq!(case.fixed, ["Wall"]);
    assert_eq!(case.loads[0].face_set, "Tip");
    h.app.loads.cases[0].loads[0].applied = LoadKind::Mass { kilograms: 2. };
    h.frame(vec![]);
    h.frame(vec![]);
    let weight = 2. * STANDARD_GRAVITY;
    assert!(
        matches!(h.app.load_resultants(), Some(Ok(_))),
        "{:?}",
        h.app.load_resultants()
    );
    let force = format!("Reaction force (0.00, 0.00, {weight:.2}) N · {weight:.2} N");
    h.scroll_to(&force, -1.);
    // Tip centroid is 20 mm from the wall centroid along X: M = m·g·0.02 m.
    let moment = weight * 0.02;
    h.text(&format!(
        "Reaction moment (0.000, -{moment:.3}, 0.000) N·m · {moment:.3} N·m"
    ));
    h.text("Supports (400.0 mm², centroid (0.0, 10.0, 10.0) mm) must provide:");
    let overlay = h.app.load_overlay().expect("load overlay");
    assert_eq!(overlay.values.iter().filter(|v| **v == -1.).count(), 2);
    assert_eq!(overlay.values.iter().filter(|v| **v == 1.).count(), 2);

    // Switching the tip to a force and back keeps the 2 kg typed earlier.
    h.scroll_to("Hanging mass (kg)", 1.);
    h.click_text("Hanging mass (kg)");
    h.click_text("Force (N)");
    assert!(matches!(
        h.app.loads.cases[0].loads[0].applied,
        LoadKind::Force { .. }
    ));
    h.click_text("Force (N)");
    h.click_text("Hanging mass (kg)");
    assert_eq!(
        h.app.loads.cases[0].loads[0].applied,
        LoadKind::Mass { kilograms: 2. }
    );
}

#[test]
fn incomplete_cases_explain_themselves_and_other_stages_hide_the_overlay() {
    let mut h = cube();
    new_case(&mut h, "Shelf");
    h.scroll_to("Not used", -1.);
    h.click_text("Not used");
    h.click_text("Fixed support");
    h.frame(vec![]);
    h.scroll_to("load case 'Shelf' needs 1 to 16 loads", -1.);
    assert!(matches!(h.app.load_resultants(), Some(Err(_))));
    assert!(
        h.app.load_overlay().is_some(),
        "roles show even while incomplete"
    );
    h.click_text("2  Optimization");
    assert!(
        h.app.load_overlay().is_none(),
        "only in Structural Analysis"
    );
    assert_eq!(h.app.loads.cases.len(), 1, "cases survive stage changes");
    h.app.loads.new_name = "Shelf".into();
    h.click_text("4  Structural analysis");
    h.tool("Loads");
    h.scroll_to("New load case", 1.);
    h.tool("Loads");
    h.click_text("New load case");
    assert_eq!(h.app.loads.cases.len(), 1, "names are unique");
    h.scroll_to("Remove load case", -1.);
    h.click_text("Remove load case");
    assert!(h.app.loads.cases.is_empty());
    assert!(h.app.load_overlay().is_none());
}
