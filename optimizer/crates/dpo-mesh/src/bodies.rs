//! Applying an ordered list of body features to a possibly multi-object model.
//!
//! An added (+) body is joined to the first object whose bounds it overlaps, or
//! becomes a new object when it touches none. A cut (−) body is subtracted from
//! every object it overlaps. Untouched objects keep their exact vertices and
//! triangles. Each feature consumes the result of the one before it.
use crate::boolean::{self, BooleanError, Operation};
use crate::{primitives, Mesh, ObjectGroup};
use dpo_core::{BodyFeature, BodyOperation};

/// Largest result accepted, in triangles.
pub const MAX_RESULT_TRIANGLES: usize = 1_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct FeatureReport {
    pub name: String,
    /// Objects that the body joined or cut.
    pub changed_objects: Vec<String>,
    /// The body became its own object (an added body touching nothing).
    pub new_object: bool,
    /// Largest nudge used to resolve exact contact, in millimetres.
    pub nudge_mm: f64,
}

/// One object as its own mesh, with vertices in original order.
fn object_mesh(mesh: &Mesh, object: &ObjectGroup) -> Mesh {
    let range = object.first_triangle..object.first_triangle + object.triangle_count;
    let mut used: Vec<usize> = mesh.triangles[range.clone()]
        .iter()
        .flatten()
        .copied()
        .collect();
    used.sort_unstable();
    used.dedup();
    let mut remap = vec![usize::MAX; mesh.vertices_mm.len()];
    for (new, old) in used.iter().enumerate() {
        remap[*old] = new;
    }
    let mut part = Mesh::single_object(
        used.iter().map(|v| mesh.vertices_mm[*v]).collect(),
        mesh.triangles[range]
            .iter()
            .map(|t| t.map(|v| remap[v]))
            .collect(),
    );
    part.objects[0].name.clone_from(&object.name);
    part
}

fn join(parts: Vec<Mesh>) -> Mesh {
    let mut joined = Mesh {
        vertices_mm: Vec::new(),
        triangles: Vec::new(),
        objects: Vec::new(),
    };
    for part in parts {
        let offset = joined.vertices_mm.len();
        joined.objects.push(ObjectGroup {
            name: part.objects[0].name.clone(),
            first_triangle: joined.triangles.len(),
            triangle_count: part.triangles.len(),
        });
        joined.vertices_mm.extend(part.vertices_mm);
        joined
            .triangles
            .extend(part.triangles.into_iter().map(|t| t.map(|v| v + offset)));
    }
    joined
}

fn bounds(mesh: &Mesh) -> ([f64; 3], [f64; 3]) {
    mesh.vertices_mm.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        },
    )
}

fn overlaps(a: &Mesh, b: &Mesh) -> bool {
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    (0..3).all(|i| alo[i] <= bhi[i] && blo[i] <= ahi[i])
}

/// Applies `features` in order. Errors name the feature that failed.
pub fn apply_bodies(
    mesh: &Mesh,
    features: &[BodyFeature],
    mut cancelled: impl FnMut() -> bool,
) -> Result<(Mesh, Vec<FeatureReport>), BooleanError> {
    mesh.validate()?;
    dpo_core::validate_body_features(features)?;
    let mut parts: Vec<Mesh> = mesh.objects.iter().map(|o| object_mesh(mesh, o)).collect();
    let mut reports = Vec::with_capacity(features.len());
    for feature in features {
        let context = |error: BooleanError| match error {
            BooleanError::Invalid(message) => {
                BooleanError::Invalid(format!("Body '{}': {message}", feature.name))
            }
            cancelled => cancelled,
        };
        let body = primitives::body_mesh(feature).map_err(|e| context(e.into()))?;
        let mut report = FeatureReport {
            name: feature.name.clone(),
            changed_objects: Vec::new(),
            new_object: false,
            nudge_mm: 0.,
        };
        match feature.operation {
            BodyOperation::Add => match parts.iter().position(|p| overlaps(p, &body)) {
                Some(index) => {
                    let outcome =
                        boolean::boolean(&parts[index], &body, Operation::Union, &mut cancelled)
                            .map_err(context)?;
                    report
                        .changed_objects
                        .push(parts[index].objects[0].name.clone());
                    report.nudge_mm = outcome.nudge_mm;
                    parts[index] = outcome.mesh;
                }
                None => {
                    boolean::check_solid(&body, "the body").map_err(context)?;
                    report.new_object = true;
                    parts.push(body);
                }
            },
            BodyOperation::Subtract => {
                for part in parts.iter_mut().filter(|p| overlaps(p, &body)) {
                    let outcome =
                        boolean::boolean(part, &body, Operation::Difference, &mut cancelled)
                            .map_err(context)?;
                    if outcome.mesh.triangles != part.triangles
                        || outcome.mesh.vertices_mm != part.vertices_mm
                    {
                        report.changed_objects.push(part.objects[0].name.clone());
                    }
                    report.nudge_mm = report.nudge_mm.max(outcome.nudge_mm);
                    *part = outcome.mesh;
                }
            }
        }
        let triangles: usize = parts.iter().map(|p| p.triangles.len()).sum();
        if triangles > MAX_RESULT_TRIANGLES {
            return Err(context(BooleanError::Invalid(format!(
                "the result exceeds {MAX_RESULT_TRIANGLES} triangles"
            ))));
        }
        reports.push(report);
    }
    Ok((join(parts), reports))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpo_core::BodyShape;

    fn feature(
        name: &str,
        shape: BodyShape,
        operation: BodyOperation,
        center: [f64; 3],
    ) -> BodyFeature {
        BodyFeature {
            name: name.into(),
            shape,
            operation,
            center_mm: center,
            rotation_deg: [0.; 3],
        }
    }

    /// Two 20 mm cubes as separate objects, 30 mm apart along X.
    fn two_cubes() -> Mesh {
        let cube = |x: f64, name: &str| {
            let mut part =
                primitives::shape_mesh(&BodyShape::Box { size_mm: [20.; 3] }).expect("cube");
            for p in &mut part.vertices_mm {
                *p = [p[0] + x + 10., p[1] + 10., p[2] + 10.];
            }
            part.objects[0].name = name.into();
            part
        };
        join(vec![cube(0., "Left"), cube(30., "Right")])
    }

    #[test]
    fn bodies_join_cut_or_stand_alone_and_leave_other_objects_untouched() {
        let model = two_cubes();
        let features = [
            feature(
                "Hole",
                BodyShape::Cylinder {
                    diameter_mm: 6.,
                    height_mm: 30.,
                },
                BodyOperation::Subtract,
                [10., 10., 10.],
            ),
            feature(
                "Tab",
                BodyShape::Box {
                    size_mm: [10., 10., 4.],
                },
                BodyOperation::Add,
                [25., 10., 2.],
            ),
            feature(
                "Marker",
                BodyShape::Sphere { diameter_mm: 4. },
                BodyOperation::Add,
                [100., 0., 2.],
            ),
        ];
        let (result, reports) = apply_bodies(&model, &features, || false).expect("applied");
        assert_eq!(reports[0].changed_objects, ["Left"]);
        assert_eq!(
            reports[1].changed_objects,
            ["Left"],
            "joins the first object it touches"
        );
        assert!(reports[2].new_object);
        assert!(reports.iter().all(|r| r.nudge_mm == 0.));
        let names: Vec<&str> = result.objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["Left", "Right", "Marker"]);
        let right = object_mesh(&result, &result.objects[1]);
        let original = object_mesh(&model, &model.objects[1]);
        assert_eq!(
            right.vertices_mm, original.vertices_mm,
            "untouched object is identical"
        );
        assert_eq!(right.triangles, original.triangles);
        for object in &result.objects {
            boolean::check_solid(&object_mesh(&result, object), &object.name)
                .expect("each object closed");
        }
    }

    #[test]
    fn errors_name_the_failing_feature_and_cancellation_stops() {
        let model = two_cubes();
        let swallow = feature(
            "Everything",
            BodyShape::Box { size_mm: [30.; 3] },
            BodyOperation::Subtract,
            [10.; 3],
        );
        let error = apply_bodies(&model, std::slice::from_ref(&swallow), || false)
            .expect_err("removes Left");
        assert!(
            error.to_string().starts_with("Body 'Everything':"),
            "{error}"
        );
        assert_eq!(
            apply_bodies(&model, &[swallow], || true).err(),
            Some(BooleanError::Cancelled)
        );
    }
}
