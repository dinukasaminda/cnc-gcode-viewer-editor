//! Showroom pose, layout, animation and backdrop-loading invariants.
use super::*;
use crate::scene::Scene;
use dpo_core::{LengthUnit, MeshFormat};

fn cube_scene() -> Scene {
    let mesh = dpo_io::import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("cube fixture");
    Scene::build(&mesh, &dpo_mesh::inspect(&mesh).expect("cube report")).expect("cube scene")
}

fn apply(r: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|k| r[i][k] * p[k]).sum())
}

#[test]
fn rotations_are_orthonormal_right_handed_and_compose_with_camera_rows() {
    for axis in Axis::ALL {
        for angle in [0., 0.4, 1.7, -2.9] {
            let r = rotation(axis, angle);
            for i in 0..3 {
                for j in 0..3 {
                    let dot: f64 = (0..3).map(|k| r[i][k] * r[j][k]).sum();
                    assert!((dot - f64::from(u8::from(i == j))).abs() < 1e-12);
                }
            }
            let mut fixed = [0.; 3];
            fixed[axis.index()] = 1.;
            assert_eq!(apply(&r, fixed), fixed, "the turntable axis stays fixed");
            let camera = crate::scene::Camera::default().uniform(1.6, 0, None);
            let composed = compose(camera, &r);
            let p = [0.3, -0.7, 0.45];
            let world = apply(&r, p);
            for row in 0..3 {
                let direct: f64 = (0..3).map(|k| camera[row][k] as f64 * world[k]).sum();
                let folded: f64 = (0..3).map(|k| composed[row][k] as f64 * p[k]).sum();
                assert!((direct - folded).abs() < 1e-6);
                assert_eq!(camera[row][3], composed[row][3]);
            }
        }
    }
    let quarter = rotation(Axis::Z, std::f64::consts::FRAC_PI_2);
    let turned = apply(&quarter, [1., 0., 0.]);
    assert!((turned[1] - 1.).abs() < 1e-12 && turned[0].abs() < 1e-12);
}

#[test]
fn turntable_advances_only_while_playing_wraps_and_bounds_large_frame_gaps() {
    let mut showroom = Showroom::default();
    assert!(!showroom.advance(1.));
    assert_eq!(showroom.angle_rad, 0.);
    showroom.playing = true;
    showroom.speed_deg_per_s = 90.;
    assert!(showroom.advance(0.1));
    assert!((showroom.angle_rad.to_degrees() - 9.).abs() < 1e-9);
    assert!(showroom.advance(5.), "stalled frames advance at most 0.1 s");
    assert!((showroom.angle_rad.to_degrees() - 18.).abs() < 1e-9);
    showroom.reverse = true;
    for _ in 0..3 {
        showroom.advance(0.1);
    }
    assert!((showroom.angle_rad.to_degrees() - 351.).abs() < 1e-9);
    showroom.step(45.);
    assert!((showroom.angle_rad.to_degrees() - 36.).abs() < 1e-9);
    let angle = showroom.angle_rad;
    showroom.advance(f64::NAN);
    showroom.advance(-1.);
    assert_eq!(
        showroom.angle_rad, angle,
        "invalid frame times never move the table"
    );
}

#[test]
fn layouts_rest_vertical_turntables_and_float_tumbled_models_clear_of_the_table() {
    let scene = cube_scene();
    let resting = Layout::new(&scene, Axis::Z, &[]);
    assert!(!resting.floating);
    assert!((resting.table_top + scene.half_extent[2]).abs() < 0.01);
    assert!(resting.table_radius > scene.footprint_radius);
    for axis in [Axis::X, Axis::Y] {
        let tumbling = Layout::new(&scene, axis, &[]);
        assert!(tumbling.floating);
        // Any rotation keeps every vertex above the table top.
        for angle in [0., 0.7, 2.2] {
            let r = rotation(axis, angle);
            for p in &scene.positions {
                let world = apply(&r, p.map(f64::from));
                assert!(world[2] > tumbling.table_top as f64);
            }
        }
    }
    let mut camera = crate::scene::Camera::default();
    camera.fit_points(&resting.fit_points(), 1.);
    let rows = camera.uniform(1., 0, None);
    for p in resting.fit_points() {
        for row in &rows[..2] {
            let clip = (0..3).map(|k| row[k] as f64 * p[k]).sum::<f64>() + row[3] as f64;
            assert!(clip.abs() <= 0.8201);
        }
    }
}

#[test]
fn presentation_rows_carry_table_finish_and_identity_pose_at_rest() {
    let scene = cube_scene();
    let mut showroom = Showroom::default();
    let layout = Layout::new(&scene, Axis::Z, &[]);
    let rows = showroom.uniform_rows(&layout);
    assert_eq!(&rows[..3], &crate::renderer::PLAIN_PRESENTATION[..3]);
    assert_eq!(rows[3][0], 1., "stage enabled");
    assert!(rows[4][..3].iter().all(|c| *c < 0.01), "gloss black");
    showroom.table = TableFinish::White;
    assert!(showroom.uniform_rows(&layout)[4][..3]
        .iter()
        .all(|c| *c > 0.7));
    showroom.custom_table = Color32::from_rgb(255, 0, 0);
    showroom.table = TableFinish::Custom;
    let red = showroom.uniform_rows(&layout)[4];
    assert!(red[0] > 0.99 && red[1] < 0.01 && red[2] < 0.01);
    showroom.table = TableFinish::Black;
    assert_eq!(showroom.custom_table, Color32::from_rgb(255, 0, 0));

    // A vertical turntable spins the table with the model; tumbling leaves it still.
    showroom.playing = true;
    showroom.advance(0.1);
    let spin = showroom.uniform_rows(&layout)[3][3];
    assert!(spin > 0. && (f64::from(spin) - showroom.angle_rad).abs() < 1e-6);
    showroom.advance(0.1);
    assert!(
        showroom.uniform_rows(&layout)[3][3] > spin,
        "table keeps turning"
    );
    showroom.axis = Axis::X;
    assert_eq!(
        showroom.uniform_rows(&Layout::new(&scene, Axis::X, &[]))[3][3],
        0.
    );
}

#[test]
fn cover_uv_crops_without_stretching() {
    let wide = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 200.));
    let uv = cover_uv([640, 400], wide);
    assert!((uv.width() - 1.).abs() < 1e-6);
    assert!((uv.width() / uv.height() * 640. / 400. - 4.).abs() < 1e-4);
    let tall = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200., 800.));
    let uv = cover_uv([640, 400], tall);
    assert!((uv.height() - 1.).abs() < 1e-6 && uv.width() < 1.);
    assert_eq!(uv.center(), egui::pos2(0.5, 0.5));
}

#[test]
fn backdrops_generate_and_custom_images_decode_within_limits() {
    for kind in Backdrop::ALL {
        let image = backdrop_image(kind, true);
        assert_eq!(image.size, [640, 400]);
    }
    let dark = backdrop_image(Backdrop::Charcoal, true);
    let light = backdrop_image(Backdrop::Studio, true);
    let mean = |image: &ColorImage| {
        image.pixels.iter().map(|p| p.r() as u64).sum::<u64>() / image.pixels.len() as u64
    };
    assert!(mean(&light) > mean(&dark) + 100);

    let dir = tempfile::tempdir().expect("temporary directory");
    let source =
        image::RgbImage::from_fn(30, 20, |x, y| image::Rgb([x as u8 * 8, y as u8 * 12, 90]));
    let png = dir.path().join("wall.png");
    let jpeg = dir.path().join("wall.jpg");
    source.save(&png).expect("write png");
    source.save(&jpeg).expect("write jpeg");
    for path in [&png, &jpeg] {
        let decoded = decode_backdrop(path).expect("supported backdrop");
        assert_eq!(decoded.size, [30, 20]);
    }
    let text = dir.path().join("notes.png");
    std::fs::write(&text, b"not an image").expect("write text");
    assert!(decode_backdrop(&text).is_err());
    assert!(decode_backdrop(&dir.path().join("missing.png")).is_err());
    let large = dir.path().join("large.png");
    let file = std::fs::File::create(&large).expect("create large file");
    file.set_len(MAX_BACKDROP_BYTES + 1)
        .expect("sparse oversize file");
    assert!(decode_backdrop(&large)
        .expect_err("oversize file")
        .contains("limited"));
}

#[test]
fn lighting_modes_reach_the_gpu_and_spot_free_backdrops_drop_the_beam() {
    let scene = cube_scene();
    let layout = Layout::new(&scene, Axis::Z, &[]);
    let mut showroom = Showroom::default();
    for (lighting, code) in [
        (Lighting::Spotlight, 0.),
        (Lighting::Soft, 1.),
        (Lighting::Off, 2.),
    ] {
        showroom.lighting = lighting;
        assert_eq!(showroom.uniform_rows(&layout)[6], [code, 0., 0., 0.]);
    }
    let (w, h) = (640, 400);
    let brightness = |image: &ColorImage, u: f32, v: f32| {
        let p = image.pixels[(v * h as f32) as usize * w + (u * w as f32) as usize];
        p.r() as u32 + p.g() as u32 + p.b() as u32
    };
    for kind in [Backdrop::Charcoal, Backdrop::Midnight, Backdrop::Sunset] {
        let (spot, soft) = (backdrop_image(kind, true), backdrop_image(kind, false));
        // Beam just under the light and the floor pool are spotlight-only features.
        assert!(brightness(&spot, 0.5, 0.25) > brightness(&soft, 0.5, 0.25) + 30);
        assert!(brightness(&spot, 0.5, 0.8) > brightness(&soft, 0.5, 0.8) + 30);
        // The soft wash stays even across the wall instead of peaking in the middle.
        let spread = brightness(&soft, 0.5, 0.3).abs_diff(brightness(&soft, 0.2, 0.3));
        let peaked = brightness(&spot, 0.5, 0.3).abs_diff(brightness(&spot, 0.2, 0.3));
        assert!(spread < peaked, "{spread} vs {peaked}");
    }
    showroom.lighting = Lighting::Soft;
    assert!(matches!(
        showroom.backdrop_source(),
        BackdropSource::Preset(Backdrop::Charcoal, false)
    ));
}
