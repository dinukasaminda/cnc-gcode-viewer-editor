//! `.dhx` robot projects: a folder whose `project.py` builds one robot with
//! the `dhorix` Python module and CadQuery (vendored in `third_party/cadquery`),
//! plus any modules and OBJ meshes it uses. See `docs/dhx/index.html`.
pub mod default_project;
pub mod load;
pub mod python;
pub mod save;
pub mod spec;
pub mod world;

pub use load::{is_project, load, place, project_root, Project};
pub use python::PROJECT_FILE;
pub use save::export_new;
