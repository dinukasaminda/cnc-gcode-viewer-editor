//! The playground a project's `dx.World` describes, placed in world
//! millimetres and indexed for ground and collision queries.
use super::load::{part_mesh, place};
use super::spec::Build;
use crate::{Error, Result};
use dpo_robot::world::{Item, World};
use std::path::Path;

/// The project's world, if `project.py` built one.
pub fn build_world(root: &Path, build: &Build) -> Result<Option<World>> {
    let Some(spec) = &build.world else {
        return Ok(None);
    };
    let mut items = Vec::with_capacity(spec.items.len());
    for item in &spec.items {
        let fail =
            |m: String| Error::Parse(format!("{}: world item {}: {m}", item.r#where, item.name));
        let mesh_spec = build
            .meshes
            .get(item.mesh)
            .ok_or_else(|| fail(format!("no mesh {}", item.mesh)))?;
        let mut mesh = part_mesh(root, mesh_spec).map_err(fail)?;
        place(&mut mesh, item.rotation_deg, item.origin_mm);
        items.push(Item {
            name: item.name.clone(),
            color_rgb: item.color_rgb,
            vertices_mm: mesh.vertices_mm,
            triangles: mesh.triangles,
        });
    }
    World::new(spec.name.clone(), spec.spawn_mm, spec.spawn_yaw_deg, items)
        .map(Some)
        .map_err(|e| Error::Parse(format!("{}: {e}", spec.r#where)))
}
