//! Bounded linear density filtering and its transpose derivative.
use crate::grid::{ElementKind, Grid};
use crate::Error;

pub(crate) fn checkpoint(cancelled: &(dyn Fn() -> bool + Sync)) -> Result<(), Error> {
    if cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// Density filter with a linear hat of radius `radius` cells over non-void elements.
pub(crate) struct Filter {
    offsets: Vec<([isize; 3], f64)>,
    sums: Vec<f64>,
}

impl Filter {
    pub fn new(
        grid: &Grid,
        radius: f64,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Self, Error> {
        checkpoint(cancelled)?;
        let reach = radius.ceil().min(400.) as isize;
        let spans = grid
            .cells
            .map(|n| 2 * reach.min(n.saturating_sub(1) as isize) as usize + 1);
        // Conservative upper bound, before allocating or iterating the stencil.
        if spans
            .iter()
            .product::<usize>()
            .saturating_mul(grid.kinds.len())
            > 32_000_000
        {
            return Err(Error::Request(
                "density filter exceeds work budget; reduce filter radius or use a coarser grid"
                    .into(),
            ));
        }

        let mut offsets = Vec::new();
        for dz in -(spans[2] as isize / 2)..=spans[2] as isize / 2 {
            for dy in -(spans[1] as isize / 2)..=spans[1] as isize / 2 {
                for dx in -(spans[0] as isize / 2)..=spans[0] as isize / 2 {
                    let distance = ((dx * dx + dy * dy + dz * dz) as f64).sqrt();
                    let weight = radius - distance;
                    if weight > 0. || (dx, dy, dz) == (0, 0, 0) {
                        offsets.push(([dx, dy, dz], weight.max(1e-9)));
                    }
                }
            }
        }
        let mut filter = Self {
            offsets,
            sums: vec![0.; grid.kinds.len()],
        };
        for e in 0..grid.kinds.len() {
            if e.is_multiple_of(256) {
                checkpoint(cancelled)?;
            }
            if grid.kinds[e] != ElementKind::Void {
                filter.sums[e] = filter.neighbours(grid, e).map(|(_, w)| w).sum();
            }
        }
        Ok(filter)
    }

    fn neighbours<'a>(
        &'a self,
        grid: &'a Grid,
        e: usize,
    ) -> impl Iterator<Item = (usize, f64)> + 'a {
        let c = grid.ijk(e);
        self.offsets.iter().filter_map(move |(d, w)| {
            let p: [isize; 3] = std::array::from_fn(|a| c[a] as isize + d[a]);
            if (0..3).any(|a| p[a] < 0 || p[a] >= grid.cells[a] as isize) {
                return None;
            }
            let f = grid.element(p[0] as usize, p[1] as usize, p[2] as usize);
            (grid.kinds[f] != ElementKind::Void).then_some((f, *w))
        })
    }

    /// Filtered densities; kept-solid elements are pinned to 1.
    pub fn densities(
        &self,
        grid: &Grid,
        x: &[f64],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<f64>, Error> {
        (0..x.len())
            .map(|e| {
                if e.is_multiple_of(256) {
                    checkpoint(cancelled)?;
                }
                Ok(match grid.kinds[e] {
                    ElementKind::Void => 0.,
                    ElementKind::Solid => 1.,
                    ElementKind::Design => {
                        self.neighbours(grid, e).map(|(f, w)| w * x[f]).sum::<f64>() / self.sums[e]
                    }
                })
            })
            .collect()
    }

    /// Chain rule through the filter for design elements.
    pub fn sensitivities(
        &self,
        grid: &Grid,
        d: &[f64],
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<f64>, Error> {
        let mut out = vec![0.; d.len()];
        for (e, value) in d.iter().enumerate() {
            if e.is_multiple_of(256) {
                checkpoint(cancelled)?;
            }
            if grid.kinds[e] != ElementKind::Design {
                continue;
            }
            for (f, w) in self.neighbours(grid, e) {
                out[f] += w * value / self.sums[e];
            }
        }
        Ok(out)
    }
}
