//! Experimental layerwise voxel support filter in the source coordinate frame.
//!
//! Uses the exact min/max fabrication model in Langelaar (2017), equations 1–2,
//! https://doi.org/10.1007/s00158-016-1522-2, with five supporting cells in 3D.
//! Unlike the paper's smooth approximation, ties use symmetric subgradients.
//! This discrete geometric rule is not a slicer or a printability certificate.
use crate::filter;
use crate::{ElementKind, Error, Grid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Off,
    Voxel45,
}

/// Direction from the first grid layer toward the last, in source coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    PositiveX,
    NegativeX,
    PositiveY,
    NegativeY,
    #[default]
    PositiveZ,
    NegativeZ,
}

impl Direction {
    pub const ALL: [Self; 6] = [
        Self::PositiveZ,
        Self::NegativeZ,
        Self::PositiveX,
        Self::NegativeX,
        Self::PositiveY,
        Self::NegativeY,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PositiveX => "+X",
            Self::NegativeX => "−X",
            Self::PositiveY => "+Y",
            Self::NegativeY => "−Y",
            Self::PositiveZ => "+Z",
            Self::NegativeZ => "−Z",
        }
    }

    fn axis(self) -> (usize, bool) {
        match self {
            Self::PositiveX => (0, true),
            Self::NegativeX => (0, false),
            Self::PositiveY => (1, true),
            Self::NegativeY => (1, false),
            Self::PositiveZ => (2, true),
            Self::NegativeZ => (2, false),
        }
    }
}

/// Disabled by default. Keep the chosen direction while disabled and when saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overhang {
    pub method: Method,
    pub direction: Direction,
}

/// Local threshold-0.5 audit of the final voxel field, not of an extracted mesh.
/// Kept-solid cells are immutable exceptions; unsupported ones are reported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Audit {
    pub unsupported_design_voxels: usize,
    pub unsupported_kept_voxels: usize,
}

const ABSENT: usize = usize::MAX;

pub(crate) struct BuildFilter {
    order: Vec<usize>,
    below: Vec<[usize; 5]>,
}

#[derive(Clone, Copy, Default)]
struct Branch {
    own: f64,
    supports: u8,
}

pub(crate) struct Tape(Vec<Branch>);

impl BuildFilter {
    /// O(5N) storage and work, within the validated topology grid budget.
    pub fn new(
        grid: &Grid,
        settings: Overhang,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Option<Self>, Error> {
        if settings.method == Method::Off {
            return Ok(None);
        }
        let (axis, positive) = settings.direction.axis();
        let a = (axis + 1) % 3;
        let b = (axis + 2) % 3;
        let mut order = Vec::with_capacity(grid.kinds.len());
        let mut below = vec![[ABSENT; 5]; grid.kinds.len()];
        for layer in 0..grid.cells[axis] {
            filter::checkpoint(cancelled)?;
            for v in 0..grid.cells[b] {
                for u in 0..grid.cells[a] {
                    let mut p = [0; 3];
                    p[axis] = if positive {
                        layer
                    } else {
                        grid.cells[axis] - 1 - layer
                    };
                    p[a] = u;
                    p[b] = v;
                    let e = grid.element(p[0], p[1], p[2]);
                    order.push(e);
                    if layer == 0 {
                        continue;
                    }
                    p[axis] = if positive { p[axis] - 1 } else { p[axis] + 1 };
                    for (slot, (du, dv)) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .enumerate()
                    {
                        let Some(i) = p[a].checked_add_signed(du).filter(|i| *i < grid.cells[a])
                        else {
                            continue;
                        };
                        let Some(j) = p[b].checked_add_signed(dv).filter(|j| *j < grid.cells[b])
                        else {
                            continue;
                        };
                        let mut q = p;
                        q[a] = i;
                        q[b] = j;
                        below[e][slot] = grid.element(q[0], q[1], q[2]);
                    }
                }
            }
        }
        Ok(Some(Self { order, below }))
    }

    /// First layer rests on the virtual bed. Else min(blueprint, max(below)).
    /// Solid/void constraints override filtering, with solid exceptions audited.
    pub fn apply(
        &self,
        grid: &Grid,
        values: &mut [f64],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Tape, Error> {
        let mut tape = vec![Branch::default(); values.len()];
        for (n, &e) in self.order.iter().enumerate() {
            if n % 1024 == 0 {
                filter::checkpoint(cancelled)?;
            }
            match grid.kinds[e] {
                ElementKind::Void => {
                    values[e] = 0.;
                    continue;
                }
                ElementKind::Solid => {
                    values[e] = 1.;
                    continue;
                }
                ElementKind::Design => {}
            }
            if self.below[e][0] == ABSENT {
                tape[e].own = 1.;
                continue;
            }
            let support = self.below[e]
                .iter()
                .filter(|s| **s != ABSENT)
                .map(|s| values[*s])
                .fold(0., f64::max);
            let own = if values[e] < support {
                1.
            } else if values[e] > support {
                0.
            } else {
                0.5
            };
            let mut supports = 0;
            if own < 1. {
                for (slot, &s) in self.below[e].iter().enumerate() {
                    if s != ABSENT && values[s] == support {
                        supports |= 1 << slot;
                    }
                }
            }
            tape[e] = Branch { own, supports };
            values[e] = values[e].min(support);
        }
        Ok(Tape(tape))
    }

    /// Reverse layer sweep, including every downstream dependency. At exact
    /// ties split the derivative equally instead of biasing a grid direction.
    pub fn gradient(
        &self,
        gradient: &[f64],
        tape: &Tape,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<f64>, Error> {
        let mut adjoint = gradient.to_vec();
        let mut result = vec![0.; gradient.len()];
        for (n, &e) in self.order.iter().rev().enumerate() {
            if n % 1024 == 0 {
                filter::checkpoint(cancelled)?;
            }
            let branch = tape.0[e];
            result[e] = adjoint[e] * branch.own;
            let count = branch.supports.count_ones();
            if count > 0 {
                let share = adjoint[e] * (1. - branch.own) / f64::from(count);
                for (slot, &s) in self.below[e].iter().enumerate() {
                    if branch.supports & (1 << slot) != 0 {
                        adjoint[s] += share;
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn audit(
        &self,
        grid: &Grid,
        density: &[f64],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Audit, Error> {
        let mut audit = Audit::default();
        for (e, neighbours) in self.below.iter().enumerate() {
            if e % 1024 == 0 {
                filter::checkpoint(cancelled)?;
            }
            if density[e] < 0.5
                || neighbours[0] == ABSENT
                || neighbours
                    .iter()
                    .any(|s| *s != ABSENT && density[*s] >= 0.5)
            {
                continue;
            }
            match grid.kinds[e] {
                ElementKind::Design => audit.unsupported_design_voxels += 1,
                ElementKind::Solid => audit.unsupported_kept_voxels += 1,
                ElementKind::Void => {}
            }
        }
        Ok(audit)
    }
}
