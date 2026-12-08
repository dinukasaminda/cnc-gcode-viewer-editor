//! Optimization: free-angle suggestions applied as the Model-stage orientation.
use super::Harness;
use std::sync::Arc;

fn ledge() -> Harness {
    let mut h = Harness::new();
    let ctx = h.ctx.clone();
    h.app.start_load_now(crate::loader::Input::Demo, &ctx);
    h.wait_job();
    h.click_text("2  Optimization");
    h
}

#[test]
fn suggestions_rank_poses_and_apply_as_the_model_orientation() {
    let mut h = ledge();
    let source = h.app.model.as_ref().unwrap().mesh.clone();
    let vertices = source.vertices_mm.clone();
    h.tool("Suggest");
    h.scroll_to("Suggest orientations", -1.);
    h.tool("Suggest");
    h.click_text("Suggest orientations");
    assert!(
        h.app.pending.is_none(),
        "needs whole-part rotation permission"
    );
    h.app.optimizer.options.allow_reorientation = true;
    h.frame(vec![]);
    h.tool("Suggest");
    h.click_text("Suggest orientations");
    h.wait_job();
    assert!(h.app.error.is_none(), "{:?}", h.app.error);
    let report = h
        .app
        .current_suggestions()
        .expect("current results")
        .report
        .clone();
    assert_eq!(report.current.metrics.overhang_area_proxy_mm2, 200.);
    assert!(report.suggestions[0].metrics.overhang_area_proxy_mm2 < 1e-6);
    h.scroll_to(
        "Current pose: overhang 200.0 mm² · height 40.0 mm · bed contact 100.0 mm²",
        1.,
    );
    h.text(
        "supports 200.0 mm² over the bed · 0.0 mm² on the part · tallest 30.0 mm · bridges 0.0 mm²",
    );
    let ready = h.app.current_suggestions().expect("current results");
    assert_eq!(ready.supports.len(), report.suggestions.len());
    assert!(
        ready.supports[0].over_bed_mm2 < 1e-6 && ready.supports[0].over_part_mm2 < 1e-6,
        "the best pose needs no support columns: {:?}",
        ready.supports[0]
    );
    h.scroll_to("Use #1", -1.);
    h.click_text("Use #1");
    h.wait_job();
    let model = h.app.model.as_ref().unwrap();
    assert!(model.base.oriented());
    assert_eq!(
        model.base.orientation,
        report.suggestions[0].orientation.normalized()
    );
    let map = dpo_optimize::overhang::overhang_map(&model.base.mesh, 45., || false).expect("map");
    assert!(
        map.overhang_area_mm2 < 1e-6,
        "the applied pose has no overhang proxy"
    );
    assert!(
        Arc::ptr_eq(&source, &model.mesh) && source.vertices_mm == vertices,
        "source untouched"
    );
    assert!(
        h.app.current_suggestions().is_none(),
        "results describe the old pose"
    );
    h.scroll_to(
        "The model, pose, envelope, overhang angle or bridge span changed. Search again to compare.",
        -1.,
    );
}

#[test]
fn changing_the_bridge_span_marks_support_lines_stale() {
    let mut h = ledge();
    h.app.optimizer.options.allow_reorientation = true;
    h.frame(vec![]);
    h.tool("Suggest");
    h.scroll_to("Suggest orientations", -1.);
    h.tool("Suggest");
    h.click_text("Suggest orientations");
    h.wait_job();
    assert!(h.app.current_suggestions().is_some());
    h.app.overhang.max_bridge_mm = 35.;
    h.frame(vec![]);
    assert!(
        h.app.current_suggestions().is_none(),
        "support lines used the old bridge span"
    );
}

#[test]
fn optimization_history_locks_applying_suggestions() {
    let mut h = ledge();
    h.app.optimizer.options.allow_reorientation = true;
    h.frame(vec![]);
    h.tool("Suggest");
    h.scroll_to("Suggest orientations", -1.);
    h.tool("Suggest");
    h.click_text("Suggest orientations");
    h.wait_job();
    h.app.stack.steps.push(dpo_optimize::stack::Step {
        method: dpo_optimize::stack::Method::LeastOverhang,
        options: h.app.optimizer.options.clone(),
    });
    h.frame(vec![]);
    h.scroll_to("Use #1", -1.);
    h.click_text("Use #1");
    assert!(h.app.pending.is_none());
    assert!(!h.app.model.as_ref().unwrap().base.oriented());
    h.scroll_to(
        "Clear the optimization history first; its steps start from the current orientation.",
        -1.,
    );
}
