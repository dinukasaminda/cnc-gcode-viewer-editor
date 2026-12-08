//! Optimization overhang map: classification overlay, refresh and before/after.
use super::Harness;
use crate::loader::Input;
use crate::renderer::OverlayKind;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn ledge_harness() -> Harness {
    let mut h = Harness::new();
    let ctx = h.ctx.clone();
    h.app.start_load_now(Input::Demo, &ctx);
    h.wait_job();
    h
}

fn wait_map(h: &mut Harness) {
    let deadline = Instant::now() + Duration::from_secs(10);
    h.frame(vec![]);
    while h.app.overhang.running() {
        assert!(Instant::now() < deadline, "overhang map timed out");
        std::thread::sleep(Duration::from_millis(2));
        h.frame(vec![]);
    }
    h.frame(vec![]);
}

#[test]
fn overhang_map_colours_the_ledge_underside_and_refreshes_with_the_angle() {
    let mut h = ledge_harness();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let vertices = source.vertices_mm.clone();
    h.click_text("2  Optimization");
    assert!(h.app.overhang_overlay().is_none(), "off by default");
    h.tool("Overhang");
    h.click_text("Show overhang map on the displayed geometry");
    wait_map(&mut h);
    let overlay = h.app.overhang_overlay().expect("map overlay");
    assert_eq!(overlay.kind, OverlayKind::Overhang);
    assert_eq!(overlay.values.len(), source.triangles.len());
    assert!(overlay.values.iter().any(|v| *v > 0.) && overlay.values.iter().any(|v| *v < 0.));
    h.text("Original model: 200.0 mm² overhang (7.7% of surface, 2 faces)");

    h.app.optimizer.options.overhang_angle_from_vertical_deg = 89.;
    wait_map(&mut h);
    let refreshed = h.app.overhang_overlay().expect("refreshed overlay");
    assert!(
        !Arc::ptr_eq(&overlay.values, &refreshed.values),
        "angle change recomputes"
    );

    h.click_text("▶");
    assert!(
        h.app.overhang_overlay().is_none(),
        "map belongs to Optimization"
    );
    assert!(Arc::ptr_eq(&source, &h.app.model.as_ref().unwrap().mesh));
    assert_eq!(source.vertices_mm, vertices);
}

#[test]
fn selected_candidates_show_screened_before_and_after_overhang() {
    let mut h = ledge_harness();
    h.click_text("2  Optimization");
    h.app.optimizer.options.allow_reorientation = true;
    h.tool("Overhang");
    h.click_text("Show overhang map on the displayed geometry");
    wait_map(&mut h);
    h.tool("Screen");
    h.click_text("Run orientation screening");
    h.wait_job();
    h.scroll_to("Candidate 01 · Baseline", -1.);
    h.click_text("Candidate 01 · Baseline");
    h.wait_job();
    assert!(h.app.preview.is_some());
    wait_map(&mut h);
    let preview_mesh = h.app.preview.as_ref().unwrap().mesh.clone();
    let map = &h.app.overhang.result.as_ref().expect("candidate map");
    assert!(
        Arc::ptr_eq(&map.request.mesh, &preview_mesh),
        "map follows the displayed candidate"
    );
    assert_eq!(map.map.overhang_area_mm2, 200.);
    h.tool("Overhang");
    h.scroll_to("Screened: original 200.0 mm² → candidate 01 200.0 mm²", 1.);
}

#[test]
fn overhang_map_marks_bridge_candidates_within_the_span_limit() {
    let mut h = Harness::new();
    let arch = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/bridge_arch.obj");
    let ctx = h.ctx.clone();
    h.app.start_load_now(
        Input::File(arch, Some(dpo_core::LengthUnit::Millimetres)),
        &ctx,
    );
    h.wait_job();
    h.click_text("2  Optimization");
    h.tool("Overhang");
    h.click_text("Show overhang map on the displayed geometry");
    wait_map(&mut h);
    let overlay = h.app.overhang_overlay().expect("map");
    assert_eq!(
        overlay.values.iter().filter(|v| **v == -2.).count(),
        2,
        "the gap underside"
    );
    h.text("Bridge candidates 200.0 mm² in 1 region(s), longest span 20.0 mm · remaining overhang 0.0 mm²");
    h.app.overhang.max_bridge_mm = 15.;
    wait_map(&mut h);
    let overlay = h.app.overhang_overlay().expect("recomputed");
    assert!(
        overlay.values.iter().all(|v| *v != -2.),
        "a 20 mm gap exceeds 15 mm"
    );
    assert!(
        overlay.values.iter().any(|v| *v > 0.),
        "it is an overhang again"
    );
    h.text("No bridge candidates within 15 mm");
    h.text("Support columns: 200.0 mm² over the bed, 0.0 mm² resting on the part (0 face(s) marked), tallest 12.0 mm");
}

#[test]
fn overhang_map_marks_faces_that_support_columns_rest_on() {
    let mut h = Harness::new();
    let shelf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/synthetic/support_shelf.obj");
    let ctx = h.ctx.clone();
    h.app.start_load_now(
        Input::File(shelf, Some(dpo_core::LengthUnit::Millimetres)),
        &ctx,
    );
    h.wait_job();
    h.click_text("2  Optimization");
    h.tool("Overhang");
    h.click_text("Show overhang map on the displayed geometry");
    wait_map(&mut h);
    h.text("No bridge candidates within 20 mm");
    h.text("Support columns: 100.0 mm² over the bed, 150.0 mm² resting on the part (2 face(s) marked), tallest 15.0 mm");
    let overlay = h.app.overhang_overlay().expect("map");
    let model = h.app.model.as_ref().expect("shelf");
    let marked: Vec<usize> = (0..overlay.values.len())
        .filter(|f| overlay.values[*f] == -3.)
        .collect();
    assert_eq!(marked.len(), 2, "the base's upper face under the slab");
    for face in marked {
        let corners = model.mesh.triangles[face].map(|v| model.mesh.vertices_mm[v]);
        assert!(corners.iter().all(|p| p[2] == 5.), "{corners:?}");
    }
}
