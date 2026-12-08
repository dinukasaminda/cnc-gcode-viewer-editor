//! Density filter, projection and build filter composition; physical-volume control.
use crate::filter::{self, Filter};
use crate::grid::{ElementKind, Grid};
use crate::overhang::{BuildFilter, Tape};
use crate::projection::Projection;
use crate::Error;

pub(crate) fn design_mean(grid: &Grid, values: &[f64]) -> f64 {
    let (sum, count) = grid
        .kinds
        .iter()
        .zip(values)
        .filter(|(kind, _)| **kind == ElementKind::Design)
        .fold((0., 0usize), |(sum, count), (_, value)| {
            (sum + value, count + 1)
        });
    sum / count.max(1) as f64
}

pub(crate) struct Mapping<'a> {
    pub grid: &'a Grid,
    pub filter: Filter,
    pub projection: Projection,
    pub overhang: Option<BuildFilter>,
    pub cancelled: &'a (dyn Fn() -> bool + Sync),
}
impl Mapping<'_> {
    /// Passive elements remain exact regardless of threshold/sharpness.
    pub fn evaluate(&self, x: &[f64], beta: f64) -> Result<(Vec<f64>, Derivatives), Error> {
        let mut physical = self.filter.densities(self.grid, x, self.cancelled)?;
        let mut derivatives = vec![0.; physical.len()];
        for (e, value) in physical.iter_mut().enumerate() {
            if self.grid.kinds[e] == ElementKind::Design {
                (*value, derivatives[e]) = self.projection.value(*value, beta);
            }
        }
        let overhang = self
            .overhang
            .as_ref()
            .map(|filter| filter.apply(self.grid, &mut physical, self.cancelled))
            .transpose()?;
        Ok((
            physical,
            Derivatives {
                projection: derivatives,
                overhang,
            },
        ))
    }

    /// Chain rule: reverse build layers, projection derivative, then transpose
    /// density filter, for both compliance and volume.
    pub fn gradient(
        &self,
        physical_gradient: &[f64],
        derivatives: &Derivatives,
    ) -> Result<Vec<f64>, Error> {
        let gradient = match (&self.overhang, &derivatives.overhang) {
            (Some(filter), Some(tape)) => {
                filter.gradient(physical_gradient, tape, self.cancelled)?
            }
            _ => physical_gradient.to_vec(),
        };
        let filtered_gradient: Vec<_> = gradient
            .iter()
            .zip(&derivatives.projection)
            .map(|(g, d)| g * d)
            .collect();
        self.filter
            .sensitivities(self.grid, &filtered_gradient, self.cancelled)
    }

    /// A uniform clamped shift retains ordering while restoring physical volume
    /// after a continuation step. Fails if passive-neighbour filtering makes the
    /// target unattainable; never reports an infeasible target as satisfied.
    pub fn balance_volume(&self, x: &mut [f64], beta: f64, target: f64) -> Result<(), Error> {
        let shifted = |shift: f64| -> Vec<f64> {
            x.iter()
                .enumerate()
                .map(|(e, value)| {
                    if self.grid.kinds[e] == ElementKind::Design {
                        (value + shift).clamp(0., 1.)
                    } else {
                        *value
                    }
                })
                .collect()
        };
        let lower = design_mean(self.grid, &self.evaluate(&shifted(-1.), beta)?.0);
        let upper = design_mean(self.grid, &self.evaluate(&shifted(1.), beta)?.0);
        if lower > target + 1e-6 || upper < target - 1e-6 {
            return Err(Error::Request(format!("physical volume target is infeasible at projection beta {beta}; change the filter, build direction, threshold or keep regions")));
        }
        let (mut low, mut high) = (-1., 1.);
        let mut candidate = x.to_vec();
        for _ in 0..36 {
            filter::checkpoint(self.cancelled)?;
            let mid = (low + high) * 0.5;
            candidate = shifted(mid);
            if design_mean(self.grid, &self.evaluate(&candidate, beta)?.0) > target {
                high = mid;
            } else {
                low = mid;
            }
        }
        x.copy_from_slice(&candidate);
        Ok(())
    }
}

pub(crate) struct Derivatives {
    projection: Vec<f64>,
    overhang: Option<Tape>,
}
