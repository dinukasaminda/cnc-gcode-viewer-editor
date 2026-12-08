//! Still-render sizing, destination safety and linear-light compositing.
use super::*;

fn settings(size: OutputSize, quality: Quality) -> RenderSettings {
    RenderSettings {
        size,
        quality,
        ..RenderSettings::default()
    }
}

#[test]
fn sizes_resolve_and_supersampling_shrinks_to_fit_gpu_limits() {
    let viewport = [1200, 700];
    let full_hd = settings(OutputSize::FullHd, Quality::High);
    assert_eq!(
        resolve_size(&full_hd, viewport, 8192),
        Ok(([1920, 1080], 2))
    );
    let ultra_4k = settings(OutputSize::Uhd, Quality::Ultra);
    assert_eq!(
        resolve_size(&ultra_4k, viewport, 16384),
        Ok(([3840, 2160], 2)),
        "pixel budget"
    );
    assert_eq!(
        resolve_size(&ultra_4k, viewport, 4096),
        Ok(([3840, 2160], 1)),
        "edge limit"
    );
    let current = settings(OutputSize::Viewport, Quality::Standard);
    assert_eq!(resolve_size(&current, viewport, 8192), Ok((viewport, 1)));
    let mut custom = settings(OutputSize::Custom, Quality::High);
    custom.custom_size = [10, 500];
    assert!(resolve_size(&custom, viewport, 8192).is_err());
    custom.custom_size = [9000, 500];
    assert!(resolve_size(&custom, viewport, 16384).is_err());
    custom.custom_size = [800, 600];
    assert!(
        resolve_size(&custom, viewport, 700).is_err(),
        "beyond device textures"
    );
}

#[test]
fn destinations_must_be_new_png_files() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let existing = dir.path().join("taken.png");
    std::fs::write(&existing, b"keep").expect("existing file");
    assert!(validate_path(&existing.display().to_string()).is_err());
    assert!(validate_path(&dir.path().join("photo.jpg").display().to_string()).is_err());
    let fresh = dir.path().join("render.PNG");
    assert_eq!(
        validate_path(&format!("  {}  ", fresh.display())),
        Ok(fresh.clone())
    );
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
    save_png_new(&fresh, &image).expect("first save");
    assert!(save_png_new(&fresh, &image).is_err(), "never overwrites");
    assert_eq!(std::fs::read(&existing).expect("untouched"), b"keep");
}

/// 2×2 render: one opaque white sample, three empty ones.
fn quarter_white() -> Vec<u8> {
    let mut raw = vec![0; 16];
    raw[..4].copy_from_slice(&[255, 255, 255, 255]);
    raw
}

#[test]
fn supersampled_coverage_becomes_alpha_or_blends_with_the_background() {
    let transparent =
        compose(&quarter_white(), [2, 2], 2, &Background::Transparent).expect("compose");
    assert_eq!(transparent.dimensions(), (1, 1));
    assert_eq!(
        transparent.get_pixel(0, 0).0,
        [255, 255, 255, 64],
        "colour unpremultiplied"
    );
    let black =
        compose(&quarter_white(), [2, 2], 2, &Background::Solid([0, 0, 0])).expect("compose");
    // A quarter of linear white encodes to sRGB ≈ 137, not 64: blending is linear.
    assert_eq!(black.get_pixel(0, 0).0, [137, 137, 137, 255]);
    let empty = compose(&[0; 16], [2, 2], 2, &Background::Transparent).expect("compose");
    assert_eq!(empty.get_pixel(0, 0).0, [0, 0, 0, 0]);
    let opaque = compose(
        &[10, 20, 30, 255],
        [1, 1],
        1,
        &Background::Solid([255, 0, 0]),
    )
    .expect("compose");
    assert_eq!(
        opaque.get_pixel(0, 0).0,
        [10, 20, 30, 255],
        "covered pixels keep their colour"
    );
    assert!(compose(&[0; 12], [2, 2], 2, &Background::Transparent).is_err());
    assert!(compose(&[0; 36], [3, 3], 2, &Background::Transparent).is_err());
}

#[test]
fn backdrops_cover_the_output_without_stretching() {
    // Left half red, right half blue; a tall output crops to the centre columns.
    let mut pixels = vec![Color32::RED; 8];
    for (i, p) in pixels.iter_mut().enumerate() {
        if i % 4 >= 2 {
            *p = Color32::BLUE;
        }
    }
    let backdrop = Background::Image(Arc::new(ColorImage::new([4, 2], pixels)));
    let wide = compose(&[0; 4 * 8 * 4], [8, 4], 1, &backdrop).expect("wide");
    assert_eq!(wide.get_pixel(0, 2).0, [255, 0, 0, 255]);
    assert_eq!(wide.get_pixel(7, 2).0, [0, 0, 255, 255]);
    let tall = compose(&[0; 2 * 8 * 4], [2, 8], 1, &backdrop).expect("tall");
    let left = tall.get_pixel(0, 4).0;
    let right = tall.get_pixel(1, 4).0;
    assert!(
        left[0] > left[2] && right[2] > right[0],
        "centre crop keeps both halves"
    );
}

#[test]
fn image_names_become_safe_file_stems() {
    assert_eq!(image_stem("  shelf render.png "), "shelf render");
    assert_eq!(image_stem("a/b\\c:d"), "a-b-c-d");
    assert_eq!(image_stem("   "), "render");
    assert_eq!(image_stem(".png"), "render");
}

#[test]
fn six_views_are_named_by_prefix_and_saved_all_or_nothing() {
    let dir = tempfile::tempdir().expect("output folder");
    let prefix = dir.path().join("shelf v2.png");
    let paths = view_paths(&prefix);
    let names: Vec<String> = paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "shelf v2_front.png",
            "shelf v2_back.png",
            "shelf v2_left.png",
            "shelf v2_right.png",
            "shelf v2_top.png",
            "shelf v2_bottom.png"
        ]
    );
    let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([9, 8, 7, 255]));
    assert!(
        save_views_new(&prefix, std::slice::from_ref(&image)).is_err(),
        "all six are required"
    );
    std::fs::write(&paths[4], b"keep").expect("occupy the top view");
    let six = vec![image.clone(); 6];
    assert!(save_views_new(&prefix, &six)
        .expect_err("existing view")
        .contains("already exists"));
    assert!(
        paths.iter().enumerate().all(|(i, p)| i == 4 || !p.exists()),
        "nothing written"
    );
    std::fs::remove_file(&paths[4]).expect("free the name");
    let saved = save_views_new(&prefix, &six).expect("six new files");
    assert!(saved.iter().all(|p| p.is_file()));
}
