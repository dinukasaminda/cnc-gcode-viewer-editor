//! Smooth tanh Heaviside projection, independently implemented from its formula.
//! See https://scikit-topt.readthedocs.io/en/latest/formulation.html#heaviside-projection
//! A single threshold is not a robust erosion/dilation manufacturing constraint.
use crate::Error;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Off,
    SmoothHeaviside,
}

/// Parameters remain stored when the method is off, including across project saves.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub method: Method,
    /// Target beta, reached gradually from 1 by doubling every 20 iterations or
    /// when a stage settles. Short runs report the beta they actually reached.
    pub sharpness: f64,
    /// Intermediate-density threshold eta (not the extraction threshold).
    pub threshold: f64,
}
impl Default for Projection {
    fn default() -> Self {
        Self {
            method: Method::Off,
            sharpness: 8.,
            threshold: 0.5,
        }
    }
}
impl Projection {
    pub fn validate(&self) -> Result<(), Error> {
        if !self.sharpness.is_finite()
            || !(1.0..=16.).contains(&self.sharpness)
            || !self.threshold.is_finite()
            || !(0.1..=0.9).contains(&self.threshold)
        {
            return Err(Error::Request(
                "projection sharpness must be 1–16 and threshold 0.1–0.9".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn target(&self) -> f64 {
        match self.method {
            Method::Off => 0.,
            Method::SmoothHeaviside => self.sharpness,
        }
    }
    /// Returns physical density and derivative with respect to filtered density.
    /// Internal callers validate settings and supply densities in [0, 1].
    pub(crate) fn value(&self, density: f64, beta: f64) -> (f64, f64) {
        if beta == 0. {
            return (density, 1.);
        }
        let low = (beta * self.threshold).tanh();
        let denominator = low + (beta * (1. - self.threshold)).tanh();
        let t = (beta * (density - self.threshold)).tanh();
        ((low + t) / denominator, beta * (1. - t * t) / denominator)
    }
}
