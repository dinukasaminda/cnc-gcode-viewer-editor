use super::*;
use std::io::{BufWriter, Write};

pub struct ExportedMesh {
    pub sha256: String,
    pub byte_length: u64,
}

struct HashingWriter {
    file: BufWriter<File>,
    digest: Sha256,
    byte_length: u64,
}

impl Write for HashingWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.digest.update(&bytes[..written]);
        self.byte_length += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// Export in millimetres using roundtrippable f64 text; refuse an existing file.
/// A failed write can leave a partial new file. It never replaces existing content.
pub fn write_obj_new(path: &Path, mesh: &Mesh) -> Result<ExportedMesh> {
    mesh.validate()?;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut writer = HashingWriter {
        file: BufWriter::new(file),
        digest: Sha256::new(),
        byte_length: 0,
    };
    writeln!(
        writer,
        "# Dhorix Print Optimizer geometry export; units: millimetres"
    )?;
    for [x, y, z] in &mesh.vertices_mm {
        writeln!(writer, "v {x} {y} {z}")?;
    }
    for object in &mesh.objects {
        // Metadata must never inject OBJ records or comments into exported geometry.
        let name: String = object
            .name
            .chars()
            .map(|c| if c.is_control() || c == '#' { '_' } else { c })
            .collect();
        writeln!(
            writer,
            "o {}",
            if name.trim().is_empty() {
                "model"
            } else {
                &name
            }
        )?;
        for [a, b, c] in
            &mesh.triangles[object.first_triangle..object.first_triangle + object.triangle_count]
        {
            writeln!(writer, "f {} {} {}", a + 1, b + 1, c + 1)?;
        }
    }
    writer.flush()?;
    writer.file.get_ref().sync_all()?;
    Ok(ExportedMesh {
        sha256: format!("{:x}", writer.digest.finalize()),
        byte_length: writer.byte_length,
    })
}
