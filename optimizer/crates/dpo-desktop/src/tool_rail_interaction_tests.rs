//! Command ribbon, project browser, focused panels and menus.
use super::Harness;
use crate::app::tool_rail::Tool;
use crate::app::Panel;

#[test]
fn every_stage_lists_its_tools_and_one_panel_opens_at_a_time() {
    let mut h = Harness::new();
    assert!(h.app.panel == Some(Panel::Model));
    for stage in Panel::ORDER {
        if h.app.panel != Some(stage) {
            h.click_text(stage.label());
        }
        for tool in Tool::of(stage) {
            h.text(tool.label());
        }
        let first = Tool::of(stage)[0];
        assert_eq!(
            h.app.active_tool(),
            Some(first),
            "{} starts on its first tool",
            stage.label()
        );
        h.text(first.title());
    }
    // Choosing a tool shows only its panel; choosing it again hides the panel.
    h.click_text("4  Structural analysis");
    h.click_text("Loads");
    h.text("Load cases");
    assert!(
        h.try_text("Mesh and objects").is_none(),
        "one tool panel at a time"
    );
    let with_panel = h.viewport().width();
    h.click_text("Loads");
    assert!(!h.app.rail.open);
    assert!(h.try_text("Load cases").is_none());
    assert!(
        h.viewport().width() > with_panel,
        "hiding the panel widens the view"
    );
    h.text("Loads");
    h.click_text("Loads");
    h.text("Load cases");
    h.click_text("×");
    assert!(!h.app.rail.open, "the close button hides the panel");
    h.click_text("Loads");

    // Each stage remembers its tool.
    h.click_text("2  Optimization");
    h.text("Orientation screening");
    h.click_text("Suggest");
    h.click_text("4  Structural analysis");
    h.text("Load cases");
    h.click_text("2  Optimization");
    h.text("Orientation suggestions");

    // Arrows step through the workflow and keep the tool panel open.
    h.click_text("▶");
    assert!(h.app.panel == Some(Panel::Inspect));
    h.text("Symmetry check");
    h.click_text("◀");
    assert!(h.app.panel == Some(Panel::Optimize));
}

#[test]
fn view_and_help_menus_reach_display_options_and_guidance() {
    let mut h = Harness::new();
    h.click_text("View");
    h.click_text("Wireframe");
    assert_eq!(h.app.mode, 2);
    h.click_text("View");
    h.click_text("Tool panel");
    assert!(!h.app.rail.open);
    h.click_text("View");
    h.click_text("Tool panel");
    assert!(h.app.rail.open);
    h.click_text("Help");
    h.text("Mouse and keys");
    h.key(eframe::egui::Key::Escape);
    // Tool help explains each tool on hover instead of filling the panel.
    assert!(Tool::of(Panel::Structure)
        .iter()
        .all(|t| t.help().len() > 40));
}

#[test]
fn workspace_places_browser_left_tools_right_and_navigation_above_history() {
    let mut h = Harness::new();
    let canvas = h.viewport();
    assert!(h.text("BROWSER").right() < canvas.left());
    assert!(h.text("Load").bottom() < canvas.top());
    assert!(h.text(Tool::Load.title()).left() > canvas.right());
    assert!(h.text("Fit / F").top() >= canvas.bottom());
    assert!(h.text("0 · Source").top() > h.text("Fit / F").bottom());
    h.click_text("«");
    assert!(!h.app.browser_open);
    assert!(h.viewport().width() > canvas.width());
    h.click_text("»");
    h.text("BROWSER");

    let source = h.app.model.as_ref().expect("model").mesh.clone();
    let regions = h.app.model.as_ref().expect("model").project.regions.clone();
    h.click_text("Region permissions");
    assert_eq!(h.app.active_tool(), Some(Tool::Regions));
    h.click_text("Printer setup");
    assert_eq!(h.app.active_tool(), Some(Tool::Setup));
    h.click_text("Add step…");
    assert_eq!(h.app.active_tool(), Some(Tool::History));
    assert!(h.app.rail.open);
    let model = h.app.model.as_ref().expect("model");
    assert!(std::sync::Arc::ptr_eq(&source, &model.mesh));
    assert_eq!(model.project.regions, regions);
    assert!(h.app.stack.steps.is_empty());
}

#[test]
fn compact_browser_keeps_shortcuts_and_section_available() {
    let mut h = Harness::new();
    h.screen = eframe::egui::vec2(850., 600.);
    h.frame(vec![]);
    h.click_text("Section analysis");
    assert!(h.try_text("BROWSER").is_none());
    assert!(h.viewport().width() > 100.);
    assert!(h.viewport().height() > 100.);
    h.click_text("☰");
    h.click_text("Printer setup");
    assert_eq!(h.app.active_tool(), Some(Tool::Setup));
    assert!(h.app.section_open);
    h.key(eframe::egui::Key::Escape);
    h.click_text("Section analysis");
    h.text("BROWSER");
    assert!(!h.app.section_open);
}

#[test]
fn body_draft_preview_is_visible_only_in_the_open_bodies_tool() {
    let mut h = Harness::new();
    let scene = h.app.model.as_ref().expect("model").base.scene.clone();
    assert!(h.app.body_draws(&scene).is_empty());
    h.tool("Bodies");
    assert!(!h.app.body_draws(&scene).is_empty());
    h.click_text("Bodies");
    assert!(h.app.body_draws(&scene).is_empty());
    h.tool("Bodies");
    h.tool("Orient");
    assert!(h.app.body_draws(&scene).is_empty());
}
