# Robot lab — digital twin and motion optimization (Phase 7B)

Added 2 December 2026 at the user's request: use Dhorix itself, instead of
separate tools, to simulate and optimize robots before printing them. The pasted
proposal named Fusion 360, Webots, MuJoCo, Wokwi and PlatformIO. This page maps
each capability to what Dhorix does in-house, in our own Rust code (`dpo-robot`),
and states what it cannot do. Agents reach it through the
[MCP server](MCP_SERVER.md); people through the desktop **Robot lab**.

## Status

| Capability (from the proposal) | Dhorix Robot lab | Status |
|---|---|---|
| Robot description (links, joints, limits, masses) | Versioned `dhorix-robot` JSON; demo walker and Axoten Wave V1 built in | ✓ |
| Forward kinematics, joint motion limits | Joint tree with revolute joints and limits | ✓ |
| Mass, centre of mass | Link masses at shape centres, or mesh volume centroids | ✓ |
| Balance / tipping | Support polygon, signed stability margin, rocking onto other feet | ✓ |
| Motor torque (τ = m·g·r·sin θ, generalized) | Quasi-static joint torques including ground reactions | ✓ |
| Interference | Link boxes, refined by triangle-mesh tests for mesh links | ✓ |
| Inverse kinematics | Two-link leg IK for Cartesian foot paths | ✓ |
| Motion study | Crawl/trot gaits and eased keyframe motions, played back in the desktop | ✓ |
| Kinetic / gait optimization | Own seeded search for the fastest feasible gait | ✓ |
| Motion fitting | Largest safe amplitude, then servo-limited timing | ✓ |
| Weighed masses and servo ratings | Edits by name, saved to a new robot folder | ✓ |
| Motor selection | Lightest catalog servo meeting peak torque × safety and speed × 1.2 | ✓ |
| PID tuning | Single-joint dynamics with saturation; step response and auto-tune | ✓ |
| Link geometry from real parts | Parts folders, Blender round trip, mesh bounds and centroids | ✓ |
| Agent access | `dpo-mcp` tools for Claude and other MCP clients | ✓ |
| Robot as code | `.dhx` projects: `project.py` builds materials, components, CadQuery parts, joints, servos, motions and PID with the `dhorix` API; cached builds, live reload ([guide](dhx/index.html)) | ✓ |
| Full dynamics (falling, contact physics) | Rigid-body simulation with ground contact and friction | R3 |
| Sensor simulation (IMU, distance) | Derived from simulated motion; noise models | R3 |
| Software-in-the-loop | Controller API driving the simulated robot; record/replay | R4 |
| URDF exchange | `robot.urdf` written with every parts folder; import later | Export ✓ |
| Hardware-in-the-loop | Serial link to an ESP32 sending joint commands | R5 (needs approval) |

Not planned in Dhorix: circuit-level electronics emulation (Wokwi), firmware
builds and flashing (PlatformIO) and PCB design (KiCad).

## Algorithms (our own implementations)

- **Kinematics:** joint tree with homogeneous transforms (Rodrigues rotation about
  each joint axis), evaluated root to leaves from a possibly tilted root frame.
- **Ground contact:** a leg segment (box clearly longer along a near-vertical
  axis) touches with its rounded lower end; other foot links touch with their
  corners, so a flat pad supports over its whole face. Points within the contact
  tolerance (1 mm) of the lowest one are in contact.
- **Statics:** weights at mass centres; vertical reactions by a minimum-norm
  moment balance over the contacts (clamped to push only); joint torque =
  axis · Σ (r − p) × f over the child subtree's weights and reactions.
- **Stability:** convex hull of contact points; signed distance from the centre
  of mass's ground projection to its edges.
- **Rocking (keyframe motions):** the robot is lowered level; while the centre of
  mass lies outside the support, it rolls about the nearest support edge or point
  until another foot point lands, or reports a fall after a quarter turn.
- **Gaits:** each leg tracks a foot path in its sagittal plane through two-link
  IK: straight stance strokes at equal speed (no slip), a raised swing arc, and a
  fore-aft body sway at twice the gait frequency. Mid-stance feet sit under the
  standing centre of mass, at one common hip height so unequal legs keep the body
  level. Progress is the backward motion of feet in stance.
- **Keyframe motions:** smoothstep easing between keyframes; presets by joint
  name (`look_around`, `tail_wag`, `wave_hello`, `arms_turn`, `hands_up`, `kick`).
- **Optimization:** seeded random sampling, then a (1+1) evolution strategy with
  one-fifth-rule step adaptation over period, step length and height, stance
  knee, duty, sway amplitude and phase. Infeasible gaits rank by normalized
  constraint violation.
- **Joint control:** J·θ̈ = τ − b·θ̇ + τ_gravity(θ), PID torque saturated at the
  rating, 0.5 ms semi-implicit Euler; auto-tune minimizes ITAE plus overshoot and
  error penalties, starting from (never worse than) the given gains.
- **Collisions:** oriented-box separating-axis tests between non-adjacent links;
  for robots with imported meshes, each overlapping pair is then tested triangle
  against triangle (per-link bounding-volume hierarchy, separating axes). Pairs
  already touching at rest are ignored.
- **Joints:** a child link's contact ring is its mesh vertices within 1 mm of
  the parent's surface at rest, narrowed to their best-fit plane; a circle fit
  gives the ring's centre and its normal the axis. **Check joints** sweeps each
  joint across its limits and measures how far ring points leave their seat
  (height along and distance from the ring axis): more than 2 mm opens a gap on
  one side and sinks the part on the other. **Snap** moves pivots and axes onto
  the rings; moving a pivot keeps the part in place (its frame, shape offset,
  centroid, mesh and child joints shift back by the same amount).
- **Gravity:** the whole robot is one rigid body (mass, centre of mass and
  inertia from the links, recomputed as the pose changes) with its joints held
  at the commanded angles; 0.5 ms semi-implicit Euler. Feet press through their
  sole points, other links through thinned mesh points (or box corners). The
  ground's stiffness (5 × weight per mm) and damping (ratio ~0.7) are shared by
  the points pressing in; damping grows with depth over the first millimetre;
  Coulomb friction is regularized below 5 mm/s and capped at what stops a slip
  in one step. Only upward-facing surfaces push back.
- **Motion fitting:** bisection on the fraction of keyframe angles kept until the
  robot stands, stays within torque ratings and limits and is collision-free;
  then time is scaled by the largest peak-speed / rated-speed ratio (× margin).
- **Parts:** link meshes are OBJ files in link frames (mm). On import, a changed
  part's bounding box becomes the link's collision box and its volume centroid
  the centre of mass; masses stay as entered or follow volume × effective density.

## Axoten Wave V1

The team's concept model (`sample-files/wave-roboto`, a Tripo-generated GLB of
11 parts, about 180 mm tall, seated; local only and not in Git) defines the
built-in **Axoten Wave V1**: body, head (with ears), two arms, two feet and a
tail, on the six V1 joints of the proposal (head yaw ±60°, shoulders ±90°, hips
±45°, tail yaw ±30°), rated like MG90S-class micro servos. Link boxes and joint
positions come from the GLB part bounds. **Masses are entered estimates**
(0.49 kg in total, including servos and electronics), not weighed parts.

Fitting the GLB onto the robot used `dpo_robot_blender_fit_script` with:

| Link | GLB objects |
|---|---|
| body | `tripo_part_1`, `tripo_part_10` (neck ring) |
| head | `tripo_part_0`, `tripo_part_6`, `tripo_part_7` (ear pods) |
| left_arm | `tripo_part_8`, `tripo_part_9` |
| right_arm | `tripo_part_3` |
| left_foot / right_foot | `tripo_part_4` / `tripo_part_5` |
| tail | `tripo_part_2` |

Blender 4.5.4 ran headless (factory settings, about 15 s): 12,000 triangles per
link, with each part's open cut loops closed (one to eight per link). The fitted
bounds matched the built-in boxes within 1 mm.

**Joints on the cut rings.** The first joints were guessed from part bounds and
the user found that parts broke away when turned. The model's parts were cut at
rings where they meet (measured in Blender from the original GLB); a joint on a
ring's centre, turning about its axis, keeps the part seated. The joint check
showed the guessed joints moving the rings 7–19 mm off their seats; all six now
sit on the measured rings (snapping on the decimated meshes lands within 2 mm):

| Joint | Ring centre (mm) | Axis (ring normal) | Ring radius |
|---|---|---|---|
| head_yaw | (6.7, −0.2, 75.0) | (0.01, 0, 1): vertical | 13.5 mm |
| left_shoulder | (15.3, 24.2, 58.0) | (0, 0.96, 0.29): outward, 17° up | 7.8 mm |
| right_shoulder | (9.9, −23.0, 58.2) | (0.06, −0.95, 0.32) | 7.9 mm |
| left_hip | (23.8, 22.9, 20.9) | (0.58, 0.62, −0.52): forward, out, down | 10.6 mm |
| right_hip | (26.1, −20.8, 21.8) | (0.58, −0.61, −0.53) | 10.4 mm |
| tail_yaw | (−17.4, 3.6, 22.4) | (−0.94, 0.06, −0.33): back, down | 16.8 mm |

So each arm turns about its own outward socket axis. Each hand then bends at a
wrist (hinge, ±60°, positive lifts the hand): the left on the GLB's arm–hand ring
(18.7, 47.3, 64.2) mm, the right on a mirrored cut through the one-piece right
arm (11.9, −46.3, 64.6) mm. The wrist edges open up to about 10 mm at ±60°, so
the printed wrists need that clearance (see part 3, slice 60).
Quasi-static results on the meshed robot with these joints (mesh collisions):

| Motion | Result |
|---|---|
| look_around, wave_hello (at the wrist), arms_turn, hands_up | Feasible, margin about 39–40 mm, no collisions |
| tail_wag | Fit keeps 18%: the tail is a support, and turning it lifts the robot |
| kick | Fit keeps 8%: the feet stand on the ground, and turning them rocks the robot |

Earlier the same day, with the guessed shoulder pivots, raising the arms
sideways met the head after about 21°; that limit no longer applies.

Shoulder holding torques are about 0.004 N·m with these estimated arm masses,
far below the proposal's 150 g / 70 mm worst case (0.103 N·m), which remains the
conservative design check until parts are weighed.

## Using it

- **Desktop:** ribbon → **Robot lab** (beside Section analysis). It opens the
  default project (the Dhorix Skeleton, `examples/robots/dhorix_skeleton.dhx`) or any
  project or robot folder; Pose, Gait, Motion, Motors, PID and
  Edit and Parts tabs; custom keyframes and **Fit motion** under Motion; joint
  pivots, **Check joints** and **Snap pivots to contact rings** under Edit; drag
  to orbit, scroll to zoom. A pose that falls over is reported and shown upright. The workflow stage does not change.
  `dpo-desktop --demo --robot wave --robot-play wave_hello` opens it directly.
- **Agents:** see the [MCP server](MCP_SERVER.md).

## Honesty rules

- Results are **quasi-static**: inertia, momentum and dynamic balance are not
  modelled. Dynamic gaits such as trotting can work on a real robot even where the
  static margin is negative; fast motions need more margin than reported.
- Torques exclude acceleration, impacts, friction and gearbox losses. Catalog
  values are typical datasheet figures; verify with your supplier and add margin.
- Collisions use link boxes, or meshes when imported; touching at rest is
  ignored. A part wholly inside another, or passing through it between samples,
  is not detected.
- PID results model a custom position loop. Hobby servos have their own
  controller.
- Feet do not slide. PLA/PETG flexibility, backlash, wear and battery behaviour
  need physical tests.
