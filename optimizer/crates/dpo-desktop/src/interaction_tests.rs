//! Headless egui input dispatch against the actual UI. GPU/OS integration is separate.
use super::Viewer;
use crate::loader::{self, Input};
use eframe::egui;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

struct Harness {
    app: Viewer,
    ctx: egui::Context,
    output: egui::FullOutput,
    time: f64,
    screen: Vec2,
    focused: bool,
}
impl Harness {
    fn new() -> Self {
        let mut app = super::tests::viewer();
        let cube = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/synthetic/cube_20mm.3mf");
        app.model = Some(loader::load(Input::File(cube, None), &AtomicBool::new(false)).unwrap());
        app.regions = crate::regions::Editor::new(&app.model.as_ref().unwrap().project);
        app.selected = None;
        app.fit_requested = true;
        let mut h = Self {
            app,
            ctx: egui::Context::default(),
            output: Default::default(),
            time: 0.,
            screen: Vec2::new(1240., 1000.),
            focused: true,
        };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }
    fn raw(&mut self, mut input: RawInput) {
        self.time += 1. / 60.;
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.screen));
        input.time = Some(self.time);
        input.focused = self.focused;
        self.output = self.ctx.run(input, |ctx| self.app.ui(ctx));
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.raw(RawInput {
            events,
            ..Default::default()
        });
    }
    fn viewport(&self) -> Rect {
        self.output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Callback(c) = &s.shape {
                    Some(c.rect)
                } else {
                    None
                }
            })
            .expect("actual GPU callback rectangle")
    }
    fn try_text(&self, label: &str) -> Option<Rect> {
        self.output.shapes.iter().find_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                if t.galley.text() == label {
                    let rect = Rect::from_min_size(t.pos, t.galley.size());
                    if s.clip_rect.contains(rect.center()) {
                        return Some(rect);
                    }
                }
            }
            None
        })
    }
    /// The last drawn text with `label` (an open popup's item).
    fn last_text(&self, label: &str) -> Rect {
        self.output
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("UI text not found: {label}"))
    }
    fn text(&self, label: &str) -> Rect {
        self.try_text(label)
            .unwrap_or_else(|| panic!("visible UI text not found: {label}"))
    }
    fn scroll_to(&mut self, label: &str, direction: f32) {
        for _ in 0..30 {
            if self.try_text(label).is_some() {
                return;
            }
            self.frame(vec![
                Event::PointerMoved(Pos2::new(
                    self.viewport().right() + 100.,
                    self.screen.y * 0.55,
                )),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., direction * 150.),
                    modifiers: Modifiers::NONE,
                },
            ]);
            for _ in 0..10 {
                self.frame(vec![]);
            }
        }
        panic!("could not scroll to {label}");
    }
    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(pos, PointerButton::Primary, true)]);
        self.frame(vec![button(pos, PointerButton::Primary, false)]);
        self.frame(vec![]);
    }
    /// Clicks visible text; a workflow stage label (or "Hide stage panel") is
    /// chosen from the ribbon's stage dropdown, opened first (its last
    /// matching item is the popup's).
    fn click_text(&mut self, label: &str) {
        if label == super::panels::HIDE_STAGE
            || super::Panel::ORDER.iter().any(|p| p.label() == label)
        {
            let current = self
                .app
                .panel
                .map_or(super::panels::STAGE_PROMPT, super::Panel::label);
            self.click(self.text(current).center());
            self.click(self.last_text(label).center());
            return;
        }
        self.click(self.text(label).center());
    }
    /// Opens a rail tool by its label, switching stage first when needed;
    /// does nothing when that tool's panel is already shown.
    fn tool(&mut self, label: &str) {
        use super::tool_rail::Tool;
        if self.app.rail.open && self.app.active_tool().is_some_and(|t| t.label() == label) {
            return;
        }
        let stage = super::Panel::ORDER
            .into_iter()
            .find(|stage| Tool::of(*stage).iter().any(|t| t.label() == label))
            .unwrap_or_else(|| panic!("no rail tool named {label}"));
        if self.app.panel != Some(stage) {
            self.click_text(stage.label());
        }
        self.click_text(label);
    }
    fn key(&mut self, key: Key) {
        self.frame(vec![key_event(key, true)]);
        self.frame(vec![key_event(key, false)]);
    }
    fn drag(&mut self, button_kind: PointerButton, delta: Vec2) {
        let start = self.viewport().center();
        self.frame(vec![Event::PointerMoved(start)]);
        self.frame(vec![button(start, button_kind, true)]);
        self.frame(vec![Event::PointerMoved(start + delta * 0.5)]);
        self.frame(vec![Event::PointerMoved(start + delta)]);
        self.frame(vec![button(start + delta, button_kind, false)]);
    }
    fn finish_brush(&mut self) {
        for _ in 0..1000 {
            if !self.app.face_selection.is_painting() {
                return;
            }
            self.frame(vec![]);
        }
        panic!("bounded brush queue did not finish");
    }

    fn wait_job(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.app.pending.is_some() {
            assert!(Instant::now() < deadline, "background job timed out");
            std::thread::sleep(Duration::from_millis(2));
            self.frame(vec![]);
        }
        self.frame(vec![]);
    }
}
fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn state(app: &Viewer) -> [f64; 5] {
    [
        app.camera.yaw,
        app.camera.pitch,
        app.camera.zoom,
        app.camera.pan[0],
        app.camera.pan[1],
    ]
}

#[path = "area_brush_interaction_tests.rs"]
mod area_brush_interaction_tests;
#[path = "brush_interaction_tests.rs"]
mod brush_interaction_tests;
#[path = "clearance_interaction_tests.rs"]
mod clearance_interaction_tests;
#[path = "face_set_interaction_tests.rs"]
mod face_set_interaction_tests;
#[path = "manual_interaction_tests.rs"]
mod manual_interaction_tests;
#[path = "printer_profile_interaction_tests.rs"]
mod printer_profile_interaction_tests;
#[path = "region_interaction_tests.rs"]
mod region_interaction_tests;
#[path = "selection_interaction_tests.rs"]
mod selection_interaction_tests;
#[path = "viewer_interaction_tests.rs"]
mod viewer_interaction_tests;
#[path = "workflow_interaction_tests.rs"]
mod workflow_interaction_tests;

#[path = "section_interaction_tests.rs"]
mod section_interaction_tests;

#[path = "section_panel_interaction_tests.rs"]
mod section_panel_interaction_tests;

#[path = "stack_interaction_tests.rs"]
mod stack_interaction_tests;

#[path = "stack_restore_interaction_tests.rs"]
mod stack_restore_interaction_tests;

#[path = "stack_edit_interaction_tests.rs"]
mod stack_edit_interaction_tests;

#[path = "stack_undo_interaction_tests.rs"]
mod stack_undo_interaction_tests;

#[path = "manual_restore_interaction_tests.rs"]
mod manual_restore_interaction_tests;

#[path = "inspection_interaction_tests.rs"]
mod inspection_interaction_tests;

#[path = "props_interaction_tests.rs"]
mod props_interaction_tests;

#[path = "overhang_interaction_tests.rs"]
mod overhang_interaction_tests;

#[path = "render_interaction_tests.rs"]
mod render_interaction_tests;

#[path = "body_interaction_tests.rs"]
mod body_interaction_tests;

#[path = "tool_rail_interaction_tests.rs"]
mod tool_rail_interaction_tests;

#[path = "topology_interaction_tests.rs"]
mod topology_interaction_tests;

#[path = "load_interaction_tests.rs"]
mod load_interaction_tests;
#[path = "menu_interaction_tests.rs"]
mod menu_interaction_tests;

#[path = "orientation_interaction_tests.rs"]
mod orientation_interaction_tests;

#[path = "render_views_interaction_tests.rs"]
mod render_views_interaction_tests;

#[path = "suggest_interaction_tests.rs"]
mod suggest_interaction_tests;

#[path = "topology_surface_interaction_tests.rs"]
mod topology_surface_interaction_tests;

#[path = "workspace_interaction_tests.rs"]
mod workspace_interaction_tests;

#[path = "projection_interaction_tests.rs"]
mod projection_interaction_tests;

#[path = "topology_overhang_interaction_tests.rs"]
mod topology_overhang_interaction_tests;

#[path = "multiload_interaction_tests.rs"]
mod multiload_interaction_tests;

#[path = "robot_lab_interaction_tests.rs"]
mod robot_lab_interaction_tests;
