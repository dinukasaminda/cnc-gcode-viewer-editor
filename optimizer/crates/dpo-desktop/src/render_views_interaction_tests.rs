//! Six-view batch: axis-aligned cameras, preview gallery and prefix saving.
use super::Harness;
use crate::render_capture::VIEWS;

#[test]
fn six_view_batch_looks_along_each_axis_square_to_the_model() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    h.app.showroom.angle_rad = 0.7;
    h.click_text("Render");
    h.scroll_to("Render six views", -1.);
    h.click_text("Render six views");
    assert!(h.app.views.error.is_none(), "{:?}", h.app.views.error);
    assert_eq!(h.app.views.queue.len(), 6, "queued for the native GPU pass");
    for (job, (name, direction)) in h.app.views.queue.iter().zip(VIEWS) {
        assert_eq!(job.name, name);
        // The depth row is -0.125 × the direction the camera looks from.
        let depth = job.callback.uniform[2];
        for i in 0..3 {
            assert!(
                (f64::from(depth[i]) + 0.125 * direction[i]).abs() < 1e-6,
                "{name}: {depth:?}"
            );
        }
        assert_eq!(
            &job.callback.presentation[..3],
            &crate::renderer::PLAIN_PRESENTATION[..3],
            "turntable undone"
        );
        assert_eq!(job.callback.presentation[3][3], 0.);
        assert_eq!(job.callback.show_table, name != "bottom", "{name}");
    }
    assert!(h.app.views.busy());
}

#[test]
fn reviewed_views_save_under_a_prefix_and_never_overwrite() {
    let mut h = Harness::new();
    h.click_text("3  Inspection");
    h.click_text("Render");
    h.app.inject_composed_views(&image::RgbaImage::from_pixel(
        32,
        18,
        image::Rgba([20, 160, 140, 255]),
    ));
    h.frame(vec![]);
    h.frame(vec![]);
    assert_eq!(h.app.views.views.len(), 6);
    assert_eq!(
        h.app.status,
        "Six views ready · review them, then Save all views…"
    );
    for (name, _) in VIEWS {
        h.scroll_to(name, -1.);
    }
    h.app.still.settings.name = "shelf".into();
    h.scroll_to("Save all views…", -1.);
    h.click_text("Save all views…");
    let dir = tempfile::tempdir().expect("output folder");
    let dialog = h.app.file_dialog.as_mut().expect("location picker");
    assert_eq!(
        dialog.file_name, "shelf",
        "prefix proposed from the image name"
    );
    dialog.navigate(dir.path());
    h.frame(vec![]);
    h.text("Name prefix");
    h.click_text("Save");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while h.app.views.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.frame(vec![]);
    }
    for (name, _) in VIEWS {
        assert!(
            dir.path().join(format!("shelf_{name}.png")).is_file(),
            "{name}"
        );
    }
    h.scroll_to("Save all views…", -1.);
    h.click_text("Save all views…");
    let dialog = h.app.file_dialog.as_mut().expect("location picker");
    dialog.navigate(dir.path());
    h.frame(vec![]);
    h.click_text("Save");
    assert!(
        h.app.file_dialog.is_some(),
        "existing views keep the picker open"
    );
    h.text(&format!(
        "{} already exists; choose another name prefix",
        dir.path().join("shelf_front.png").display()
    ));
}
