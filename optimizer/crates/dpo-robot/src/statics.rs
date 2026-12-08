//! Mass properties, ground contact, support polygon and quasi-static torques.
//!
//! Foot contact points (rounded tips, or the corners of flat pads) within
//! `contact_tolerance_mm` of the lowest one touch the ground. Their vertical
//! reactions carry the weight with the minimum-norm split that balances
//! the moments about the centre of mass (clamped to push only). The load torque
//! on each joint is the moment of the weights and reactions acting on its child
//! subtree about the joint axis; the motor must supply the opposite.
use crate::kinematics::{cross, dot, foot_contacts, link_boxes, mass_points, sub, Posed, V3};
use crate::model::RobotModel;

/// Standard gravity, m/s².
pub const G: f64 = 9.80665;

#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub link: usize,
    pub point: V3,
    /// Vertical ground reaction in newtons.
    pub force_n: f64,
}

#[derive(Clone, Debug)]
pub struct Statics {
    pub com_mm: V3,
    pub contacts: Vec<Contact>,
    /// Convex hull of the contact points (counter-clockwise, XY).
    pub support: Vec<[f64; 2]>,
    /// Signed distance from the centre-of-mass projection to the support
    /// polygon's edges: positive inside (stable), negative outside.
    pub margin_mm: f64,
    /// Load torque about each joint axis in N·m (signed).
    pub torques_nm: Vec<f64>,
}

/// Mass-weighted mean of the links' mass points (see [`mass_points`]).
pub fn center_of_mass(model: &RobotModel, points: &[V3]) -> V3 {
    let total = model.total_mass_kg();
    let sum = model
        .links
        .iter()
        .zip(points)
        .fold([0.; 3], |acc, (link, p)| {
            std::array::from_fn(|i| acc[i] + link.mass_kg * p[i])
        });
    sum.map(|v| v / total)
}

fn cross2(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Counter-clockwise convex hull (monotone chain).
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if sorted.len() < 3 {
        return sorted;
    }
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(2 * sorted.len());
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 {
            Box::new(sorted.iter())
        } else {
            Box::new(sorted.iter().rev())
        };
        for p in iter {
            while hull.len() >= start + 2
                && cross2(hull[hull.len() - 2], hull[hull.len() - 1], *p) <= 1e-12
            {
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull
}

fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length2 = d[0] * d[0] + d[1] * d[1];
    let t = if length2 > 0. {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

/// Signed stability margin of `p` for a support `hull`.
pub fn margin(hull: &[[f64; 2]], p: [f64; 2]) -> f64 {
    match hull.len() {
        0 => f64::NEG_INFINITY,
        1 => -(p[0] - hull[0][0]).hypot(p[1] - hull[0][1]),
        2 => -segment_distance(p, hull[0], hull[1]),
        n => {
            let inside = (0..n).all(|i| cross2(hull[i], hull[(i + 1) % n], p) >= 0.);
            let distance = (0..n)
                .map(|i| segment_distance(p, hull[i], hull[(i + 1) % n]))
                .fold(f64::INFINITY, f64::min);
            if inside {
                distance
            } else {
                -distance
            }
        }
    }
}

fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(a);
    if d.abs() < 1e-9 {
        return None;
    }
    Some(std::array::from_fn(|col| {
        let mut m = a;
        for row in 0..3 {
            m[row][col] = b[row];
        }
        det(m) / d
    }))
}

/// Reactions on the two contacts farthest apart, splitting the weight by where
/// the centre of mass projects onto the line between them.
fn two_point(points: &[[f64; 2]], com: [f64; 2], weight_n: f64) -> Vec<f64> {
    let mut pair = (0, 0, -1.);
    for a in 0..points.len() {
        for b in a + 1..points.len() {
            let d = (points[a][0] - points[b][0]).hypot(points[a][1] - points[b][1]);
            if d > pair.2 {
                pair = (a, b, d);
            }
        }
    }
    let (a, b, length) = pair;
    let mut forces = vec![0.; points.len()];
    if length <= 1e-9 {
        forces.fill(weight_n / points.len() as f64);
        return forces;
    }
    let d = [points[b][0] - points[a][0], points[b][1] - points[a][1]];
    let t = (((com[0] - points[a][0]) * d[0] + (com[1] - points[a][1]) * d[1]) / (length * length))
        .clamp(0., 1.);
    forces[a] = weight_n * (1. - t);
    forces[b] = weight_n * t;
    forces
}

/// Vertical reactions at `points` carrying `weight_n` with its line of action at
/// `com`: the minimum-norm split balancing moments, clamped to push only.
pub fn reactions(points: &[[f64; 2]], com: [f64; 2], weight_n: f64) -> Vec<f64> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![weight_n];
    }
    // F = Aᵀ(AAᵀ)⁻¹b with rows 1, x − x_c, y − y_c and b = (W, 0, 0).
    let rows: [Vec<f64>; 3] = [
        vec![1.; n],
        points.iter().map(|p| p[0] - com[0]).collect(),
        points.iter().map(|p| p[1] - com[1]).collect(),
    ];
    let aat: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| rows[i].iter().zip(&rows[j]).map(|(a, b)| a * b).sum())
    });
    let mut forces: Vec<f64> = match solve3(aat, [weight_n, 0., 0.]) {
        Some(l) => (0..n)
            .map(|k| l[0] * rows[0][k] + l[1] * rows[1][k] + l[2] * rows[2][k])
            .collect(),
        None => return two_point(points, com, weight_n),
    };
    for f in &mut forces {
        *f = f.max(0.);
    }
    let sum: f64 = forces.iter().sum();
    if sum > 0. {
        for f in &mut forces {
            *f *= weight_n / sum;
        }
    } else {
        forces.fill(weight_n / n as f64);
    }
    forces
}

/// Full quasi-static analysis of a posed robot.
pub fn analyze(model: &RobotModel, posed: &Posed, contact_tolerance_mm: f64) -> Statics {
    let boxes = link_boxes(model, posed);
    let points = mass_points(model, posed);
    let com_mm = center_of_mass(model, &points);
    let feet: Vec<(usize, V3)> = model
        .links
        .iter()
        .enumerate()
        .filter(|(_, l)| l.foot)
        .flat_map(|(i, l)| {
            foot_contacts(l, &posed.links[i], &boxes[i])
                .into_iter()
                .map(move |p| (i, p))
        })
        .collect();
    let lowest = feet.iter().map(|(_, p)| p[2]).fold(f64::INFINITY, f64::min);
    let touching: Vec<(usize, V3)> = feet
        .into_iter()
        // A hair wider than the resting search, so every point it counted as
        // touching counts here too despite rounding.
        .filter(|(_, p)| p[2] <= lowest + contact_tolerance_mm + 1e-6)
        .collect();
    let xy: Vec<[f64; 2]> = touching.iter().map(|(_, p)| [p[0], p[1]]).collect();
    let weight = model.total_mass_kg() * G;
    let forces = reactions(&xy, [com_mm[0], com_mm[1]], weight);
    let contacts: Vec<Contact> = touching
        .iter()
        .zip(&forces)
        .map(|((link, point), force)| Contact {
            link: *link,
            point: *point,
            force_n: *force,
        })
        .collect();
    let support = convex_hull(&xy);
    let margin_mm = margin(&support, [com_mm[0], com_mm[1]]);
    let torques_nm = (0..model.joints.len())
        .map(|j| {
            let p = posed.joint_points[j];
            let subtree = model.subtree(j);
            let mut moment = [0.; 3];
            for &l in &subtree {
                let r = sub(points[l], p);
                let f = [0., 0., -model.links[l].mass_kg * G];
                moment = std::array::from_fn(|i| moment[i] + cross(r, f)[i]);
            }
            for c in contacts.iter().filter(|c| subtree.contains(&c.link)) {
                let r = sub(c.point, p);
                moment = std::array::from_fn(|i| moment[i] + cross(r, [0., 0., c.force_n])[i]);
            }
            dot(moment, posed.joint_axes[j]) / 1000.
        })
        .collect();
    Statics {
        com_mm,
        contacts,
        support,
        margin_mm,
        torques_nm,
    }
}
