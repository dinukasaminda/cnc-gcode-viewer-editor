//! Forward kinematics of the joint tree and world-space link boxes.
use crate::model::RobotModel;

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];

pub fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn scale(a: V3, s: f64) -> V3 {
    a.map(|v| v * s)
}
pub fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn mul(a: M3, b: M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}
pub fn apply(m: M3, v: V3) -> V3 {
    std::array::from_fn(|i| dot(m[i], v))
}
pub const IDENTITY: M3 = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

/// Rotation by `degrees` about the unit `axis` (Rodrigues).
pub fn axis_angle(axis: V3, degrees: f64) -> M3 {
    let n = scale(axis, 1. / norm(axis));
    let (s, c) = degrees.to_radians().sin_cos();
    let t = 1. - c;
    [
        [
            t * n[0] * n[0] + c,
            t * n[0] * n[1] - s * n[2],
            t * n[0] * n[2] + s * n[1],
        ],
        [
            t * n[0] * n[1] + s * n[2],
            t * n[1] * n[1] + c,
            t * n[1] * n[2] - s * n[0],
        ],
        [
            t * n[0] * n[2] - s * n[1],
            t * n[1] * n[2] + s * n[0],
            t * n[2] * n[2] + c,
        ],
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rotation: M3,
    pub origin: V3,
}

impl Frame {
    pub fn point(&self, local: V3) -> V3 {
        add(apply(self.rotation, local), self.origin)
    }
    pub fn direction(&self, local: V3) -> V3 {
        apply(self.rotation, local)
    }
}

/// World frames of every link and the world position/axis of every joint.
#[derive(Clone, Debug)]
pub struct Posed {
    pub links: Vec<Frame>,
    pub joint_points: Vec<V3>,
    pub joint_axes: Vec<V3>,
}

/// Places the root link at `base` (level) and applies `angles_deg` per joint.
pub fn forward(model: &RobotModel, base: V3, angles_deg: &[f64]) -> Posed {
    let frame = Frame {
        rotation: IDENTITY,
        origin: base,
    };
    forward_from(model, frame, angles_deg)
}

/// Places the root link at the `base` frame (possibly tilted) and applies
/// `angles_deg` per joint.
pub fn forward_from(model: &RobotModel, base: Frame, angles_deg: &[f64]) -> Posed {
    let mut links = vec![
        Frame {
            rotation: IDENTITY,
            origin: [0.; 3],
        };
        model.links.len()
    ];
    links[model.root()] = base;
    let mut joint_points = vec![[0.; 3]; model.joints.len()];
    let mut joint_axes = vec![[0., 0., 1.]; model.joints.len()];
    for j in model.joint_order() {
        let joint = &model.joints[j];
        let (Some(parent), Some(child)) = (
            model.link_index(&joint.parent),
            model.link_index(&joint.child),
        ) else {
            continue;
        };
        let frame = links[parent];
        let point = frame.point(joint.origin_mm);
        let axis = frame.direction(joint.axis);
        let angle = angles_deg.get(j).copied().unwrap_or(0.);
        links[child] = Frame {
            rotation: mul(frame.rotation, axis_angle(joint.axis, angle)),
            origin: point,
        };
        joint_points[j] = point;
        joint_axes[j] = scale(axis, 1. / norm(axis));
    }
    Posed {
        links,
        joint_points,
        joint_axes,
    }
}

/// An oriented box in world space.
#[derive(Clone, Copy, Debug)]
pub struct WorldBox {
    pub center: V3,
    /// Unit axes (columns of the link rotation).
    pub axes: [V3; 3],
    pub half: V3,
}

impl WorldBox {
    pub fn corners(&self) -> [V3; 8] {
        std::array::from_fn(|k| {
            let signs = [k & 1, (k >> 1) & 1, (k >> 2) & 1].map(|b| if b == 1 { 1. } else { -1. });
            (0..3).fold(self.center, |p, i| {
                add(p, scale(self.axes[i], signs[i] * self.half[i]))
            })
        })
    }
}

/// World position of each link's centre of mass.
pub fn mass_points(model: &RobotModel, posed: &Posed) -> Vec<V3> {
    model
        .links
        .iter()
        .zip(&posed.links)
        .map(|(link, frame)| frame.point(link.mass_center_mm()))
        .collect()
}

pub fn link_boxes(model: &RobotModel, posed: &Posed) -> Vec<WorldBox> {
    model
        .links
        .iter()
        .zip(&posed.links)
        .map(|(link, frame)| WorldBox {
            center: frame.point(link.offset_mm),
            axes: std::array::from_fn(|i| std::array::from_fn(|r| frame.rotation[r][i])),
            half: link.shape.half_extents(),
        })
        .collect()
}

/// Lower end of a box clearly longer along one near-vertical axis (a leg
/// segment), treated as a rounded foot so the point does not jump between
/// corners as the segment tilts.
fn rounded_tip(foot: &WorldBox) -> Option<V3> {
    let long = (0..3)
        .max_by(|&a, &b| foot.half[a].total_cmp(&foot.half[b]))
        .expect("three axes");
    let distinct = (0..3)
        .filter(|&i| i != long)
        .all(|i| foot.half[long] > 1.5 * foot.half[i]);
    (distinct && foot.axes[long][2].abs() > 0.3).then(|| {
        let axis = foot.axes[long];
        let sign = if axis[2] > 0. { -1. } else { 1. };
        add(foot.center, scale(axis, sign * foot.half[long]))
    })
}

fn lowest_corners(foot: &WorldBox) -> Vec<V3> {
    let corners = foot.corners();
    let low = corners.iter().map(|c| c[2]).fold(f64::INFINITY, f64::min);
    corners.into_iter().filter(|c| c[2] <= low + 0.5).collect()
}

/// Representative ground point of a foot link: its rounded tip, or the centre
/// of its lowest corners.
pub fn foot_point(foot: &WorldBox) -> V3 {
    if let Some(tip) = rounded_tip(foot) {
        return tip;
    }
    let bottom = lowest_corners(foot);
    let n = bottom.len() as f64;
    let low = bottom.iter().map(|c| c[2]).fold(f64::INFINITY, f64::min);
    [
        bottom.iter().map(|c| c[0]).sum::<f64>() / n,
        bottom.iter().map(|c| c[1]).sum::<f64>() / n,
        low,
    ]
}

/// Points where a foot can touch the ground: a rounded tip, or the corners of
/// a pad (resting flat, its whole bottom face supports).
pub fn contact_points(foot: &WorldBox) -> Vec<V3> {
    match rounded_tip(foot) {
        Some(tip) => vec![tip],
        None => foot.corners().to_vec(),
    }
}

/// Separating-axis test between two oriented boxes.
pub fn boxes_overlap(a: &WorldBox, b: &WorldBox, clearance: f64) -> bool {
    let d = sub(b.center, a.center);
    let mut axes: Vec<V3> = a.axes.iter().chain(&b.axes).copied().collect();
    for i in 0..3 {
        for j in 0..3 {
            let c = cross(a.axes[i], b.axes[j]);
            if norm(c) > 1e-9 {
                axes.push(scale(c, 1. / norm(c)));
            }
        }
    }
    axes.iter().all(|axis| {
        let ra: f64 = (0..3)
            .map(|i| a.half[i] * dot(a.axes[i], *axis).abs())
            .sum();
        let rb: f64 = (0..3)
            .map(|i| b.half[i] * dot(b.axes[i], *axis).abs())
            .sum();
        dot(d, *axis).abs() < ra + rb + clearance
    })
}

/// Contact candidates of a foot link: a rod-like foot touches at its rounded
/// tip; otherwise its sole outline when given, else its box's corners.
pub fn foot_contacts(link: &crate::model::Link, frame: &Frame, foot_box: &WorldBox) -> Vec<V3> {
    match rounded_tip(foot_box) {
        Some(tip) => vec![tip],
        None if !link.sole_mm.is_empty() => link.sole_mm.iter().map(|p| frame.point(*p)).collect(),
        None => foot_box.corners().to_vec(),
    }
}
