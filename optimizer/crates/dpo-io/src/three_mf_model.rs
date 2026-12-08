//! 3MF model XML: core geometry plus the Production extension's cross-part components.
//!
//! Colour/material resources and annotations from known namespaces (Production
//! UUIDs, Materials, Bambu Studio, PrusaSlicer) never change geometry and are
//! ignored. Elements or attributes from any other namespace, other required
//! extensions, beam lattices and slices are rejected rather than silently dropped.
use crate::three_mf::{bad, unsupported, xml, ContentTypes, Package, CORE, MAX_DEPTH};
use crate::{number, Builder, Error, ImportLimits, Result};
use dpo_core::{LengthUnit, MAX_COORDINATE_MM};
use dpo_mesh::Mesh;
use roxmltree::Node;
use std::collections::HashMap;

const PRODUCTION: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";
const MATERIAL: &str = "http://schemas.microsoft.com/3dmanufacturing/material/2015/02";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
/// Namespaces whose attributes only annotate (IDs, colours, slicer hints).
const ANNOTATION_NAMESPACES: [&str; 5] = [
    PRODUCTION,
    MATERIAL,
    XML_NS,
    "http://schemas.bambulab.com/package/2021",
    "http://schemas.slic3r.org/3mf/2017/06",
];
/// Unqualified per-object/triangle colour and paint attributes from slicers.
const PAINT_ATTRIBUTES: [&str; 8] = [
    "pid",
    "pindex",
    "p1",
    "p2",
    "p3",
    "paint_color",
    "paint_supports",
    "paint_seam",
];

fn attrs(node: Node<'_, '_>, names: &[&str]) -> Result<()> {
    for a in node.attributes() {
        let known = match a.namespace() {
            None => names.contains(&a.name()),
            Some(ns) => ANNOTATION_NAMESPACES.contains(&ns),
        };
        if !known {
            return Err(unsupported(format!(
                "attribute {} on {}",
                a.name(),
                node.tag_name().name()
            )));
        }
    }
    Ok(())
}
fn element(node: Node<'_, '_>, name: &str) -> Result<()> {
    if !node.has_tag_name((CORE, name)) {
        return Err(unsupported(format!("element {}", node.tag_name().name())));
    }
    Ok(())
}
fn children<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(Node::is_element)
}
fn required<'a>(node: Node<'a, '_>, name: &str) -> Result<&'a str> {
    node.attribute(name)
        .ok_or_else(|| bad(format!("missing {name}")))
}
fn integer(node: Node<'_, '_>, name: &str) -> Result<usize> {
    let value = required(node, name)?;
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad(format!("invalid {name}")));
    }
    value.parse().map_err(|_| bad(format!("invalid {name}")))
}
fn leaf(node: Node<'_, '_>) -> Result<()> {
    if children(node).next().is_some() || no_text(node).is_err() {
        return Err(bad("unexpected element contents"));
    }
    Ok(())
}
fn no_text(node: Node<'_, '_>) -> Result<()> {
    if node
        .children()
        .any(|n| n.is_text() && !n.text().unwrap_or("").trim().is_empty())
    {
        return Err(bad("unexpected XML text"));
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Transform([f64; 12]);
impl Transform {
    const IDENTITY: Self = Self([1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.]);
    fn parse(value: Option<&str>) -> Result<Self> {
        let Some(value) = value else {
            return Ok(Self::IDENTITY);
        };
        let mut values = value.split_whitespace();
        let mut m = [0.; 12];
        for v in &mut m {
            *v = number(values.next())?;
        }
        if values.next().is_some() {
            return Err(bad("transform must contain 12 numbers"));
        }
        let t = Self(m);
        t.validate()?;
        Ok(t)
    }
    fn point(self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| {
            p[0] * self.0[i] + p[1] * self.0[3 + i] + p[2] * self.0[6 + i] + self.0[9 + i]
        })
    }
    fn then(self, parent: Self) -> Result<Self> {
        let mut m = [0.; 12];
        for r in 0..3 {
            for c in 0..3 {
                m[r * 3 + c] = (0..3)
                    .map(|k| self.0[r * 3 + k] * parent.0[k * 3 + c])
                    .sum();
            }
        }
        m[9..].copy_from_slice(&parent.point([self.0[9], self.0[10], self.0[11]]));
        let t = Self(m);
        t.validate()?;
        Ok(t)
    }
    fn determinant(self) -> f64 {
        let m = self.0;
        m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6])
    }
    fn validate(self) -> Result<()> {
        let d = self.determinant();
        if self.0.iter().any(|x| !x.is_finite()) || !d.is_finite() || d.abs() < 1e-12 {
            return Err(bad("singular, near-singular or non-finite transform"));
        }
        Ok(())
    }
}

/// An object reference: (model part index, object id) plus its transform.
struct Instance {
    key: (usize, usize),
    transform: Transform,
}
struct Object {
    name: String,
    shape: Shape,
}
enum Shape {
    Mesh(Vec<[f64; 3]>, Vec<[usize; 3]>),
    Components(Vec<Instance>),
}

struct Reader<'p, 'a> {
    package: &'p mut Package<'a>,
    types: &'p ContentTypes,
    limits: ImportLimits,
    parts: Vec<String>,
    objects: HashMap<(usize, usize), Object>,
    unit: Option<LengthUnit>,
    vertices: usize,
    triangles: usize,
    references: usize,
}

fn unit_of(root: Node<'_, '_>) -> Result<LengthUnit> {
    Ok(match root.attribute("unit").unwrap_or("millimeter") {
        "micron" => LengthUnit::Microns,
        "millimeter" => LengthUnit::Millimetres,
        "centimeter" => LengthUnit::Centimetres,
        "inch" => LengthUnit::Inches,
        "foot" => LengthUnit::Feet,
        "meter" => LengthUnit::Metres,
        _ => return Err(bad("invalid model unit")),
    })
}

/// Only the Production and Materials extensions may be required or recommended.
fn check_extensions(root: Node<'_, '_>) -> Result<()> {
    for attribute in ["requiredextensions", "recommendedextensions"] {
        for prefix in root.attribute(attribute).unwrap_or("").split_whitespace() {
            match root.lookup_namespace_uri(Some(prefix)) {
                Some(PRODUCTION | MATERIAL) => {}
                _ => {
                    return Err(unsupported(format!(
                        "{attribute} {prefix} are not supported"
                    )))
                }
            }
        }
    }
    Ok(())
}

impl Reader<'_, '_> {
    /// Loads a model part once and returns its index. Non-root parts may not
    /// reference other parts and may not contain build items.
    fn part(&mut self, path: &str, root: bool) -> Result<(usize, Vec<Instance>)> {
        if let Some(index) = self.parts.iter().position(|p| p == path) {
            return Ok((index, Vec::new()));
        }
        if self.parts.len() >= self.limits.max_objects {
            return Err(Error::Limit("3MF model parts"));
        }
        self.types.require_model(path)?;
        let bytes = self.package.read(path)?;
        let doc = xml(&bytes)?;
        let model = doc.root_element();
        element(model, "model")?;
        attrs(
            model,
            &["unit", "requiredextensions", "recommendedextensions"],
        )?;
        check_extensions(model)?;
        let unit = unit_of(model)?;
        if *self.unit.get_or_insert(unit) != unit {
            return Err(unsupported("model parts with different units"));
        }
        let index = self.parts.len();
        self.parts.push(path.to_owned());
        let mut sections = children(model).filter(|n| !n.has_tag_name((CORE, "metadata")));
        for n in children(model).filter(|n| n.has_tag_name((CORE, "metadata"))) {
            attrs(n, &["name", "preserve", "type"])?;
            required(n, "name")?;
            if children(n).next().is_some() {
                return Err(bad("nested metadata"));
            }
        }
        let resources = sections.next().ok_or_else(|| bad("missing resources"))?;
        element(resources, "resources")?;
        attrs(resources, &[])?;
        no_text(resources)?;
        let build = sections.next().ok_or_else(|| bad("missing build"))?;
        element(build, "build")?;
        attrs(build, &[])?;
        no_text(build)?;
        if sections.next().is_some() {
            return Err(bad("unexpected/duplicate model section"));
        }
        for n in children(resources) {
            if n.tag_name().namespace() == Some(MATERIAL) || n.has_tag_name((CORE, "basematerials"))
            {
                continue; // Colours and materials never change geometry.
            }
            self.object(n, index, root)?;
        }
        let mut items = Vec::new();
        for n in children(build) {
            if !root {
                return Err(unsupported("build items outside the root model"));
            }
            element(n, "item")?;
            attrs(n, &["objectid", "transform", "partnumber", "printable"])?;
            leaf(n)?;
            if items.len() >= self.limits.max_objects {
                return Err(Error::Limit("3MF build items"));
            }
            let key = (index, integer(n, "objectid")?);
            if !self.objects.contains_key(&key) {
                return Err(bad("missing, forward or cyclic object reference"));
            }
            let instance = Instance {
                key,
                transform: Transform::parse(n.attribute("transform"))?,
            };
            match n.attribute("printable").unwrap_or("true") {
                "true" | "1" => items.push(instance),
                "false" | "0" => {}
                _ => return Err(bad("invalid printable boolean")),
            }
        }
        Ok((index, items))
    }

    fn object(&mut self, n: Node<'_, '_>, part: usize, root: bool) -> Result<()> {
        element(n, "object")?;
        let mut allowed = vec!["id", "name", "type", "partnumber", "thumbnail"];
        allowed.extend(PAINT_ATTRIBUTES);
        attrs(n, &allowed)?;
        no_text(n)?;
        let id = integer(n, "id")?;
        if id == 0 || self.objects.contains_key(&(part, id)) {
            return Err(bad("invalid or duplicate object ID"));
        }
        if self.objects.len() >= self.limits.max_objects {
            return Err(Error::Limit("3MF resource objects"));
        }
        if n.attribute("type").is_some_and(|v| v != "model") {
            return Err(unsupported("non-model object type"));
        }
        let mut shapes = children(n).filter(|c| !c.has_tag_name((CORE, "metadatagroup")));
        let shape = shapes.next().ok_or_else(|| bad("empty object"))?;
        if shapes.next().is_some() {
            return Err(unsupported(
                "object must contain exactly one mesh or components element",
            ));
        }
        attrs(shape, &[])?;
        no_text(shape)?;
        let shape = match shape.tag_name().name() {
            "mesh" if shape.tag_name().namespace() == Some(CORE) => self.mesh(shape)?,
            "components" if shape.tag_name().namespace() == Some(CORE) => {
                let mut parts = Vec::new();
                for c in children(shape) {
                    element(c, "component")?;
                    attrs(c, &["objectid", "transform"])?;
                    leaf(c)?;
                    self.references += 1;
                    if self.references > self.limits.max_objects {
                        return Err(Error::Limit("3MF component references"));
                    }
                    let target = match c.attribute((PRODUCTION, "path")) {
                        Some(path) if root => {
                            let path =
                                crate::three_mf::part_name(path.strip_prefix('/').unwrap_or(path))?;
                            self.part(path, false)?.0
                        }
                        Some(_) => {
                            return Err(unsupported("nested cross-part component references"))
                        }
                        None => part,
                    };
                    let key = (target, integer(c, "objectid")?);
                    if !self.objects.contains_key(&key) {
                        return Err(bad("missing, forward or cyclic object reference"));
                    }
                    parts.push(Instance {
                        key,
                        transform: Transform::parse(c.attribute("transform"))?,
                    });
                }
                if parts.is_empty() {
                    return Err(bad("empty components"));
                }
                Shape::Components(parts)
            }
            _ => return Err(unsupported("object content")),
        };
        let name = n
            .attribute("name")
            .map(str::to_owned)
            .unwrap_or_else(|| format!("object-{id}"));
        self.objects.insert((part, id), Object { name, shape });
        Ok(())
    }

    fn mesh(&mut self, shape: Node<'_, '_>) -> Result<Shape> {
        let unit = self.unit.expect("unit set when the part was opened");
        let mut lists = children(shape);
        let vs = lists.next().ok_or_else(|| bad("missing vertices"))?;
        let ts = lists.next().ok_or_else(|| bad("missing triangles"))?;
        element(vs, "vertices")?;
        element(ts, "triangles")?;
        attrs(vs, &[])?;
        attrs(ts, &[])?;
        no_text(vs)?;
        no_text(ts)?;
        if lists.next().is_some() {
            return Err(unsupported("mesh extensions or duplicate mesh section"));
        }
        let mut points = Vec::new();
        for v in children(vs) {
            element(v, "vertex")?;
            attrs(v, &["x", "y", "z"])?;
            leaf(v)?;
            if self.vertices >= self.limits.max_vertices {
                return Err(Error::Limit("3MF resource vertices"));
            }
            let p = [
                number(v.attribute("x"))?,
                number(v.attribute("y"))?,
                number(v.attribute("z"))?,
            ];
            if p.iter()
                .any(|v| (*v * unit.to_mm()).abs() > MAX_COORDINATE_MM)
            {
                return Err(bad("out-of-range vertex"));
            }
            points.push(p);
            self.vertices += 1;
        }
        let mut allowed = vec!["v1", "v2", "v3"];
        allowed.extend(PAINT_ATTRIBUTES);
        let mut faces = Vec::new();
        for t in children(ts) {
            element(t, "triangle")?;
            attrs(t, &allowed)?;
            leaf(t)?;
            if self.triangles >= self.limits.max_triangles {
                return Err(Error::Limit("3MF resource triangles"));
            }
            let indices = [integer(t, "v1")?, integer(t, "v2")?, integer(t, "v3")?];
            if indices.iter().any(|&i| i >= points.len()) {
                return Err(bad("triangle index out of range"));
            }
            faces.push(indices);
            self.triangles += 1;
        }
        if points.is_empty() || faces.is_empty() {
            return Err(bad("empty mesh"));
        }
        Ok(Shape::Mesh(points, faces))
    }
}

pub(crate) fn parse(
    package: &mut Package<'_>,
    types: &ContentTypes,
    root: &str,
    limits: ImportLimits,
) -> Result<(Mesh, LengthUnit)> {
    let mut reader = Reader {
        package,
        types,
        limits,
        parts: Vec::new(),
        objects: HashMap::new(),
        unit: None,
        vertices: 0,
        triangles: 0,
        references: 0,
    };
    let (_, items) = reader.part(root, true)?;
    let unit = reader.unit.expect("root part sets the unit");
    let mut builder = Builder::new(unit, limits);
    let mut visits = 0;
    for item in &items {
        expand(
            item,
            Transform::IDENTITY,
            &reader.objects,
            &mut builder,
            0,
            &mut visits,
        )?;
    }
    if builder.mesh.triangles.is_empty() {
        return Err(bad("no printable mesh instances"));
    }
    Ok((builder.mesh, unit))
}

fn expand(
    item: &Instance,
    parent: Transform,
    objects: &HashMap<(usize, usize), Object>,
    builder: &mut Builder,
    depth: usize,
    visits: &mut usize,
) -> Result<()> {
    *visits += 1;
    if depth >= MAX_DEPTH || *visits > builder.limits.max_objects {
        return Err(Error::Limit("3MF expanded instances/depth"));
    }
    let transform = item.transform.then(parent)?;
    let object = &objects[&item.key];
    match &object.shape {
        Shape::Components(parts) => {
            for child in parts {
                expand(child, transform, objects, builder, depth + 1, visits)?;
            }
        }
        Shape::Mesh(points, triangles) => {
            builder.object(&object.name)?;
            // Keep separate instances separate even when their coordinates coincide.
            builder.vertex_map.clear();
            let mut indices = Vec::new();
            for &p in points {
                indices.push(builder.vertex(transform.point(p))?);
            }
            for t in triangles {
                let mut t = t.map(|i| indices[i]);
                if transform.determinant() < 0. {
                    t.swap(1, 2);
                }
                builder.triangle(t)?;
            }
        }
    }
    Ok(())
}
