mod app;
mod brush_disk;
mod brush_path;
mod face_sets;
mod file_dialog;
mod loader;
mod mesh_benchmark;
mod optimization;
mod overhang_live;
mod pick_index;
mod prop_renderer;
mod props;
mod props_gltf;
mod props_shapes;
mod regions;
mod render_capture;
mod renderer;
mod robot_view;
mod scene;
mod section;
mod section_cap;
mod section_live;
mod section_metrics;
mod selection;
mod shape_editor;
mod showroom;
mod symmetry_live;
mod view_cube;

const LOGO_PNG: &[u8] = include_bytes!("../../../logo.png");

use clap::{Parser, ValueEnum};
use dpo_core::LengthUnit;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Parser)]
#[command(
    version,
    about = "Dhorix native mesh viewer — inspect geometry without changing its source"
)]
struct Args {
    /// Headless synthetic CPU benchmark; writes a new JSON report and exits.
    #[arg(long, conflicts_with_all = ["input", "demo", "screenshot", "section", "panel", "view", "reference", "render_image", "render_views"])]
    benchmark_mesh: Option<PathBuf>,
    /// Even synthetic triangle count (2..250000); only with --benchmark-mesh.
    #[arg(long, default_value_t = 250000, requires = "benchmark_mesh")]
    benchmark_triangles: usize,
    /// Measured repetitions after one warmup (1..10).
    #[arg(long, default_value_t = 5, requires = "benchmark_mesh")]
    benchmark_repeats: usize,
    /// STL/OBJ require units; 3MF and .dpo projects use recorded units.
    input: Option<PathBuf>,
    #[arg(long, value_enum, requires = "input")]
    units: Option<Units>,
    /// Load the bundled synthetic ledge in millimetres.
    #[arg(long, conflicts_with = "input")]
    demo: bool,
    #[arg(long, value_enum, default_value = "edges")]
    view: View,
    /// Initial workspace/tool. 'topology' opens Structural Analysis → Topology.
    #[arg(long, value_enum, default_value = "model")]
    panel: InitialPanel,
    /// Open the independent section panel alongside any workflow stage.
    #[arg(long)]
    section: bool,
    /// Capture the loaded viewer to a new PNG and exit (for visual QA).
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Display-only reference model for Inspection: GLB/glTF/3MF, or STL/OBJ in mm.
    #[arg(long)]
    reference: Option<PathBuf>,
    /// Render the loaded view to a new Full HD PNG (High quality) and exit.
    #[arg(long, conflicts_with = "screenshot")]
    render_image: Option<PathBuf>,
    /// Render front/back/left/right/top/bottom views as new PREFIX_<view>.png files and exit.
    #[arg(long, conflicts_with_all = ["screenshot", "render_image"])]
    render_views: Option<PathBuf>,
    /// Open the Robot lab with a robot: walker, wave, or a robot parts folder.
    #[arg(long)]
    robot: Option<String>,
    /// With --robot: simulate and play "gait" or a motion preset such as wave_hello.
    #[arg(long, requires = "robot")]
    robot_play: Option<String>,
    /// With --robot: joint angles in degrees, e.g. "head_yaw=40,tail_yaw=-25".
    #[arg(long, requires = "robot")]
    robot_pose: Option<String>,
    /// With --robot: camera "yaw,pitch,zoom" in degrees and a zoom factor,
    /// e.g. "35,22,1" (the default) or "20,60,4" for a close look down.
    #[arg(long, requires = "robot")]
    robot_view: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum InitialPanel {
    Model,
    Optimize,
    Inspect,
    Structure,
    Topology,
    Printer,
    Export,
    Section,
}

impl InitialPanel {
    fn stage(self) -> app::Panel {
        match self {
            Self::Model | Self::Section => app::Panel::Model,
            Self::Optimize => app::Panel::Optimize,
            Self::Inspect => app::Panel::Inspect,
            Self::Structure | Self::Topology => app::Panel::Structure,
            Self::Printer => app::Panel::Printer,
            Self::Export => app::Panel::Export,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Units {
    Mm,
    Cm,
    M,
    In,
}
impl From<Units> for LengthUnit {
    fn from(u: Units) -> Self {
        match u {
            Units::Mm => Self::Millimetres,
            Units::Cm => Self::Centimetres,
            Units::M => Self::Metres,
            Units::In => Self::Inches,
        }
    }
}
#[derive(Clone, Copy, ValueEnum)]
enum View {
    Solid,
    Edges,
    Wireframe,
    Normals,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Finder starts app bundles in "/"; resolve typed relative paths from home.
    if std::env::current_dir().is_ok_and(|dir| dir == std::path::Path::new("/")) {
        if let Some(home) = std::env::var_os("HOME") {
            let _ = std::env::set_current_dir(home);
        }
    }
    let args = Args::parse();
    if let Some(path) = &args.benchmark_mesh {
        mesh_benchmark::run(path, args.benchmark_triangles, args.benchmark_repeats)?;
        return Ok(());
    }
    if args.screenshot.is_some()
        && !args.demo
        && (args.input.is_none()
            || (args.units.is_none()
                && !args
                    .input
                    .as_ref()
                    .is_some_and(|p| uses_embedded_units(p) || is_project(p))))
    {
        return Err(
            "--screenshot requires --demo, a 3MF/.dpo path, or an STL/OBJ path with --units".into(),
        );
    }
    if args
        .screenshot
        .as_ref()
        .is_some_and(|p| std::fs::symlink_metadata(p).is_ok())
    {
        return Err("screenshot destination already exists".into());
    }
    if let Some(path) = &args.render_image {
        if !args.demo && args.input.is_none() {
            return Err("--render-image requires --demo or a model path".into());
        }
        if std::fs::symlink_metadata(path).is_ok() {
            return Err("render destination already exists".into());
        }
    }
    let failure = Arc::new(Mutex::new(None));
    let screenshot_path = args.screenshot.clone();
    let render_path = args.render_image.clone();
    let app_failure = failure.clone();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(eframe::icon_data::from_png_bytes(LOGO_PNG)?)
            .with_inner_size([1240., 820.])
            .with_min_inner_size([850., 600.]),
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 32,
        multisampling: 0,
        ..Default::default()
    };
    let mode = match args.view {
        View::Solid => 0,
        View::Edges => 1,
        View::Wireframe => 2,
        View::Normals => 3,
    };
    eframe::run_native(
        "Dhorix Print Optimizer",
        options,
        Box::new(move |cc| {
            let mut viewer = app::Viewer::new(
                cc,
                args.input,
                args.units.map(Into::into),
                args.demo,
                args.screenshot,
                mode,
                app_failure,
            );
            viewer.set_panel(args.panel.stage());
            if matches!(args.panel, InitialPanel::Topology) {
                viewer.open_topology();
            }
            viewer.set_section_open(args.section || matches!(args.panel, InitialPanel::Section));
            if let Some(robot) = &args.robot {
                viewer.open_robot_lab_with(robot, args.robot_play.as_deref());
                if let Some(pose) = &args.robot_pose {
                    viewer.set_robot_pose(pose);
                }
                if let Some(view) = &args.robot_view {
                    viewer.set_robot_view(view);
                }
            }
            if let Some(path) = args.reference {
                viewer.import_reference(path, &cc.egui_ctx);
            }
            if let Some(path) = args.render_image {
                viewer.render_on_load(path);
            }
            if let Some(prefix) = args.render_views {
                viewer.render_views_on_load(prefix);
            }
            Ok(Box::new(viewer))
        }),
    )?;
    if let Some(error) = failure.lock().unwrap().take() {
        return Err(error.into());
    }
    if render_path.is_some_and(|path| !path.is_file()) {
        return Err("viewer closed before saving the requested render".into());
    }
    if screenshot_path.is_some_and(|path| !path.is_file()) {
        return Err("viewer closed before saving the requested screenshot".into());
    }
    Ok(())
}

fn uses_embedded_units(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
}

fn is_project(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dpo"))
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn headless_benchmark_is_exclusive_with_viewer_launch_inputs() {
        let args = Args::try_parse_from(["dpo-desktop", "--benchmark-mesh", "new.json"])
            .expect("headless mode");
        assert_eq!(args.benchmark_triangles, 250000);
        assert_eq!(args.benchmark_repeats, 5);
        for flag in ["--demo", "--section"] {
            assert!(
                Args::try_parse_from(["dpo-desktop", "--benchmark-mesh", "new.json", flag])
                    .is_err()
            );
        }
        assert!(Args::try_parse_from(["dpo-desktop", "--benchmark-triangles", "20"]).is_err());
        assert!(Args::try_parse_from(["dpo-desktop"]).is_ok());
    }

    #[test]
    fn section_launch_supports_any_workflow_stage_and_the_legacy_argument() {
        for (name, stage) in [
            ("model", app::Panel::Model),
            ("optimize", app::Panel::Optimize),
            ("inspect", app::Panel::Inspect),
            ("structure", app::Panel::Structure),
            ("topology", app::Panel::Structure),
            ("printer", app::Panel::Printer),
            ("export", app::Panel::Export),
        ] {
            let args = Args::try_parse_from(["dpo-desktop", "--panel", name, "--section"])
                .expect("workflow plus section tool");
            assert!(args.panel.stage() == stage);
            assert!(args.section);
        }
        let legacy = Args::try_parse_from(["dpo-desktop", "--panel", "section"])
            .expect("existing section launch command");
        assert!(matches!(legacy.panel, InitialPanel::Section));
        assert!(legacy.panel.stage() == app::Panel::Model);
    }
}
