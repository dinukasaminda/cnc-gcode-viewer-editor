//! Reproducible synthetic density-sphere export for native rendering qualification.
use dpo_topology::extraction;
use dpo_topology::{ElementKind, Grid};
use std::io::{BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("provide a new OBJ output path")?;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let grid = Grid {
        origin: [-12.; 3],
        voxel_mm: 1.,
        cells: [24; 3],
        kinds: vec![ElementKind::Design; 24 * 24 * 24],
    };
    let density: Vec<f32> = (0..grid.kinds.len())
        .map(|e| {
            let p = grid.center(e);
            (0.5 + 9. - p.iter().map(|v| v * v).sum::<f64>().sqrt()).clamp(0., 1.) as f32
        })
        .collect();
    let surface = extraction::smooth_surface(&grid, &density, &|| false)?;
    let mut writer = BufWriter::new(file);
    writeln!(
        writer,
        "# Synthetic density sphere, millimetres; no solver or physical validation"
    )?;
    for p in &surface.mesh.vertices_mm {
        writeln!(writer, "v {} {} {}", p[0], p[1], p[2])?;
    }
    for [a, b, c] in &surface.mesh.triangles {
        writeln!(writer, "f {} {} {}", a + 1, b + 1, c + 1)?;
    }
    writer.flush()?;
    println!(
        "{} triangles; {:.3} mm^3; {:+.3}% from thresholded voxels",
        surface.mesh.triangles.len(),
        surface.volume_mm3,
        surface.relative_volume_change * 100.
    );
    Ok(())
}
