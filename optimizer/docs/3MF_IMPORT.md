# Bounded 3MF geometry import

The CLI and desktop share the `dpo-io` importer. This implements a deliberately restricted subset of the [3MF Consortium Core specification](https://github.com/3MFConsortium/spec_core/blob/master/3MF%20Core%20Specification.md), not a slicer-project loader or full 3MF conformance claim.

```sh
cargo run --locked -p dpo-app -- inspect tests/fixtures/synthetic/cube_20mm.3mf --json
cargo run --locked -p dpo-app -- import tests/fixtures/synthetic/cube_20mm.3mf --project cube-3mf.dpo
cargo run --locked -p dpo-app -- open cube-3mf.dpo --json
cargo run --locked -p dpo-desktop -- tests/fixtures/synthetic/cube_20mm.3mf
```

## Supported geometry

- One root model part, selected by the root OPC model relationship and checked against `[Content_Types].xml`; its path need not be `3D/3dmodel.model`.
- The **Production extension** layout written by Bambu Studio and Orca: root components with `p:path` referencing objects in other model parts (for example `3D/Objects/object_1.model`). Referenced parts are loaded once, must have the model content type and the root's units, may not reference further parts and may not contain build items.
- Colour and material data never changes geometry and is ignored: Materials-extension resources (`m:colorgroup`, textures, composites), core `basematerials`, `pid`/`pindex`/`p1`–`p3` property references and slicer paint attributes (`paint_color`, `paint_supports`, `paint_seam`). Attributes in the Production, Materials, Bambu Studio and PrusaSlicer namespaces (for example `p:UUID`) are ignored. `requiredextensions`/`recommendedextensions` may list only the Production and Materials extensions.
- Core namespace `http://schemas.microsoft.com/3dmanufacturing/core/2015/02`, UTF-8 XML (an optional byte-order mark is accepted), triangle meshes, named model objects, component references to previously defined objects, and printable build items.
- Embedded micron, millimeter (also the default when omitted), centimeter, inch, foot and meter units. Working geometry is converted to millimetres. STL/OBJ still require explicit units. For 3MF, an explicitly supplied CLI/library unit must match the embedded unit; it cannot override it. The desktop unit selector is replaced by an embedded-unit label.
- Row-vector affine transforms on components and build items, including translation, rotation, scale and reflection. Negative determinants reverse triangle winding to preserve volume sign. Non-finite and singular/near-singular transforms (absolute determinant below `1e-12`) fail. Transforms with out-of-range output coordinates also fail.
- Build items marked `printable="false"` or `"0"` are excluded. Resources and references are validated even when unused. Empty printable builds fail. Each expanded leaf is an object group; separate instances are not welded together. No boolean union or overlap repair is attempted.
- New `.dpo` directory projects preserve the exact package bytes and source SHA-256. Embedded units are recorded and rechecked on reopening. Existing STL/OBJ manifests remain readable; older binaries reject the new `3mf` format and `microns`/`feet` enum values rather than misreading them.

`import_file_with_units(path, None, limits)` selects embedded units for 3MF. The existing explicit-unit `import_file` and `import_bytes` APIs remain available; their supplied unit must match a 3MF model's units.

## Explicit limits and rejection behavior

The importer never extracts ZIP entries, resolves entities, loads referenced files from disk, or makes network requests. The compressed source and the total expanded size of the parts actually read each use `ImportLimits.max_bytes` (64 MiB by default). Only `[Content_Types].xml`, `_rels/.rels` and the model parts that geometry needs are decompressed, each through a bounded reader with CRC verification; thumbnails, pictures, G-code and slicer settings are indexed and checked but never expanded. Packages whose geometry XML alone exceeds the budget (for example multi-hundred-megabyte slicer projects) still fail with a limit error.

Single-disk classic and **ZIP64** archives (as written by Fusion 360) with stored or deflated entries are supported. The end records are checked before the ZIP library constructs its index, with at most 1,024 entries: a ZIP64 end record and locator must be consistent with each other, with the classic record (whose fields must be either all-ones or equal) and with the central directory span, and every all-ones size/offset/disk field needs a matching ZIP64 extra field. Split archives, prepended/trailing data, encrypted entries, symlinks/special files, duplicate or case-aliased names, mismatched local/central filenames and unsafe paths fail. Part names may contain spaces and non-ASCII letters (common in slicer picture folders); control characters, backslashes, `:`, URI escapes (`%`), `?`/`#`, empty or dot segments and leading/trailing spaces in a segment are rejected, and external relationships are unsupported. Relationships of unknown types (vendor thumbnails, metadata) are ignored; exactly one root model relationship is required. Root relationship targets may use the standard leading `/`.

XML parsing disables DTD/entity declarations and uses a 4,100,000-node limit with a maximum depth of 32 (including document/text nodes). The XML library parses nesting iteratively; depth is checked after bounded DOM construction. This is a resource-bounded in-process parser, not subprocess isolation or a completed fuzz/performance qualification.

Default resource limits are one million vertices, one million triangles and 10,000 objects. Counts apply to raw resources and expanded output. Component references, build items and total expanded instance visits are independently capped at the object limit; component depth is capped at 32. The desktop additionally caps triangles at 250,000. A small recursive instance graph therefore cannot expand without bound.

Unsupported constructs produce errors, including:

- Required or recommended extensions other than Production and Materials, elements or attributes from any other namespace, unknown core geometry attributes, nested cross-part references, build items outside the root part and model parts with different units.
- Beam/lattice/slice geometry, mesh extensions and non-model object types.
- Forward/cyclic/missing references, duplicate IDs, invalid indices, invalid units, unexpected XML contents, and empty meshes.

Plain model metadata, object names/part numbers, permitted root thumbnail/core-properties relationships, and unrelated auxiliary files do not affect geometry. Auxiliary content is not interpreted or restored into exported OBJ files. Printer presets, supports, plates, colours, process settings and toolpaths are not imported. Bambu/Orca projects import as geometry only: plates, modifiers, painting and per-object settings are ignored, so every printable build item contributes its meshes. Compatibility is checked on local Fusion 360 and Bambu Studio exports, not certified for every slicer version.

## Evidence

`tests/fixtures/synthetic/cube_20mm.3mf` contains the repository's original analytic cube, with 8 vertices, 12 triangles, 20 mm dimensions, 2,400 mm² area and approximately 8,000 mm³ volume. `scripts/generate_3mf_fixture.py` reproduces the package and updates its manifest hash using fixed ZIP metadata and stored entries. No third-party model or licence claim was introduced.

Tests cover stored/deflated archives, alternate model paths, all six units, exact source/project roundtrips, nested transform order, reflection winding, multiple/non-printable instances, resource/expansion limits, unsupported constructs, every byte truncation of the fixture, DTDs/entities, XML depth, corrupt CRCs, encryption flags, symlinks, duplicate/case-aliased names, path traversal and entry-count abuse. CLI coverage continues through inspect → import → reopen → orientation screening; the desktop loader has a matching fixture check. These checks do not establish printer compatibility, printability or material/time savings.

Compatibility evidence (2026-11-04): `crates/dpo-io/tests/three_mf_compat.rs` builds Fusion-style ZIP64 packages, Bambu-style multi-part Production packages with vendor relationships, colour groups and paint attributes, and rejects inconsistent ZIP64 records, nested/missing/traversing `p:path` references, unit mismatches, non-root build items, beam lattices and unsupported required extensions. Fifteen of sixteen local Fusion 360, Bambu Studio and Printables files imported (previously four); the remaining file holds 287 MiB of geometry XML and correctly exceeds the budget. Those third-party files are not bundled.

Export (2026-11-18): `dpo_io::write_3mf_new` writes a geometry-only package
(`[Content_Types].xml`, `_rels/.rels`, `3D/3dmodel.model`, deflated) with one
object and build item per mesh object, no transforms, and the requested model unit;
millimetre coordinates are divided by the unit and written as shortest round-trip
decimals. It never replaces an existing file. Tests reimport millimetre and inch
packages through this importer and compare units, object names and geometry.
Compatibility with Bambu Studio or other slicers has not been verified here.
