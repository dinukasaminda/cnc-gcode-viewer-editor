//! A playground around the robot: solid items (floor, steps, walls, pits) in
//! world millimetres, the ground height under a point and whether a point is
//! inside a solid.
//!
//! The robot's own simulations (settling, gaits, motions) run on level ground;
//! [`World::place`] then sets the result at the spawn point on the highest
//! upward-facing surface under the supporting feet and reports uneven ground
//! and items the robot passes through. That is a placement check, not a
//! simulation of walking over terrain.
use crate::kinematics::{
    add, apply, axis_angle, cross, foot_contacts, forward_from, link_boxes, mul, sub, Frame, V3,
};
use crate::model::RobotModel;
use std::collections::HashMap;

/// Most triangles a world may hold.
pub const MAX_TRIANGLES: usize = 2_000_000;
/// Most cells of the lookup grid.
const MAX_CELLS: f64 = 4_000_000.;
/// Surfaces steeper than this do not carry a foot (cosine of 60°).
const MIN_UP: f64 = 0.5;
/// A foot reaches surfaces up to this far above the level it stood on.
pub const CLIMB_MM: f64 = 30.;

/// One solid of the world.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub color_rgb: [u8; 3],
    pub vertices_mm: Vec<V3>,
    pub triangles: Vec<[usize; 3]>,
}

/// The playground and a grid of its triangles for height and inside queries.
#[derive(Clone, Debug)]
pub struct World {
    pub name: String,
    pub spawn_mm: [f64; 2],
    pub spawn_yaw_deg: f64,
    pub items: Vec<Item>,
    lo: [f64; 2],
    cell: f64,
    /// Cell → (item, triangle) whose XY bounds overlap it.
    grid: HashMap<(i64, i64), Vec<(u32, u32)>>,
}

/// Where a posed robot stands in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Root frame in the world.
    pub base: Frame,
    /// Ground height under the supporting feet, millimetres.
    pub ground_mm: f64,
    /// The supporting feet stand on surfaces of different heights (more than
    /// the contact tolerance apart): the robot is shown on the highest.
    pub uneven: bool,
    /// Some supporting foot points have no surface under them (a pit or the
    /// world's edge).
    pub unsupported: bool,
    /// World items the robot's meshes pass into.
    pub hits: Vec<String>,
}

impl World {
    /// Indexes `items`; fails when there are too many triangles or bad values.
    pub fn new(
        name: String,
        spawn_mm: [f64; 2],
        spawn_yaw_deg: f64,
        items: Vec<Item>,
    ) -> Result<Self, crate::Error> {
        let bad = |m: String| crate::Error::Invalid(format!("world {name}: {m}"));
        let total: usize = items.iter().map(|i| i.triangles.len()).sum();
        if total > MAX_TRIANGLES {
            return Err(bad(format!("{total} triangles (at most {MAX_TRIANGLES})")));
        }
        if !spawn_mm
            .iter()
            .chain([&spawn_yaw_deg])
            .all(|v| v.is_finite())
        {
            return Err(bad("spawn must be finite".into()));
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for item in &items {
            if let Some(t) = item
                .triangles
                .iter()
                .flatten()
                .find(|&&v| v >= item.vertices_mm.len())
            {
                return Err(bad(format!("{}: no vertex {t}", item.name)));
            }
            for v in &item.vertices_mm {
                if !v.iter().all(|c| c.is_finite()) {
                    return Err(bad(format!("{}: vertex not finite", item.name)));
                }
                for k in 0..2 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
        }
        if total == 0 {
            lo = [0.; 2];
            hi = [1.; 2];
        }
        let area = (hi[0] - lo[0]).max(1.) * (hi[1] - lo[1]).max(1.);
        let cell = 20f64.max((area / MAX_CELLS).sqrt());
        let mut world = Self {
            name,
            spawn_mm,
            spawn_yaw_deg,
            items,
            lo,
            cell,
            grid: HashMap::new(),
        };
        for (i, item) in world.items.iter().enumerate() {
            for (t, tri) in item.triangles.iter().enumerate() {
                let p = tri.map(|v| item.vertices_mm[v]);
                let (a, b) = (world.cell_of(min2(&p)), world.cell_of(max2(&p)));
                for x in a.0..=b.0 {
                    for y in a.1..=b.1 {
                        world
                            .grid
                            .entry((x, y))
                            .or_default()
                            .push((i as u32, t as u32));
                    }
                }
            }
        }
        Ok(world)
    }

    fn cell_of(&self, p: [f64; 2]) -> (i64, i64) {
        (
            ((p[0] - self.lo[0]) / self.cell).floor() as i64,
            ((p[1] - self.lo[1]) / self.cell).floor() as i64,
        )
    }

    /// Heights (z) where the vertical line through (x, y) crosses each
    /// triangle near it, with the triangle's upward normal component.
    fn crossings(&self, x: f64, y: f64) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        self.crossing_normals(x, y).map(|(i, z, n)| (i, z, n[2]))
    }

    /// Like `crossings`, with each triangle's unit normal.
    fn crossing_normals(&self, x: f64, y: f64) -> impl Iterator<Item = (usize, f64, V3)> + '_ {
        // A tiny offset keeps the line off shared edges and vertices.
        let (x, y) = (x + 1.234_567e-5, y + 2.718_281e-5);
        let cell = self.cell_of([x, y]);
        self.grid
            .get(&cell)
            .into_iter()
            .flatten()
            .filter_map(move |&(i, t)| {
                let item = &self.items[i as usize];
                let [a, b, c] = item.triangles[t as usize].map(|v| item.vertices_mm[v]);
                let n = cross(sub(b, a), sub(c, a));
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if n[2].abs() < 1e-12 || len == 0. {
                    return None;
                }
                // Barycentric test in XY.
                let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                let l1 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / d;
                let l2 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / d;
                let l3 = 1. - l1 - l2;
                (l1 >= 0. && l2 >= 0. && l3 >= 0.).then(|| {
                    let z = l1 * a[2] + l2 * b[2] + l3 * c[2];
                    (i as usize, z, [n[0] / len, n[1] / len, n[2] / len])
                })
            })
    }

    /// The highest upward-facing surface at (x, y), if any.
    pub fn height_at(&self, x: f64, y: f64) -> Option<f64> {
        self.crossings(x, y)
            .filter(|&(_, _, up)| up >= MIN_UP)
            .map(|(_, z, _)| z)
            .max_by(f64::total_cmp)
    }

    /// The highest upward-facing surface at (x, y) no higher than `top`.
    pub fn ground_at(&self, x: f64, y: f64, top: f64) -> Option<f64> {
        self.crossings(x, y)
            .filter(|&(_, z, up)| up >= MIN_UP && z <= top)
            .map(|(_, z, _)| z)
            .max_by(f64::total_cmp)
    }

    /// Like [`World::ground_at`], with the surface's unit normal.
    pub fn surface_at(&self, x: f64, y: f64, top: f64) -> Option<(f64, V3)> {
        self.crossing_normals(x, y)
            .filter(|&(_, z, n)| n[2] >= MIN_UP && z <= top)
            .map(|(_, z, n)| (z, n))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The item whose closed surface encloses `p` (an odd number of surface
    /// crossings above it), if any.
    pub fn inside(&self, p: V3) -> Option<usize> {
        let mut count: HashMap<usize, usize> = HashMap::new();
        for (i, z, _) in self.crossings(p[0], p[1]) {
            if z > p[2] {
                *count.entry(i).or_default() += 1;
            }
        }
        count
            .into_iter()
            .filter(|(_, n)| n % 2 == 1)
            .map(|(i, _)| i)
            .min()
    }

    /// The spawn frame: turned by the spawn heading, moved to the spawn point.
    pub fn spawn(&self) -> Frame {
        Frame {
            rotation: axis_angle([0., 0., 1.], self.spawn_yaw_deg),
            origin: [self.spawn_mm[0], self.spawn_mm[1], 0.],
        }
    }

    /// Places a robot that rests at `base` on level ground (z = 0) with joint
    /// `angles`: at the spawn point on the ground under its supporting feet,
    /// the highest surface up to [`CLIMB_MM`] above `from_mm` (the level it
    /// stood on before; 0 at the start). `link_points` gives each link's mesh
    /// points (link frame) for the pass-through check; foot points within
    /// `touch_mm` of the lowest count as supporting.
    pub fn place(
        &self,
        model: &RobotModel,
        base: Frame,
        angles: &[f64],
        from_mm: f64,
        touch_mm: f64,
        link_points: &[Vec<V3>],
    ) -> Placement {
        let spawn = self.spawn();
        let mut base = Frame {
            rotation: mul(spawn.rotation, base.rotation),
            origin: add(apply(spawn.rotation, base.origin), spawn.origin),
        };
        let posed = forward_from(model, base, angles);
        let feet: Vec<V3> = link_boxes(model, &posed)
            .iter()
            .zip(&model.links)
            .zip(&posed.links)
            .filter(|((_, l), _)| l.foot)
            .flat_map(|((b, l), f)| foot_contacts(l, f, b))
            .collect();
        let low = feet.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let heights: Vec<Option<f64>> = feet
            .iter()
            .filter(|p| p[2] <= low + touch_mm.max(0.01))
            .map(|p| self.ground_at(p[0], p[1], from_mm + CLIMB_MM))
            .collect();
        let known: Vec<f64> = heights.iter().flatten().copied().collect();
        let top = known.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let bottom = known.iter().copied().fold(f64::INFINITY, f64::min);
        let ground = if known.is_empty() { 0. } else { top };
        base.origin[2] += ground;
        let hits = self.hits(model, base, angles, link_points);
        Placement {
            base,
            ground_mm: ground,
            uneven: !known.is_empty() && top - bottom > touch_mm.max(0.01),
            unsupported: heights.iter().any(Option::is_none),
            hits,
        }
    }

    /// Names of the items the robot at `base` with joint `angles` passes into:
    /// `link_points` (link frames) more than 0.75 mm inside a closed item, so
    /// feet resting on a surface do not count.
    pub fn hits(
        &self,
        model: &RobotModel,
        base: Frame,
        angles: &[f64],
        link_points: &[Vec<V3>],
    ) -> Vec<String> {
        let posed = forward_from(model, base, angles);
        let mut hit = vec![false; self.items.len()];
        for (frame, points) in posed.links.iter().zip(link_points) {
            for p in points {
                if let Some(i) = self.inside(add(frame.point(*p), [0., 0., 0.75])) {
                    hit[i] = true;
                }
            }
        }
        self.items
            .iter()
            .zip(hit)
            .filter(|(_, h)| *h)
            .map(|(i, _)| i.name.clone())
            .collect()
    }
}

fn min2(p: &[V3; 3]) -> [f64; 2] {
    [
        p.iter().map(|v| v[0]).fold(f64::INFINITY, f64::min),
        p.iter().map(|v| v[1]).fold(f64::INFINITY, f64::min),
    ]
}

fn max2(p: &[V3; 3]) -> [f64; 2] {
    [
        p.iter().map(|v| v[0]).fold(f64::NEG_INFINITY, f64::max),
        p.iter().map(|v| v[1]).fold(f64::NEG_INFINITY, f64::max),
    ]
}
