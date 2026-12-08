//! Reference-model placement, import, picking, dropping and budgets.
use super::*;
use crate::props_gltf::tests::{cube_binary, glb};
use dpo_core::MeshFormat;

fn cube_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/synthetic/cube_20mm.obj")
}

fn cube_scene() -> Scene {
    let mesh = dpo_io::import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .expect("cube fixture");
    Scene::build(&mesh, &dpo_mesh::inspect(&mesh).expect("cube report")).expect("cube scene")
}

fn placed(geometry: PropGeometry, position_mm: [f64; 3]) -> Prop {
    Prop {
        use_materials: geometry.has_materials,
        geometry: Arc::new(geometry),
        label: "book".into(),
        placement: Placement {
            position_mm,
            rotation_deg: [0.; 3],
            scale: 1.,
        },
        color: PALETTE[0],
        visible: true,
        in_render: true,
        shape: None,
    }
}

#[test]
fn placement_round_trips_and_bounds_follow_rotation_and_scale() {
    let placement = Placement {
        position_mm: [10., -4., 2.],
        rotation_deg: [30., -45., 120.],
        scale: 2.5,
    };
    let local = [1.5, -2., 0.75];
    let world = placement.place(local);
    let back = placement.unplace_direction(scene::sub(world, placement.position_mm));
    for i in 0..3 {
        assert!((back[i] - local[i]).abs() < 1e-9);
    }
    let geometry = load_geometry(&cube_path(), Some(LengthUnit::Millimetres), 1000).expect("cube");
    assert_eq!(geometry.min_mm, [-10., -10., 0.], "bottom-centre anchor");
    assert_eq!(geometry.max_mm, [10., 10., 20.]);
    assert!(!geometry.has_materials && geometry.parts.len() == 1);
    let mut prop = placed(geometry, [0., 0., 5.]);
    prop.placement.rotation_deg = [0., 0., 45.];
    prop.placement.scale = 2.;
    let (lo, hi) = prop.world_bounds();
    let half_diagonal = 20. * 2_f64.sqrt();
    assert!((hi[0] - half_diagonal).abs() < 1e-9 && (lo[0] + half_diagonal).abs() < 1e-9);
    assert!((lo[2] - 5.).abs() < 1e-9 && (hi[2] - 45.).abs() < 1e-9);
}

#[test]
fn gltf_imports_keep_materials_until_a_flat_colour_is_chosen() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join("book.glb");
    let (document, bin) = cube_binary(true);
    std::fs::write(&path, glb(&document, &bin)).expect("write glb");
    assert!(!needs_units(&path));
    assert!(needs_units(&cube_path()));
    let geometry = load_geometry(&path, None, 1000).expect("glb reference");
    assert!(geometry.has_materials);
    assert!(
        (geometry.max_mm[2] - 100.).abs() < 1e-4,
        "0.1 m becomes 100 mm tall"
    );
    let scene = cube_scene();
    let mut prop = placed(geometry, [0.; 3]);
    let draws = prop.draws(&scene, true);
    assert_eq!(draws.len(), 1);
    assert!(draws[0].texture.is_some());
    assert_eq!(draws[0].rows[3], [0.5, 0.25, 1.0, 1.0]);
    prop.use_materials = false;
    let flat = prop.draws(&scene, false);
    assert!(flat[0].texture.is_none());
    assert_eq!(flat[0].rows[3][3], 0.);
    // Rows map local millimetres into the normalized display frame.
    let rows = flat[0].rows;
    let origin: Vec<f32> = rows[..3].iter().map(|r| r[3]).collect();
    let expected = to_display(&scene, [0.; 3]);
    for i in 0..3 {
        assert!((f64::from(origin[i]) - expected[i]).abs() < 1e-6);
    }
}

#[test]
fn rays_pick_the_nearest_visible_reference_model() {
    let scene = cube_scene();
    let mut set = PropSet::default();
    let geometry =
        Arc::new(load_geometry(&cube_path(), Some(LengthUnit::Millimetres), 1000).expect("cube"));
    for x in [60., 100.] {
        let mut prop = placed(clone_geometry(&geometry), [x, 10., 0.]);
        prop.geometry = geometry.clone();
        set.props.push(prop);
    }
    // A ray travelling along -X from far +X hits the x = 100 model first.
    let ray = Ray {
        origin: to_display(&scene, [500., 10., 10.]),
        direction: [-1., 0., 0.],
    };
    let (index, t) = set.pick(&scene, &ray).expect("hit");
    assert_eq!(index, 1);
    assert!((t * scene.scale_mm - (500. - 110.)).abs() < 1e-6);
    set.props[1].visible = false;
    assert_eq!(set.pick(&scene, &ray).map(|h| h.0), Some(0));
    let miss = Ray {
        origin: to_display(&scene, [500., 300., 10.]),
        direction: [-1., 0., 0.],
    };
    assert!(set.pick(&scene, &miss).is_none());
}

fn clone_geometry(geometry: &PropGeometry) -> PropGeometry {
    PropGeometry {
        file_name: geometry.file_name.clone(),
        sha256: geometry.sha256.clone(),
        mesh: geometry.mesh.clone(),
        min_mm: geometry.min_mm,
        max_mm: geometry.max_mm,
        parts: Vec::new(),
        has_materials: geometry.has_materials,
        notes: Vec::new(),
    }
}

#[test]
fn drop_rests_on_the_first_surface_below_or_the_model_base() {
    let scene = cube_scene();
    let mut set = PropSet::default();
    let book = load_geometry(&cube_path(), Some(LengthUnit::Millimetres), 1000).expect("cube");
    set.props.push(placed(book, [10., 10., 55.]));
    assert_eq!(
        set.drop_onto(0, &scene),
        Some(20.),
        "lands on the cube's top"
    );
    assert!((set.props[0].world_bounds().0[2] - 20.).abs() < 1e-9);
    assert_eq!(
        set.drop_onto(0, &scene),
        Some(20.),
        "resting models stay put"
    );
    set.props[0].placement.position_mm = [80., 10., 33.];
    assert_eq!(
        set.drop_onto(0, &scene),
        Some(0.),
        "beside the model falls to its base"
    );
    assert_eq!(set.drop_onto(5, &scene), None);
}

#[test]
fn duplicates_and_removal_respect_count_and_triangle_budgets() {
    let mut set = PropSet::default();
    assert!(set.duplicate_selected().is_err());
    let book = load_geometry(&cube_path(), Some(LengthUnit::Millimetres), 1000).expect("cube");
    set.props.push(placed(book, [0.; 3]));
    set.selected = Some(0);
    set.duplicate_selected().expect("copy");
    assert_eq!(set.props.len(), 2);
    assert!(
        Arc::ptr_eq(&set.props[0].geometry, &set.props[1].geometry),
        "copies share geometry"
    );
    assert!((set.props[1].placement.position_mm[0] - 20.).abs() < 1e-9);
    assert_eq!(set.selected, Some(1));
    while set.props.len() < MAX_PROPS {
        set.duplicate_selected().expect("within limit");
    }
    assert!(set.duplicate_selected().is_err());
    set.dragging = Some(3);
    set.remove_selected();
    assert_eq!(set.props.len(), MAX_PROPS - 1);
    assert!(set.selected.is_none() && set.dragging.is_none());
    let ctx = egui::Context::default();
    set.props.truncate(1);
    set.import_path = cube_path().display().to_string();
    let budget = MAX_PROP_TRIANGLES;
    assert!(set.total_triangles() < budget);
    set.import_path.clear();
    set.start_import(&ctx);
    assert!(set.error.is_some() && !set.loading());
}

#[test]
fn finished_imports_are_placed_beside_the_model_on_its_base() {
    let scene = cube_scene();
    let mut set = PropSet {
        import_path: cube_path().display().to_string(),
        ..PropSet::default()
    };
    set.start_import(&egui::Context::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut status = None;
    while set.loading() {
        assert!(std::time::Instant::now() < deadline);
        status = set.poll(Some(&scene));
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(status.expect("placed").contains("not exported"));
    let (lo, _) = set.props[0].world_bounds();
    assert!(lo[0] > 20., "beside the 20 mm cube: {lo:?}");
    assert!(lo[2].abs() < 1e-9, "on the model base");
    assert_eq!(set.selected, Some(0));
    set.import_path = "missing.stl".into();
    set.start_import(&egui::Context::default());
    while set.loading() {
        set.poll(Some(&scene));
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(set.error.is_some());
    assert_eq!(set.props.len(), 1);
}
