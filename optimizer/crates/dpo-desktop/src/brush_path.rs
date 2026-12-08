//! Bounded screen-space sampling for visible-face point and area brushes.
use crate::brush_disk::{DiskSamples, Sample};
use eframe::egui::{Pos2, Rect};
use std::collections::VecDeque;

const SPACING: f32 = 4.; // egui logical pixels, independent of display scale.
const MAX_PENDING: usize = 4096;

pub(crate) struct BrushPath {
    pub rect: Rect,
    pub released: bool,
    previous: Option<Pos2>,
    pending: VecDeque<Pos2>,
    disk: DiskSamples,
}

impl BrushPath {
    pub fn new(rect: Rect, radius: u32) -> Result<Self, String> {
        Ok(Self {
            rect,
            released: false,
            previous: None,
            pending: VecDeque::new(),
            disk: DiskSamples::new(rect, radius)?,
        })
    }

    /// Queue endpoints and intermediate points; never silently truncate a path.
    /// Moving outside or losing the pointer breaks continuity before re-entry.
    pub fn push(&mut self, point: Option<Pos2>) -> Result<(), String> {
        if self.released {
            return Ok(());
        }
        let Some(point) = point.filter(|p| self.rect.contains(*p)) else {
            self.previous = None;
            return Ok(());
        };
        let start = self.previous.unwrap_or(point);
        let distance = start.distance(point);
        if !distance.is_finite() {
            return Err("Invalid brush path; stroke cancelled".into());
        }
        let count = if self.previous.is_none() {
            1
        } else {
            (distance / SPACING).ceil() as usize
        };
        if count > MAX_PENDING.saturating_sub(self.pending.len()) {
            return Err("Brush input exceeded the pending-path limit; stroke cancelled. Try a shorter stroke.".into());
        }
        for step in 1..=count {
            self.pending.push_back(if step == count {
                point
            } else {
                start + (point - start) * (step as f32 / count as f32)
            });
        }
        self.previous = Some(point);
        Ok(())
    }

    pub fn next_sample(&mut self) -> Result<Sample, String> {
        if let Some(sample) = self.disk.next()? {
            return Ok(sample);
        }
        if let Some(center) = self.pending.pop_front() {
            self.disk.begin(center);
            Ok(Sample::Point(center))
        } else {
            Ok(Sample::Done)
        }
    }

    pub fn radius(&self) -> u32 {
        self.disk.radius()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && !self.disk.is_active()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(100., 100.))
    }

    #[test]
    fn samples_each_segment_in_order_with_bounded_spacing_and_endpoints() {
        let mut path = BrushPath::new(rect(), 0).expect("point brush");
        let points = [Pos2::new(1., 1.), Pos2::new(98., 1.), Pos2::new(98., 98.)];
        for point in points {
            path.push(Some(point)).expect("valid path");
        }
        let mut samples = Vec::new();
        while let Sample::Point(point) = path.next_sample().expect("point sample") {
            samples.push(point);
        }
        assert_eq!(samples.first(), Some(&points[0]));
        assert_eq!(samples.last(), Some(&points[2]));
        assert!(
            samples.contains(&points[1]),
            "retain bends, not just frame endpoints"
        );
        assert!(samples
            .windows(2)
            .all(|s| s[0].distance(s[1]) <= SPACING + 1e-4));
        assert!(samples.iter().all(|p| p.y == 1. || p.x == 98.));
    }

    #[test]
    fn outside_and_missing_pointer_break_continuity_and_stationary_input_is_empty() {
        for outside in [None, Some(Pos2::new(-10., 20.))] {
            let mut path = BrushPath::new(rect(), 0).expect("point brush");
            let a = Pos2::new(1., 1.);
            let b = Pos2::new(98., 98.);
            path.push(Some(a)).expect("first point");
            path.push(Some(a)).expect("stationary point");
            path.push(outside).expect("outside");
            path.push(Some(b)).expect("re-entry");
            assert_eq!(path.next_sample().expect("first sample"), Sample::Point(a));
            assert_eq!(path.next_sample().expect("second sample"), Sample::Point(b));
            assert!(path.is_empty(), "no bridge across an outside excursion");
            path.released = true;
            path.push(Some(a)).expect("ignore post-release motion");
            assert!(path.is_empty());
        }
    }

    #[test]
    fn overflow_rejects_the_whole_segment_without_exceeding_the_bound() {
        let mut path = BrushPath::new(rect(), 0).expect("point brush");
        let mut failed = false;
        for i in 0..1000 {
            if path
                .push(Some(Pos2::new(if i % 2 == 0 { 1. } else { 99. }, 20.)))
                .is_err()
            {
                failed = true;
                break;
            }
        }
        assert!(failed);
        assert!(path.pending.len() <= MAX_PENDING);
    }
}
