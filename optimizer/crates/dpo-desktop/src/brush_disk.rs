//! Lazy, deduplicated disk samples on a viewport-anchored logical-pixel grid.
use eframe::egui::{Pos2, Rect};
use std::collections::HashSet;

pub(crate) const MAX_RADIUS: u32 = 32;
const GRID_SPACING: f32 = 4.;
const MAX_SITES: usize = 65_536;

#[derive(Debug, PartialEq)]
pub(crate) enum Sample {
    Point(Pos2),
    Skipped,
    Done,
}

pub(crate) struct DiskSamples {
    radius: u32,
    rect: Rect,
    stamp: Option<Stamp>,
    visited: HashSet<[i32; 2]>,
}

struct Stamp {
    center: Pos2,
    min: [i32; 2],
    width: usize,
    height: usize,
    cursor: usize,
}

impl DiskSamples {
    pub fn new(rect: Rect, radius: u32) -> Result<Self, String> {
        if radius > MAX_RADIUS
            || !rect.is_finite()
            || rect.width() <= 0.
            || rect.height() <= 0.
            || rect.width() > 1_000_000.
            || rect.height() > 1_000_000.
        {
            return Err("Invalid brush radius or viewport; stroke cancelled".into());
        }
        Ok(Self {
            radius,
            rect,
            stamp: None,
            visited: HashSet::new(),
        })
    }

    pub fn radius(&self) -> u32 {
        self.radius
    }

    pub fn begin(&mut self, center: Pos2) {
        if self.radius == 0 {
            return;
        }
        let radius = self.radius as f32;
        let offset = center - self.rect.min;
        let min = [
            ((offset.x - radius) / GRID_SPACING).ceil() as i32,
            ((offset.y - radius) / GRID_SPACING).ceil() as i32,
        ];
        let max = [
            ((offset.x + radius) / GRID_SPACING).floor() as i32,
            ((offset.y + radius) / GRID_SPACING).floor() as i32,
        ];
        self.stamp = Some(Stamp {
            center,
            min,
            width: (max[0] - min[0] + 1) as usize,
            height: (max[1] - min[1] + 1) as usize,
            cursor: 0,
        });
    }

    pub fn is_active(&self) -> bool {
        self.stamp
            .as_ref()
            .is_some_and(|stamp| stamp.cursor < stamp.width * stamp.height)
    }

    /// Visit at most one lattice site. Skips count toward the caller's work budget,
    /// so many overlapping stamps cannot create an unbounded scan inside one call.
    pub fn next(&mut self) -> Result<Option<Sample>, String> {
        let Some(stamp) = &mut self.stamp else {
            return Ok(None);
        };
        if stamp.cursor == stamp.width * stamp.height {
            return Ok(None);
        }
        let key = [
            stamp.min[0] + (stamp.cursor % stamp.width) as i32,
            stamp.min[1] + (stamp.cursor / stamp.width) as i32,
        ];
        stamp.cursor += 1;
        let point = self.rect.min
            + eframe::egui::vec2(key[0] as f32 * GRID_SPACING, key[1] as f32 * GRID_SPACING);
        if !self.rect.contains(point)
            || point.distance_sq(stamp.center) > (self.radius * self.radius) as f32
            || self.visited.contains(&key)
        {
            return Ok(Some(Sample::Skipped));
        }
        if self.visited.len() == MAX_SITES {
            return Err("Brush coverage exceeded the per-stroke limit; stroke cancelled. Try shorter strokes.".into());
        }
        self.visited.insert(key);
        Ok(Some(Sample::Point(point)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(disk: &mut DiskSamples) -> Vec<Pos2> {
        let mut points = Vec::new();
        while let Some(sample) = disk.next().expect("bounded disk") {
            if let Sample::Point(point) = sample {
                points.push(point);
            }
        }
        points
    }

    #[test]
    fn disk_samples_are_inside_radius_and_viewport_with_symmetric_coverage() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(100., 100.));
        let center = Pos2::new(40., 40.);
        let mut disk = DiskSamples::new(rect, 16).expect("valid disk");
        disk.begin(center);
        let points = drain(&mut disk);
        assert_eq!(points.len(), 49);
        assert!(points.iter().all(|p| p.distance(center) <= 16.));
        for delta in [[16., 0.], [-16., 0.], [0., 16.], [0., -16.]] {
            assert!(points.contains(&(center + eframe::egui::vec2(delta[0], delta[1]))));
        }
        assert!(!disk.is_active());
        disk.begin(Pos2::new(1., 1.));
        assert!(drain(&mut disk).iter().all(|p| rect.contains(*p)));
    }

    #[test]
    fn overlapping_disks_visit_each_lattice_site_once() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(100., 100.));
        let mut disk = DiskSamples::new(rect, 16).expect("valid disk");
        disk.begin(Pos2::new(40., 40.));
        let first = drain(&mut disk);
        disk.begin(Pos2::new(44., 40.));
        let second = drain(&mut disk);
        assert!(!second.is_empty());
        assert!(second.iter().all(|p| !first.contains(p)));
        disk.begin(Pos2::new(40., 40.));
        assert!(
            drain(&mut disk).is_empty(),
            "repeated stamps add no ray work"
        );
    }

    #[test]
    fn smallest_and_largest_radii_handle_empty_and_full_lattice_extents() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(100., 100.));
        let mut small = DiskSamples::new(rect, 1).expect("smallest area radius");
        small.begin(Pos2::new(2., 2.));
        assert!(
            drain(&mut small).is_empty(),
            "center ray is supplied separately by BrushPath"
        );
        let mut large = DiskSamples::new(rect, MAX_RADIUS).expect("largest area radius");
        large.begin(Pos2::new(40., 40.));
        let samples = drain(&mut large);
        assert_eq!(samples.len(), 197);
        assert!(samples
            .iter()
            .all(|p| p.distance(Pos2::new(40., 40.)) <= MAX_RADIUS as f32));
    }

    #[test]
    fn point_mode_invalid_parameters_and_site_limit_are_bounded() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(100., 100.));
        let mut point = DiskSamples::new(rect, 0).expect("point mode");
        point.begin(Pos2::new(50., 50.));
        assert_eq!(point.next().expect("no disk"), None);
        assert!(DiskSamples::new(rect, MAX_RADIUS + 1).is_err());
        assert!(DiskSamples::new(Rect::NOTHING, 16).is_err());
        let mut disk = DiskSamples::new(rect, 16).expect("disk");
        disk.visited.extend((0..MAX_SITES as i32).map(|x| [x, -1]));
        disk.begin(Pos2::new(40., 40.));
        let error = loop {
            match disk.next() {
                Err(error) => break error,
                Ok(Some(Sample::Skipped)) => {}
                other => panic!("must reject the first new site at capacity: {other:?}"),
            }
        };
        assert!(error.contains("per-stroke limit"));
        assert_eq!(disk.visited.len(), MAX_SITES);
    }
}
