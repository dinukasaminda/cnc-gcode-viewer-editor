//! Viewport navigation cube: click a face, edge or corner to look from there; drag to orbit.
//!
//! The cube follows the camera only. It is drawn with the same orthographic basis
//! as the scene, so its faces name the model frame's directions (Front = −Y).
use crate::scene::{dot, Camera};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

/// Outer size of the cube widget in logical pixels.
pub const WIDGET_SIZE: f32 = 112.;
const HALF_SIZE_PX: f32 = 30.;
/// Fraction of a face edge that selects an edge or corner instead of the face.
const EDGE_BAND: f64 = 0.22;

pub const FACES: [([f64; 3], &str); 6] = [
    ([1., 0., 0.], "Right"),
    ([-1., 0., 0.], "Left"),
    ([0., -1., 0.], "Front"),
    ([0., 1., 0.], "Back"),
    ([0., 0., 1.], "Top"),
    ([0., 0., -1.], "Bottom"),
];

/// Widget rectangle in the viewport's top-right corner.
pub fn widget_rect(viewport: Rect) -> Rect {
    Rect::from_min_size(
        viewport.right_top() + egui::vec2(-WIDGET_SIZE - 6., 6.),
        egui::vec2(WIDGET_SIZE, WIDGET_SIZE),
    )
}

/// Camera yaw/pitch that looks at the model from `direction`; straight up/down
/// views use the same yaw as the toolbar's Top button.
pub fn orientation(direction: [f64; 3]) -> Option<(f64, f64)> {
    let length = dot(direction, direction).sqrt();
    if !(length.is_finite() && length > 1e-9) {
        return None;
    }
    let [x, y, z] = direction.map(|v| v / length);
    let pitch = z.clamp(-1., 1.).asin();
    let yaw = if x.hypot(y) < 1e-9 {
        -std::f64::consts::FRAC_PI_2
    } else {
        y.atan2(x)
    };
    Some((yaw, pitch))
}

fn face_axes(normal: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let axis = normal
        .iter()
        .position(|v| *v != 0.)
        .expect("unit face normal");
    let mut a = [0.; 3];
    let mut b = [0.; 3];
    a[(axis + 1) % 3] = 1.;
    b[(axis + 2) % 3] = 1.;
    (a, b)
}

fn project(camera: &Camera, centre: Pos2, p: [f64; 3]) -> Pos2 {
    let [right, up, _] = camera.basis();
    centre + egui::vec2(dot(p, right) as f32, -dot(p, up) as f32) * HALF_SIZE_PX
}

/// Visible face under `pointer` with its (u, v) position in 0..1 face coordinates.
fn face_at(camera: &Camera, centre: Pos2, pointer: Pos2) -> Option<(usize, f64, f64)> {
    let [_, _, toward] = camera.basis();
    FACES
        .iter()
        .enumerate()
        .filter(|(_, (n, _))| dot(*n, toward) > 0.05)
        .find_map(|(index, (n, _))| {
            let (a, b) = face_axes(*n);
            let corner = |s: f64, t: f64| std::array::from_fn(|i| n[i] + s * a[i] + t * b[i]);
            let origin = project(camera, centre, corner(-1., -1.));
            let du = project(camera, centre, corner(1., -1.)) - origin;
            let dv = project(camera, centre, corner(-1., 1.)) - origin;
            let p = pointer - origin;
            let det = (du.x * dv.y - du.y * dv.x) as f64;
            if det.abs() < 1e-6 {
                return None;
            }
            let u = (p.x * dv.y - p.y * dv.x) as f64 / det;
            let v = (du.x * p.y - du.y * p.x) as f64 / det;
            ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some((index, u, v))
        })
}

/// View direction picked at `pointer`: a face centre, an edge or a corner.
pub fn direction_at(camera: &Camera, centre: Pos2, pointer: Pos2) -> Option<[f64; 3]> {
    let (index, u, v) = face_at(camera, centre, pointer)?;
    let band = |t: f64| {
        if t < EDGE_BAND {
            -1.
        } else if t > 1. - EDGE_BAND {
            1.
        } else {
            0.
        }
    };
    let n = FACES[index].0;
    let (a, b) = face_axes(n);
    let (su, sv) = (band(u), band(v));
    Some(std::array::from_fn(|i| n[i] + su * a[i] + sv * b[i]))
}

pub enum Action {
    None,
    /// The camera now looks from a face, edge or corner; the caller should refit.
    Snapped,
    Orbited,
}

/// Draws the cube in `rect` and applies clicks/drags to `camera`.
pub fn show(ui: &mut egui::Ui, rect: Rect, camera: &mut Camera) -> Action {
    let response = ui.interact(
        rect,
        ui.id().with("view-cube"),
        egui::Sense::click_and_drag(),
    );
    let centre = rect.center();
    let mut action = Action::None;
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta();
        if delta != egui::Vec2::ZERO {
            camera.orbit([delta.x as f64, delta.y as f64]);
            action = Action::Orbited;
        }
    } else if response.clicked() {
        let picked = response
            .interact_pointer_pos()
            .and_then(|p| direction_at(camera, centre, p))
            .and_then(orientation);
        if let Some((yaw, pitch)) = picked {
            camera.yaw = yaw;
            camera.pitch = pitch;
            action = Action::Snapped;
        }
    }
    paint(ui, rect, camera, response.hover_pos());
    let _ =
        response.on_hover_text("Click a face, edge or corner to look from there · drag to orbit");
    action
}

fn paint(ui: &egui::Ui, rect: Rect, camera: &Camera, hover: Option<Pos2>) {
    let painter = ui.painter_at(rect);
    let centre = rect.center();
    let [_, _, toward] = camera.basis();
    let mut visible: Vec<usize> = (0..FACES.len())
        .filter(|i| dot(FACES[*i].0, toward) > 0.05)
        .collect();
    visible.sort_by(|a, b| dot(FACES[*a].0, toward).total_cmp(&dot(FACES[*b].0, toward)));
    let hovered = hover.and_then(|p| face_at(camera, centre, p));
    for index in visible {
        let (n, label) = FACES[index];
        let (a, b) = face_axes(n);
        let point = |s: f64, t: f64| {
            project(
                camera,
                centre,
                std::array::from_fn(|i| n[i] + s * a[i] + t * b[i]),
            )
        };
        let facing = dot(n, toward) as f32;
        let shade = 70. + 110. * facing;
        let tone = |scale: f32| (shade * scale).clamp(0., 255.) as u8;
        let outline = [
            point(-1., -1.),
            point(1., -1.),
            point(1., 1.),
            point(-1., 1.),
        ];
        painter.add(egui::Shape::convex_polygon(
            outline.to_vec(),
            Color32::from_rgb(tone(0.5), tone(0.6), tone(0.7)),
            Stroke::new(1., Color32::from_gray(25)),
        ));
        if let Some((_, u, v)) = hovered.filter(|(face, _, _)| *face == index) {
            let span = |t: f64| {
                if t < EDGE_BAND {
                    (-1., -1. + 2. * EDGE_BAND)
                } else if t > 1. - EDGE_BAND {
                    (1. - 2. * EDGE_BAND, 1.)
                } else {
                    (-1. + 2. * EDGE_BAND, 1. - 2. * EDGE_BAND)
                }
            };
            let ((u0, u1), (v0, v1)) = (span(u), span(v));
            painter.add(egui::Shape::convex_polygon(
                vec![point(u0, v0), point(u1, v0), point(u1, v1), point(u0, v1)],
                Color32::from_rgba_unmultiplied(80, 220, 200, 150),
                Stroke::NONE,
            ));
        }
        if facing > 0.35 {
            painter.text(
                point(0., 0.),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.),
                Color32::from_gray(235),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_edges_and_corners_map_to_camera_orientations() {
        let front = orientation([0., -1., 0.]).expect("front");
        assert!((front.0 + std::f64::consts::FRAC_PI_2).abs() < 1e-12 && front.1 == 0.);
        let top = orientation([0., 0., 2.]).expect("top");
        assert_eq!(
            top,
            (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2)
        );
        let corner = orientation([1., -1., 1.]).expect("corner");
        assert!((corner.0 + std::f64::consts::FRAC_PI_4).abs() < 1e-12);
        assert!((corner.1 - (1. / 3_f64.sqrt()).asin()).abs() < 1e-12);
        assert!(orientation([0.; 3]).is_none());
        assert!(orientation([f64::NAN, 0., 1.]).is_none());
        for (normal, _) in FACES {
            let (yaw, pitch) = orientation(normal).expect("face");
            let camera = Camera {
                yaw,
                pitch,
                ..Camera::default()
            };
            let toward = camera.basis()[2];
            assert!(dot(toward, normal) > 0.999_999, "{normal:?}");
        }
    }

    #[test]
    fn hit_testing_resolves_face_centres_edges_and_corners_for_any_view() {
        let centre = Pos2::new(200., 100.);
        for (yaw, pitch) in [(-0.9, 0.45), (2.1, -0.7), (0.3, 1.2)] {
            let camera = Camera {
                yaw,
                pitch,
                ..Camera::default()
            };
            let toward = camera.basis()[2];
            for (normal, _) in FACES.iter().filter(|(n, _)| dot(*n, toward) > 0.2) {
                let middle = project(&camera, centre, *normal);
                assert_eq!(direction_at(&camera, centre, middle), Some(*normal));
                let (a, b) = face_axes(*normal);
                let near_corner: [f64; 3] =
                    std::array::from_fn(|i| normal[i] + 0.95 * (a[i] + b[i]));
                let picked = direction_at(&camera, centre, project(&camera, centre, near_corner))
                    .expect("corner region");
                let expected: [f64; 3] = std::array::from_fn(|i| normal[i] + a[i] + b[i]);
                assert_eq!(picked, expected);
            }
            assert!(direction_at(&camera, centre, centre + egui::vec2(90., 90.)).is_none());
        }
    }
}
