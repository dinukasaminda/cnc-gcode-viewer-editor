# Implementation status — part 3

Continues [part 2](IMPLEMENTATION_STATUS_Part_2.md) (slices 34–58). The current
done/next overview is [status and next steps](STATUS_AND_NEXT_STEPS.md).

## Fifty-ninth slice: robot joints on contact rings (2 December 2026)

Testing the installed app, the user found the Axoten Wave's joints were wrong:
parts broke away when turned. The first joints had been guessed from part bounds.

- **Measured rings.** The concept model's parts were cut where they meet. A
  headless Blender pass over the original GLB measured each cut ring (centre,
  normal, radius); every part pairs with exactly one ring on the body (the ears
  and the neck ring are fixed to the head and body).
- **Engine (`dpo-robot::joints`).** A child's contact ring is found from the
  meshes alone: vertices within 1 mm of the parent's surface at rest, narrowed
  to their best-fit plane, with a circle fit for the centre. **Check joints**
  sweeps each joint across its limits and measures how far ring points leave
  their seat (height along and distance from the ring axis); over 2 mm means a
  gap on one side and the part sunk in on the other. Collisions over the range
  are reported too. A point-to-mesh distance query was added to the collision
  geometry.
- **Pivot and axis edits** keep parts where they are: moving a joint shifts its
  child's frame, shape offset, mesh centroid, child joints and (for mesh links)
  the part file, which is rewritten with a new hash.
- **Axoten Wave V1** now uses the measured rings for all six joints (built-in
  model and the meshed workspace robot `axoten_wave_v1_jointed`). Arms turn about
  their outward socket axes, feet about their diagonal socket axes, the tail about
  its root ring; the arms preset is renamed `arms_turn`.
- **Falls** (no foot catches the robot, or it rolls past 60°) are reported and the
  robot is shown upright instead of tumbling; a contact-tolerance rounding mismatch
  between resting and statics was fixed.
- **Desktop:** Edit → Joint pivots (pivot/axis fields, **Apply**, **Check joints**,
  **Snap pivots to contact rings**); a "Falls over" canvas notice; `--robot-pose`.
  **MCP:** `dpo_robot_check_joints`, `dpo_robot_snap_joints`, and pivots/axes in
  `dpo_robot_edit` (17 tools).

**Evidence.** With the guessed joints the check moved the rings 18.8 mm
(shoulders), 10.6 mm (tail) and 6.7 mm (hips); the head held (0.1 mm). Snapping
on the decimated meshes placed the pivots within 0.6–1.9 mm of the measured
rings, and every joint stayed seated with no collisions across its range. The
measured rings applied exactly also pass (largest move 1.7 mm, the decimation
difference). Moving pivots left mass and centre of mass unchanged. Screenshots at
shoulders ±90° show the old joints pushing an arm into the head and the other into
the body, and the new ones turning both arms on their sockets. Motions on the
re-jointed robot: look_around, wave_hello and arms_turn feasible (margin 39–40 mm);
tail_wag fits at 18% and kick at 8%, because the tail and feet are supports.

**Validation.** 468 Rust tests passed with the cached fixtures (two joint-engine
tests on a peg-in-body model and one headless pivot-edit test added; the Wave
motion tests updated for the new joints); 11 Python tests, Clippy with warnings
denied, formatting, the 800-line audit and whitespace checks passed. The macOS
app was rebuilt and reinstalled with `--replace`.

## Sixtieth slice: bending hands (2 December 2026)

At the user's request the Axoten Wave V1 gained hands with sliders: shoulders keep
turning on their socket rings, and each hand now bends at a wrist.

- **Hands and wrists.** New links `left_hand` and `right_hand` with hinge joints
  `left_wrist` and `right_wrist` (±60°, a forward axis across the arm; positive
  lifts the hand). The left wrist sits on the GLB's own arm–hand ring at
  (18.7, 47.3, 64.2) mm; the right arm was one GLB part, so it is cut at the
  mirrored wrist plane, whose section centre (11.9, −46.3, 64.6) mm is the pivot.
- **Fit script cuts.** Mapping entries may now be `{object, cut: {point_mm,
  normal, keep}}`, keeping one side of a plane in robot millimetres (Blender
  bisect); the opening is closed like the model's own cut rings.
- **Hinge-aware joints.** A joint whose axis is more than 60° from its contact
  ring's normal is a hinge: it is held when its pivot lies on the ring, and the
  check reports how far the ring edge opens (clearance to design in). Snapping
  keeps a hinge's bending axis.
- **Presets:** `wave_hello` waves the right hand at the wrist; new `hands_up`.

**Evidence.** On the refitted meshed robot `axoten_wave_v1_hands` all eight joints
pass; the wrist edges open up to 7.4 mm (left) and 9.6 mm (right) at ±60°. No
collisions occur across any joint's range; look_around, wave_hello, arms_turn and
hands_up are feasible at full amplitude (margin about 39–40 mm). On the built-in
box model the hand boxes graze the body, so the meshes are the reference.

**Validation.** 468 Rust tests passed with the cached fixtures; Clippy with
warnings denied, formatting, the 800-line audit and whitespace checks passed.

## Sixty-first slice: `.dhx` robot projects as JSON files (2 December 2026)

Following the user's `todo.txt`, a robot can now live as a folder of small,
versioned JSON files that people and agents edit directly, without Blender.

- **Every file** carries `format` ("dhx"), `version` (1), `kind` (project,
  object, component, joint, material, rig, motion, pid), a `description` of its
  purpose and an optional `$schema` link. Unknown fields are rejected.
- **Layout:** `project.json` → `objects/<name>/object.json`, which lists one file
  per component (holding any number of parts), joint, motion and PID setting,
  plus `rig.json`; shared `materials/`; `schemas/` (JSON Schema 2020-12 for every
  kind); `docs/index.html` (the guide, also `docs/dhx/index.html` in the
  repository); `scripts/` (stored, never run).
- **Origins:** object origin; component frames at their joint pivots; part
  origin and rotation inside the component; joint pivots in the parent frame.
- **Geometry** is generated by Dhorix: inline low-poly `mesh`, `box`,
  `cylinder`, `sphere`, `extrude` (simple polygon, ear-clipped) and `revolve`
  (curved profiles). Components without `mass_kg` take volume × material
  density × fill.
- **Materials** have colour, finish (gloss, satin, matte), density, fill and an
  optional texture; the **rig** gives each joint's servo; joints record turn or
  hinge and their contact ring.
- **Use:** any robot path (Robot lab, every MCP robot tool) accepts a project
  folder; loading validates every file and errors name the file and field.
  Robot lab: Parts → **Export .dhx project**, **Reload** after editing, project
  motions listed first. MCP: `dpo_robot_export_dhx`, `dpo_robot_validate_dhx`
  (19 tools).

**Evidence.** The meshed Axoten Wave (nine components, eight joints) exported to
46 files (4.8 MB, mostly mesh rows of `[x, y, z]`), reloaded with the same
joints and mass, and passed the joint check. The demo walker and built-in Wave
round-trip exactly (joints, ratings, masses, boxes).

**Validation.** 472 Rust tests passed with the cached fixtures (three format
tests: round trips and schemas, generated geometry volumes and winding, computed
masses and named errors; one MCP test); Clippy with warnings denied, formatting,
the 800-line audit and whitespace checks passed.

## Sixty-second slice: live reload of robot files (2 December 2026)

A robot opened from a folder (`.dhx` project or parts folder) is watched: about
once a second the Robot lab fingerprints the folder's files (names, sizes and
modification times, bounded to 2,000 files and six levels) and reloads on any
change, keeping the open tab and, when the joints are unchanged, the pose. A
reload that fails validation keeps showing the last good robot and reports the
error with the file name. **Auto** next to **Reload** turns watching off.

**Validation.** One headless test edits a component's mass (reloaded live) and
then breaks the file's `kind` (error names `head.json`; the last good robot
stays). The full Rust suite, Clippy with warnings denied, formatting and the
800-line audit passed.

## Sixty-third slice: procedural parts with a step timeline (2 December 2026)

At the user's request, parts can be built procedurally in `.dhx` component files:
a base shape (`polygon`, `regular_polygon`, `rectangle`, `circle`, `box`, `sphere`)
followed by ordered `steps`: `extrude` (length, twist, taper, segments),
`move_vertices` and `move_edges` (offset and/or distance along the plane
normal), `translate`, `rotate` and `scale`. Vertices and edges follow fixed,
documented numbering (for example a hexagon's vertex 0 at +X, counter-clockwise;
after extruding, vertex n + i sits above i). Faces are triangulated in a canonical
order so matching faces split alike. `dpo_robot_part_timeline` lists numbered
vertices and edges after each step (20 MCP tools). The guide has a new section.

**Evidence.** The user's example (hexagon, vertices 1 and 2 raised 10 mm
perpendicular to its plane, extruded 15 mm) builds a closed solid of exactly the
hexagon area × 15 mm; twisted (90°, 16 segments) and tapered extrusions, a
stretched box and a sphere give the expected volumes; a mirror keeps faces
outward. A copy of the Wave project (`wave_procedural.dhx`) carries a procedural
hexagon chest badge, validates, keeps all joints seated and renders.

**Validation.** Three procedural tests (numbering and order, solids and volumes,
errors naming the step) plus the full suite, Clippy, formatting and the
800-line audit.

## Sixty-fourth slice: Files tab with a live timeline marker (2 December 2026)

The Robot lab panel has two tabs, **Robot** and **Files**. Files lists a `.dhx`
project's files in the order they are read and rendered (numbered, with kind and
path), marks files edited in the last ten seconds (●) and the file a failed
reload names (✗), and shows each component's parts with every procedural part's
base and steps. Clicking a step sets a timeline marker: the component is drawn
with that part as it stands after the step (a flat profile before the extrusion
is drawn double-sided) and its vertex numbers are drawn on the canvas. Edits to
the files rebuild the preview at the same marker. `--robot-step
component/part/step` opens the tab at a step.

**Validation.** A headless test lists the render order, previews a hexagon's base
(six numbered vertices), edits the file to eight sides and sees the preview
follow live, then returns to the finished parts; a native screenshot of the Wave
badge at step 1 was checked. The full suite, Clippy, formatting and the 800-line
audit passed.

## Sixty-fifth slice: the Robot lab renders projects only; default biped (3 December 2026)

At the user's request the Robot lab no longer offers the built-in demo walker or
Axoten Wave V1: it renders only the opened project. Opening the lab opens the
default project, `Documents/Dhorix/dhorix_biped.dhx`, created on first use from
the copy embedded in the app (`examples/robots/dhorix_biped.dhx` in the
repository); **Default** reopens it and `--robot default` starts with it.

**Dhorix Biped** (44 authored JSON files): a tapered procedural torso, a big
round head (112 mm sphere) with a procedural visor and two eyes, two arms
(shoulder swing, elbow, spherical hands) and two legs (hip, knee, ankle,
sloped procedural feet): 12 components, 11 joints, 0.75 kg (entered estimates),
three materials, a rig of typical hobby servos, PID settings per joint and four
motions (`wave_hello`, `look_around`, `arms_swing`, `squat`, which keeps the feet
flat with ankle = knee − hip). Parts are coloured by their materials.

**Evidence.** Every joint keeps its part attached across its range with no
collisions (shoulders turn on their cap rings; elbows, hips, knees and ankles are
hinges whose edges open 11–19 mm at full bend). All four motions fit at full
amplitude with a stability margin of about 20 mm; sizing the squat asks most of
the knees (0.14 N·m with the safety factor). Native screenshots show the whole
robot standing and waving. MCP robot tools now also use a project's own
motions.

**Validation.** A test writes the embedded project, loads it and checks every
joint; the headless Robot lab tests now use projects in temporary folders (the
default project is redirected there). 478 Rust tests, Clippy, formatting and the
800-line audit passed.

## Sixty-sixth slice: triangular soles and Blender-style navigation (3 December 2026)

At the user's request the biped's feet became engineered triangular plates, and
3D navigation now follows Blender.

- **Feet.** Each foot is a teal procedural sole (a triangle with its corners
  clipped, extruded 8 mm with a slight taper) carrying a black tread pad inset
  4 mm as an outline, and a small ankle cap.
- **Sole contact.** A foot link may carry its sole outline (`sole_mm`, link
  frame). `.dhx` loading fills it with the convex outline of each foot mesh's
  lowest vertices (within 1 mm); resting and statics use it instead of the
  link box corners. Rod-like feet still touch at their rounded tip.
- **Navigation.** In the Robot lab, left- or middle-drag orbits; Shift+drag or a
  right drag pans (new); the wheel zooms, Shift+wheel pans; pinch zooms; Home
  resets. In the model viewport a middle drag now orbits and Shift+middle-drag
  pans; Shift+wheel and sideways scrolling pan. `--robot-view=yaw,pitch,zoom`
  sets the robot camera at start-up.

**Evidence.** Standing, the support polygon is the hexagon spanned by the two
soles (not a rectangle) with a 20.7 mm margin; all four project motions fit at
full amplitude (minimum margin 20.2–20.7 mm) and every joint stays attached.
These are quasi-static results with entered masses.

**Validation.** 478 Rust tests (biped test extended with sole outlines, support
and motion fits; navigation tests updated, a Robot lab pan test added); Python
tests, Clippy with warnings denied, formatting, the 800-line audit and
whitespace checks passed.

## Sixty-seventh slice: CadQuery part scripts; stage dropdown (3 December 2026)

At the user's request, `.dhx` part geometry is now written as CadQuery Python scripts
instead of the JSON procedural steps, and the main window's separate stage row was
removed for a more consistent ribbon.

- **Vendored CadQuery.** The whole CadQuery v2.8.0 source tree (Apache-2.0) is
  copied, without its `.git` folder, to `third_party/cadquery` with a `VENDORED.md`
  provenance record. AGENTS.md and the length check now exempt unmodified
  `third_party/<name>/` packages that carry such a record (the record is checked).
  `scripts/setup_cadquery.py` installs the binary runtime (`cadquery-ocp` and the
  packages from CadQuery's `setup.py`) into the git-ignored `.venv-cad` with uv.
- **`cadquery` geometry.** A part names a script (`# dhx part-script version 1`
  header, inside the project) and `params`. Loading builds every uncached script in
  one isolated Python process (`python -I`, five-minute limit, bounded output),
  welds the tessellation (0.1 mm, 0.15 rad) and stores each mesh in
  `cache/cadquery/<key>.json` (new kind `mesh_cache`), keyed by script bytes,
  parameters and tolerances; errors name the script and line. Projects carrying the
  cache load without Python. Live reload ignores `cache/`. The Files tab lists the
  scripts in load order with each part's parameters. JSON `procedural` parts are
  still read but superseded.
- **Default biped.** All 26 parts now come from four scripts: `tapered_block.py`
  (torso shell and visor, tapered with rounded edges), `rod.py` (limbs, neck, ankle
  caps, rounded ends), `ball.py` and `foot_plate.py` (the clipped triangular sole
  with chamfered top edges, and its inset tread pad). The embedded copy includes the
  scripts and the 14 generated meshes (1.9 MB).
- **Stage dropdown.** The ribbon starts with a labeled **Stage** dropdown with ◀/▶,
  **Hide stage panel** and the unsaved marker, styled like the Inspect group.

**Evidence.** The biped still loads with 12 components and 11 joints (entered
masses, 0.75 kg), every joint stays attached, and all four motions fit at full
amplitude. A changed parameter rebuilds only that part through the runtime (a
113.25 mm ball within 1 % of the exact sphere volume) and stores it; a failing
script reports its file and line. These are quasi-static results.

**Validation.** Four new tests (two need the runtime and are opt-in), the stage
tests updated for the dropdown, the Python length-check test extended; the full Rust
suite with ignored tests, Clippy, formatting, the 800-line audit and whitespace
checks.

## Sixty-eighth slice: `.dhx` projects are Python (3 December 2026)

At the user's request the remaining JSON project files were removed: a `.dhx`
project is now a folder whose `project.py` builds the robot in Python. Slices 61–64
and 67 describe the JSON format this replaces; it is no longer read.

- **`dhorix` API.** `project.py` does `import dhorix as dx` and creates one
  `dx.Robot` with `material`, `component` (then `part`), `joint`, `servo`, `motion`
  and `pid`. Part shapes are CadQuery objects or `dx.mesh_file("meshes/x.obj")`.
  Every value is checked in Python and again in Rust; each item records the
  `file:line` that defined it, and errors (including Python exceptions in imported
  part modules) name it. The project folder is on the import path.
- **Build and cache.** One isolated Python process (`python -I`, five-minute limit,
  bounded output) runs the project and tessellates every part (0.1 mm, 0.15 rad).
  The result is stored in `cache/build.json`, keyed by every `.py`/`.obj` source,
  the API and the tolerances, so an unchanged project opens without Python.
- **Export.** `dpo_robot_export_dhx` and the Robot lab write `project.py`
  (imported meshes as OBJ files, primitives as CadQuery boxes, cylinders and
  spheres) with a matching cache. The default biped is about 130 lines of
  `project.py` plus three part modules. The Files tab lists the Python files run
  and each component and part with its line; the procedural timeline, its MCP
  tool `dpo_robot_part_timeline` and `--robot-step` were removed (19 MCP tools).
- **Your default project.** The previous JSON copy in `Documents/Dhorix` was kept
  beside the new one as a backup.

**Evidence.** The scripted biped loads with every joint attached, six-point
triangular soles, a static margin above 5 mm and all motions fitting at full
amplitude. Editing `project.py` reloads live; a broken line keeps the last robot and
names `project.py:<line>`. These are quasi-static results.

**Validation.** The `.dhx` tests were rewritten (three need the runtime and are
opt-in, plus one MCP and one desktop live-reload test); the full Rust suite with
ignored tests, Clippy, formatting, the 800-line audit and whitespace checks.

## Sixty-ninth slice: the default robot is a servo-frame skeleton (3 December 2026)

At the user's request the default project replaces the rounded biped with a robot
skeleton: a bare servo frame, `examples/robots/dhorix_skeleton.dhx` (created in
`Documents/Dhorix/dhorix_skeleton.dhx`; an existing `dhorix_biped.dhx` there is
left alone).

- **Frame parts in CadQuery.** `parts/frame.py`: servo bodies with mounting ears,
  horn hubs, open strut links (corner rails, windowed sides, flat end caps), plates
  with hole grids, hexagonal standoffs, a two-finger gripper and slotted sole
  plates. `parts/head.py`: a sensor head with two camera lenses and an antenna.
  The chest is two plates on standoffs holding the battery, controller board,
  shoulder servos and neck servo; the pelvis carries the hip servo pair on its
  axle and the waist servo.
- **Rig.** 13 components and 12 servo joints: waist and neck turn on centred horn
  hubs, shoulders and hips on horn hubs seated on servo mounts, and elbows, knees
  and ankles hinge on a flat strut end through each pivot, so every joint passes
  the attachment check. SG90, MG90S and MG996R ratings, PID gains scaled to
  torque, and five motions: `wave_hello`, `look_around`, `twist` (waist with arm
  swing), `arms_swing` and `squat`. Masses are entered estimates (0.65 kg).

**Evidence.** All 12 joints stay attached with no collisions across their limits;
the robot stands with a static margin above 5 mm on its two sole plates, and every
motion fits at full amplitude. These are quasi-static results, not measured ones.

**Validation.** The default-project tests now cover the frame robot (13
components, 12 joints, five motions, an edited head rebuilt through CadQuery); the
full suite with ignored tests, Clippy, formatting, the 800-line audit and
whitespace checks.

## Seventieth slice: a playground world (3 December 2026)

At the user's request a project can build a world for the robot to stand in, and
the default project has one.

- **`dx.World`.** `dx.World(name, spawn_mm, spawn_yaw_deg)` and `world.add(name,
  shape, color_rgb, origin_mm, rotation_deg)`: solid CadQuery shapes (or OBJ meshes)
  in world millimetres, tessellated and cached with the robot. The default
  project's `world.py` builds a floor with a square and a round pit (40 mm deep),
  three 12 mm steps to a 36 mm landing and a ramp down, a walled hall behind an
  entrance gate, two crates, two barrels, a hurdle and a ball.
- **Placement in `dpo-robot::world`.** A triangle grid answers the highest
  upward-facing surface under a point (within 30 mm climbing reach of the level
  the robot stood on) and whether a point lies inside a closed item. `place` sets a
  level-ground pose at the spawn point on the ground under its supporting feet and
  reports uneven ground, feet with nothing under them, and items the robot's mesh
  points pass into.
- **Robot lab.** The world is drawn around the robot (large faces split for depth
  sorting) instead of the grid; the support polygon sits on the ground it stands on;
  a status line names the ground height and any warnings; **World** hides it.
  Playback follows the ground it reached. MCP validate lists the world's items.

**Limits.** Poses, gaits and motions are still simulated on level ground; the world
places and checks the result. Climbing, slipping and falling are not simulated.

**Validation.** World height, pit, inside and placement unit tests; the default
project stands on the floor clear of every item, finds the landing and the pit
bottom, and reports a spawn inside the hall wall; the lab shows and hides the
world. Full suite with ignored tests, Clippy, formatting, the 800-line audit and
whitespace checks.

## Seventy-first slice: gravity, lift and drop (3 December 2026)

- **`dpo-robot::gravity`.** The robot falls, lands, slides and tips as one rigid
  body on the world's upward-facing surfaces (or level ground), its joints held at
  a held pose or a gait/motion schedule. It reports landing time, impact speed,
  peak ground load (× weight), final tilt, whether it came to rest, tipped over
  (more than 45°) or fell off the world.
- **Robot lab.** A **Gravity** row: **lift** (0–400 mm, previewed in the view),
  friction μ, **Drop** (3 s, cancellable job) and **Play with gravity** for the
  current gait or motion. Playback shows the simulated root motion and a status
  line labelled "simplified rigid-body simulation, joints held rigid".
- **Finding.** The default skeleton lands upright from up to 60 mm but rocks back
  over its heels from 100 mm: its centre of mass is 9 mm behind the soles' centre
  and 23 mm in front of the heel edge, 117 mm up.

**Limits.** Simplified simulation, not a measurement: no servo compliance, stalls,
backlash, part deformation or realistic bounce; contacts are penalty springs;
limbs pushing into a wall's side pass through it (reported as hits); walking over
terrain is not closed-loop controlled.

**Validation.** Free-fall landing time within 0.01 s, impact speed within 3 %, rest
upright on the feet; standing still drifts under 1 mm; a 60° lean tips over; no
floor means lost. The default skeleton dropped 30 mm in the playground stands; over
the round pit it ends up in it. The lab's **Drop** lands at 0.08 s and reports a
rest upright. Full suite with ignored tests, Clippy, formatting, the 800-line
audit and whitespace checks.
