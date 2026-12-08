//! Desktop snapshot/dirty tracking for the versioned workspace sidecar.
use super::{topology_panel::Sweep, Viewer};
use crate::loader::Model;
use dpo_io::workspace::State;
use dpo_mesh::Mesh;
use std::sync::Arc;

#[derive(Clone, Default)]
pub(super) struct Stamp {
    pub state: State,
    pub generated: Option<Arc<Mesh>>,
}

impl Stamp {
    fn matches(&self, other: &Self) -> bool {
        self.state == other.state
            && match (&self.generated, &other.generated) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl Viewer {
    pub(super) fn workspace_stamp(&self) -> Stamp {
        Stamp {
            state: State {
                bodies: self
                    .model
                    .as_ref()
                    .map_or_else(Vec::new, |m| m.base.bodies.clone()),
                load_cases: self.loads.cases.clone(),
                selected_load: self.loads.selected,
                topology: self.topology.settings,
                topology_loads: self.topology.loads.clone(),
                keep_regions: self.topology.regions.clone(),
                topology_margin_mm: self.topology.margin_mm,
                three_variants: self.topology.sweep == Sweep::Three,
            },
            generated: self
                .model
                .as_ref()
                .and_then(|m| m.base.replacement.as_ref().map(|r| r.mesh.clone())),
        }
    }

    pub(super) fn workspace_unsaved(&self) -> bool {
        !self.saved_workspace.matches(&self.workspace_stamp())
            || self
                .model
                .as_ref()
                .is_some_and(|m| self.bodies.list != m.base.bodies)
            || self.bodies.editing.is_some()
    }

    pub(super) fn restore_workspace_controls(&mut self, model: &Model) {
        self.bodies.list = model.base.bodies.clone();
        if let Some(state) = &model.workspace {
            // A new-body draft is not part of the restored geometry.
            self.bodies.hide_preview = true;
            self.loads.cases = state.load_cases.clone();
            self.loads.selected = state.selected_load;
            self.topology.settings = state.topology;
            self.topology.loads = state.topology_loads.clone();
            self.topology.regions = state.keep_regions.clone();
            self.topology.margin_mm = state.topology_margin_mm;
            self.topology.sweep = if state.three_variants {
                Sweep::Three
            } else {
                Sweep::Single
            };
        }
        self.saved_workspace = Stamp {
            state: model.workspace.clone().unwrap_or_default(),
            generated: model.base.replacement.as_ref().map(|r| r.mesh.clone()),
        };
    }
}
