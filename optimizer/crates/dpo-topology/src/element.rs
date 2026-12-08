//! Stiffness of a trilinear 8-node hexahedron (unit cube, E = 1).
//!
//! Local node `l` sits at offsets (l & 1, (l >> 1) & 1, (l >> 2) & 1). For a
//! cube of edge h and modulus E the stiffness is E · h · KE, since strains
//! scale with 1/h and the volume with h³. Exact 2×2×2 Gauss quadrature.

pub type Stiffness = [[f64; 24]; 24];

/// Natural coordinates (−1 or +1) of local node `l`.
pub fn corner(l: usize) -> [f64; 3] {
    [l & 1, (l >> 1) & 1, (l >> 2) & 1].map(|b| 2. * b as f64 - 1.)
}

/// Element stiffness for a unit cube with Young's modulus 1 and Poisson's ratio `nu`.
pub fn unit_stiffness(nu: f64) -> Stiffness {
    let factor = 1. / ((1. + nu) * (1. - 2. * nu));
    let mut d = [[0f64; 6]; 6];
    for (i, row) in d.iter_mut().enumerate() {
        for (j, value) in row.iter_mut().enumerate() {
            *value = match (i < 3, j < 3) {
                (true, true) if i == j => factor * (1. - nu),
                (true, true) => factor * nu,
                (false, false) if i == j => factor * (1. - 2. * nu) / 2.,
                _ => 0.,
            };
        }
    }
    let gauss = 1. / 3f64.sqrt();
    let mut ke = [[0f64; 24]; 24];
    for gp in 0..8 {
        let [xi, eta, zeta] = corner(gp).map(|s| s * gauss);
        // Derivatives in physical coordinates: d/dx = 2 d/dξ for a unit cube.
        let mut b = [[0f64; 24]; 6];
        for l in 0..8 {
            let [a, e, z] = corner(l);
            let dx = 2. * 0.125 * a * (1. + e * eta) * (1. + z * zeta);
            let dy = 2. * 0.125 * e * (1. + a * xi) * (1. + z * zeta);
            let dz = 2. * 0.125 * z * (1. + a * xi) * (1. + e * eta);
            let c = 3 * l;
            b[0][c] = dx;
            b[1][c + 1] = dy;
            b[2][c + 2] = dz;
            b[3][c] = dy;
            b[3][c + 1] = dx;
            b[4][c + 1] = dz;
            b[4][c + 2] = dy;
            b[5][c] = dz;
            b[5][c + 2] = dx;
        }
        // Jacobian determinant (1/2)³ with unit weights.
        let weight = 0.125;
        for i in 0..24 {
            let db: [f64; 6] = std::array::from_fn(|r| (0..6).map(|k| d[r][k] * b[k][i]).sum());
            for j in 0..24 {
                ke[j][i] += weight * (0..6).map(|r| b[r][j] * db[r]).sum::<f64>();
            }
        }
    }
    ke
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stiffness_is_symmetric_positive_and_free_of_rigid_motion() {
        let ke = unit_stiffness(0.3);
        for (i, row) in ke.iter().enumerate() {
            assert!(row[i] > 0.);
            for (j, value) in row.iter().enumerate() {
                assert!((value - ke[j][i]).abs() < 1e-12);
            }
        }
        // Translations and an infinitesimal rotation produce no force.
        let rigid: [[f64; 24]; 4] = [
            std::array::from_fn(|k| f64::from(u8::from(k % 3 == 0))),
            std::array::from_fn(|k| f64::from(u8::from(k % 3 == 1))),
            std::array::from_fn(|k| f64::from(u8::from(k % 3 == 2))),
            std::array::from_fn(|k| {
                let [x, y, _] = corner(k / 3);
                match k % 3 {
                    0 => -y,
                    1 => x,
                    _ => 0.,
                }
            }),
        ];
        for mode in rigid {
            for row in &ke {
                let force: f64 = row.iter().zip(mode).map(|(a, b)| a * b).sum();
                assert!(force.abs() < 1e-12, "{force}");
            }
        }
    }
}
