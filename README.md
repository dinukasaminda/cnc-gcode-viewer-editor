# Dhorix Prints

Workshop tools for 3D printing, CNC and electronics. One codebase ships as a **web app** and as a **macOS desktop app** (Tauri).

The home page shows a card for each tool:

| Tool | Route |
|---|---|
| G-code Timelapse — view sliced G-code, plan capture layers, inject validated Klipper parking moves (Dhorix TL v1) | `/tools/gcode-timelapse` |
| Print Optimizer — orientation screening, overhang/bridge/support map, symmetry, robot leg mechanism designer with CAD drawing export; opens the native optimizer for structure, topology, printer parameters, section analysis and robot lab (model tools desktop only) | `/tools/print-optimizer` |
| Quadruped Leg (8-DOF) — robot leg mechanism designer on its own: servo sizing, knee options A–D, 3D model you pose by dragging, CAD drawings, Fusion 360 parameters (same design as Print Optimizer's leg category) | `/tools/quadruped-leg` |
| Hirth Coupling — indexed face-serrated joint: dimensions + 3D verification | `/tools/hirth-coupling` |
| Image Assets — crop named parts (3D sides template) to PNG / JPEG | `/tools/image-assets` |
| Image → 3D | `/image3d` |
| 3MF Engrave — pick a flat face or round wall of a 3MF, cut a black-on-transparent PNG into it (depth, straight / curved / V-groove edges), export a closed 3MF | `/engrave` |
| 3MF Simplifier | `/simplify` |
| Perfboard | `/perfboard` |
| PCB CNC (FlatCAM G-code simulator) | `/pcb` |

## Web app

```bash
npm install
npm run dev        # http://localhost:5173
npm run build      # static site in dist/ — deploy anywhere (SPA: route unknown paths to index.html)
```

## Desktop app (Tauri)

Needs Rust (`rustup`) and Xcode command line tools.

```bash
npm run desktop:dev       # native window with hot reload
npm run desktop:build     # .app + .dmg in src-tauri/target/release/bundle/
npm run desktop:install   # build and copy "Dhorix Prints.app" into /Applications
```

The desktop build uses the same `dist/` output. Differences are handled at runtime in `src/core/platform.ts`: files are saved through the native Save dialog instead of a browser download, and routes use `#/path` hashes.

### Print Optimizer (desktop only)

The Print Optimizer tool calls the Rust engine merged in [`optimizer/`](optimizer/README.md) (`dpo-core`, `dpo-io`, `dpo-mesh`, `dpo-optimize`) through Tauri commands in `src-tauri/src/optimizer/`. Model, Optimization, Inspection and Export run inside Dhorix Prints. Structural analysis, topology, printer parameter lists, section analysis and the robot lab open the native **Dhorix Print Optimizer** window with the current model (a posed copy when it was turned). That window is found at `$DPO_DESKTOP`, `/Applications/Dhorix Print Optimizer.app`, or `optimizer/target/{release,debug}/dpo-desktop`; install it once with:

```bash
python3 optimizer/scripts/package_macos.py --install
```

The **Optimization** stage is split into categories: *Print orientation*, *Overhang & supports*, *Robot leg mechanism* and *Objective stack* (native). Each category has its own controls and results panel.

### Robot leg designer and drawings

Open it from the **Quadruped Leg (8-DOF)** card on the home page (or `/tools/quadruped-leg`, `/leg`), or from *Print Optimizer → Optimization → Robot leg mechanism*; both edit the same saved design. It implements [`docs/robot-leg-calculations.md`](docs/robot-leg-calculations.md) and the Q1 knee actuation document in `src/core/robotLeg/`. New designs default to a 2-DOF leg (8-DOF robot). It also runs in the web build, without the Rust engine.

- **Knee drive type** — the four options of [`docs/Dhorix_Q1_Knee_Actuation_Options_and_Calculations.md`](docs/Dhorix_Q1_Knee_Actuation_Options_and_Calculations.md):
  - *A — direct drive:* servo on the thigh at the knee, α = φ. Simplest, but its mass swings with the leg.
  - *B — offset pushrod five-bar:* knee servo on the chassis away from the hip. Solved by loop closure; k_a and k_h vary with pose.
  - *C — coaxial four-bar / parallelogram:* knee servo on the hip axis. The parallelogram gives α = θ3 (1:1).
  - *Bell crank (B / C variant):* a crank on the knee servo pulls an upper rod to a triangular bell crank that pivots on the thigh; the bell crank's other arm pushes a lower rod to the shin lever. This is a six-bar (two four-bar loops, mobility 2). Inputs: pivot along the thigh and its offset, input arm b_in, output arm b_out, the angle between the arms, and the two rod lengths. The arms set the ratio, k_a ≈ r1·b_out / (b_in·r2): a longer output arm gives more knee travel per servo degree and needs more servo torque. The defaults form two parallelograms (1:1, like C) with 160° between the arms, which keeps both transmission angles inside 30°–150°. *Set rods for 1:1* recomputes the rods after you change the arms. Checks: both rods assemble over the range of motion, the worse of the two transmission angles, η_linkage² (two rod stages), and the pivot sitting on the thigh. The gait simulator and both optimizers can tune the bell crank.
  - *Shin lever shape (pushrod and bell crank):* a single tab, or a triangle plate joining the knee pin, the rod pin and a point down the shin (*Plate down the shin*). The kinematics are the same; the plate is stiffer and appears on sheet 1, in 3D and in the Fusion export (knee_plate_web).
  - *D — timing belt or cable:* servo on the hip axis. GT2 / HTD 3M / HTD 5M pulleys, or cable drums. Ratio i = R_knee / R_servo divides knee torque by i and multiplies servo travel by i. Checks tension against the allowable and gives the belt loop.

- **Knee servo mount (C and D):** *Outboard* puts the knee servo on the far side of the leg, on the hip axis. *Inboard* puts it on the chassis side next to the hip servo. A hobby servo has a solid output spline, so it can't sit coaxially behind the hip servo. Instead the crank or servo pulley turns on a concentric bearing hub around the hip axis, and the knee servo drives the hub through:
  - *Parallel bars (default):* equal levers on the servo and the hub (default 24 mm), joined by bars as long as the centre distance. This forms a parallelogram, so the hub turns with the servo 1:1 in the same direction. With *2 bars* (default) each lever is double-ended, with one bar on each side of the line between the hip axis and the servo shaft. The two bars share the load, and neither can pass the hip axis or the servo shaft. A bar's centreline sits lever·sin ψ from both axes, where ψ is the lever angle to the line of centres. The hub lever is set square to that line at mid travel, so ψ min = 90° − knee travel / 2. That is 31° with the ±60° servos. Checks: ψ min ≥ μ min; bar pin bearing p = F / (d·t) with F = τ / (lever · sin ψ · bars); and *Bars clear the hip axis and servo shaft*: lever · sin ψ min − hub boss radius − half the bar width ≥ 1 mm. Larger knee travel (for example ±90° servos) brings the bars into the hub, so use the gear pair there.
  - *1:1 gear pair:* module and face width, Lewis tooth bending check, η_gear. It reverses the servo direction.
  - *Triangle plate on the hip axis (one link)* — pushrod and bell crank drives: the hub is one triangular plate with three holes: the hip axis bearing, the pushrod pin (crank r1) and a link pin (*Plate link arm*). One link, as long as the centre distance, joins the link pin to a horn of the same radius on the knee servo, so the plate turns with the servo 1:1 in the same direction. The plate angle is set so the link is square to the line of centres at mid travel (shown in the derived values, on sheet 1 and in the Fusion export as knee_plate_angle). One link carries the whole load and has dead points, so the same ψ, pin-bearing and clearance checks as the bars apply; with the default 3 mm pins the link pin fails SF 3, and 4 mm pins with 8 mm bearing pass.

  Place the servo at any angle around the hip (default 180°, behind the hip; centre distance 44 mm). Drag the knee servo in the 3D tab to swing it around the hip. The checks include body clearance to the hip servo (tabs included). Sheet 1 draws the bars and levers (or the gears) with the centre distance. The Fusion export adds knee_bar_count / lever / length / phase (or knee_gear_*), knee_gear_center and knee_servo_orbit / x / z.

  The results panel and sheet 3 compare A–D on the same leg: knee torque, servo travel, swinging mass, hip inertia, swing speeds and pass/fail. *Use* applies that variant. B is synthesized with the knee servo at (−10, +10) mm when the current design is not already B.
- **Q1 calculations:** velocity ratios φ̇ = k_h·θ̇2 + k_a·α̇ for each pose and a near-singularity sweep. Joint torques τ = Jᵀ F mapped to the actuators: τ_m,h = τ_h + k_h·τ_k and τ_m,k = k_a·τ_k / η. Also gravity torque at the swing apex (the knee carries only the shin and foot), peak servo speed and τ·ω power over the swing, link bending σ = 6M / (w·h²), pin bearing p = F / (d·t), and battery runtime. Choose a 2-DOF leg (Q1, 8-DOF robot) or 3-DOF leg (with hip roll).
- **Knee servo position on sheet 1:** when you move the knee servo (drag, inputs or option B offsets), sheet 1 records it: a *Knee servo position* table (mount side, shaft X / Z from the hip pivot, radius and angle, body direction, hub drive, clearance to the hip servo), X / Z dimensions from the hip pivot, and notes line 5. *Reset knee servo position* (left panel) and *Reset knee servo* (3D toolbar) return it to 180°, 44 mm, body 180°.
- **Sheet zoom and pan:** on the drawing tabs, drag to pan (hand) and use the wheel, trackpad pinch or two-finger touch pinch to zoom (40–1600 %). Two-finger trackpad scroll pans; double-click zooms ×2. *−*, *+* and *Fit* sit at the bottom right. The SVG is redrawn at each zoom, so lines stay sharp.
- **Servo rotation limits (per servo):** under *Servo & placement*, the *Servo rotation limits* preset (±45°, ±60° default, ±90°, ±135°) sets every servo and the hip θ2 limits to the same ±. *Hip servo ±*, *Knee servo ±* and, for 3-DOF legs, *Roll servo ±* then set each servo on its own (the preset shows *Per servo*). Each servo's travel must fit its own limit, capped by the servo's safe travel: the hip θ2 span, the knee servo travel and the roll min…max span (checks *Hip / Knee / Roll servo travel*). The gait simulator checks hip and knee travel against their own limits. Designs saved with the old single limit load with that value for every servo. With C and D the knee servo follows the shin's absolute angle (α = θ3), so its travel is the hip span plus the bend span. The knee servo window (±limit about the key postures) therefore limits which hip and knee combinations are reachable; the workspace outline and the sweep show that. Direct drive (A) has α = φ and needs no clipping.
- **Left panel — input values and derived values:** the left panel lists only values you type, under *Input values*. Everything the model calculates sits in a read-only *Derived values* group at the bottom: mechanism and mapping, L1 + L2, the locked parallelogram r2 / Lc and knee servo pivot, belt ratio / pitch diameters / loop, inboard hub bars or gears (ψ min, bar force and pin pressure, hub clearance, knee servo shaft X / Z, gap to the hip servo), knee servo window, servo travel use, foot force, required torques, knee drive η, swinging mass and inertia, and servo data.
- **Gait simulation (right panel, Rust):** pick *Walking*, *Running*, *Stand* or *Down*, and an algorithm (*Differential evolution*, *Particle swarm*, *Simulated annealing* or *Nelder–Mead*). Then press **Run simulation**; **Stop** ends a run early and keeps the best inputs so far. The engine is the Rust crate [`optimizer/crates/dpo-leg`](optimizer/crates/dpo-leg). It runs in the desktop app (Tauri commands `leg_sim_start` / `leg_sim_poll` / `leg_sim_stop` / `leg_sim_evaluate`) on its own thread; the browser build shows the controls with Run disabled. Each candidate replays one gait cycle through the leg:
  - Foot path from the requirements. Walk is a lateral-sequence crawl (duty 0.75, cycloid swing). Run is a trot (duty 0.4, stride ×1.4, swing ×0.7). Stand is at tall height with a ±25 % weight shift. Down goes tall → crouch → tall in 3 s.
  - Loads: half-sine stance force, link weights and joint inertia.
  - Checks:
    - Inverse kinematics and joint, μ and travel limits.
    - Hip and knee torque × SF against the servo's torque–speed line.
    - Link bending and pin bearing × SF_struct.
  - Physical inputs are tuned in their min–max ranges (*Inputs to tune*): thigh, shin, crank, lever, pushrod, lever index, knee servo X / Z, pulley teeth, link section, pin Ø. Gait inputs are tuned the same way: walk / tall / crouch height, stride, stride centre, step height, swing time. Link mass, and with it the robot mass, scales with length × section.
  - **Objectives**, each on or off with a priority (Very high 10 · High 3 · Medium 1 · Low 0.3):
    - *Avoid falling:* all four feet replay the path and the centre of mass must stay inside the support polygon by the balance target. Crawl uses body sway toward the support centroid; trot measures the offset from the diagonal line. A stalled servo also counts as falling.
    - *Keep servo torque within safe limits*.
    - *Structural strength*.
    - *Walk over dirt and small stones:* the foot lands on a stone and in a hole (± stone height) with 1.25× impact, and the step must clear the stone by 5 mm.
    - *Reduce power consumption:* copper loss V·I_s·(τ/τ_s)² + τ·ω, with I_s estimated at 0.1 A per kg·cm.
    - *Increase walking speed:* stride ÷ stance time.
    - *Minimize robot weight*.

    Reach, joint limits, μ window, servo travel and linkage assembly are always hard limits. Body length / width, CoM offset, sway, balance target, stone height, budget and seed are under *Robot body, terrain & run*.
  - **Auto re-optimize** (on by default, *Max reruns* 3): when a run ends and its best leg still fails range of motion on any axis (foot out of reach, hip / knee joint limits, transmission angle μ, servo travel, linkage cannot assemble) or collapses (hip or knee servo torque margin < 1, robot tips over), the panel starts another round from the best values so far. Each round re-centres every tuned range on its new value (never narrower than before). It also adds the inputs that move the failure and apply to the drive: thigh / shin for reach, joints and the hip; crank, lever, pushrod, lever index, knee servo X / Z or the bell crank arms / angle / rods for μ and assembly; crank, lever or pulley teeth for knee travel and knee torque; thigh / shin / stride centre for balance. It stops when nothing fails, the cost stops improving, the run was stopped or the reruns are used up. While it runs the progress line shows *Round n / max* and what it is fixing. Afterwards a round list shows the failures, added inputs and cost of each round, and the results cover the whole chain: start of round 1 against the best of the last round, with every tuned input.
  - When the run ends (or is stopped) the panel lists each tuned input: now vs best, with **Use** per row and **Apply all to left panel**. A results table compares start vs best: margins, balance, stones, power ×4 legs, speed, peak torque and link mass. Edit values or ranges and **Re-run simulation** to try again.
  - **Simulation tab** (after *3D model*): the optimized input parameters drawn as an A3 / A4 sheet. It shows leg poses and the foot path (start grey, optimized blue), the input / result / objective tables, servo margins over the cycle and the optimizer convergence. It zooms like the other sheets, and *Export drawings…* includes it as the last sheet.
  - Quasi-dynamic estimate: no Coriolis terms, rigid body, flat stance. Confirm on the printed leg. Run a request JSON from the command line with `cargo run -p dpo-leg --example leg_sim -- request.json` (in `optimizer/`).
- **Inputs:** requirements (mass, stance legs, safety factor, heights, stride, step height, swing time, joint limits, μ window, maximum leg length, leg DOF), leg geometry and link masses, drive parameters, efficiencies η, link section and pins with allowables, battery, and servo placement (knee servo X/Z, drive plane offset, roll offset).
- **Checks:** reachability of every posture, drive assembly over the full range, transmission angle, servo travel, hip / knee / roll torque, swing gravity and speed, structure and pins against the selected servo and material. Torque uses the spec §7 method or the exact Jacobian / transmission method.
- **Optimize leg…:** a deterministic search (seeded sampling, then pattern search) over the variables you mark free. It keeps every check passing and minimises peak torque, transmission-angle error, knee travel or hip inertia.
- **Export drawings…:** vector PDF (all sheets), PNG or SVG on A3 or A4. Sheet 1 is a dimensioned side and front assembly with servo bodies, tabs and holes taken from the library, the workspace, range-of-motion arcs and ghost postures. Every left-panel input that sets something on sheet 1 has a numbered balloon there (black = leg, teal = knee drive, orange = requirement), and the *Input key* table under the front view lists each number with its field name and value. The left panel shows the same number next to the field, so you can go from a field to the drawing and back. Sheet 2 holds the parameters, postures (with k_a / k_h), checks, a μ-φ chart and the PWM calibration. Sheet 3 holds the A–D options table, the Q1 §12 decision criteria, a k_a / k_h chart, structure and swing / power tables.
- **3D model tab:** next to the sheets. Shows the leg, servos (with tabs), crank / rod / rocker, belt and pulleys or knee servo, at any key posture or with manual θ2 / φ sliders. Drag a part to move its joint: the thigh swings the hip, the shin or foot bends the knee, and the knee servo (or crank / servo pulley) turns the knee servo, with the knee solved through the drive. With an inboard knee servo, dragging the knee servo moves its mount around the hip axis instead. Joint limits and linkage toggle stop the drag. *Servo limits* (on by default) draws each servo's rotation limit as an arc about its shaft: hip at the hip axis (thigh direction), knee at the knee servo in the frame of the part it turns (crank, servo pulley, servo lever or gear, or the horn at the knee for direct drive), and roll about the roll axis for 3-DOF legs. Ticks mark the ends and the horn centre. The travel the leg needs is drawn just outside in green, and red where it runs past the limit. The legend gives each limit and the travel used. Right-drag orbits, left-drag on empty space pans, scroll zooms; the view cube snaps views.
- **Fusion 360 parameters…:** CSV (Name, Unit, Expression, Comment) and JSON using the Q1 §9 names (L_1, L_2, q_h_min…, servo_case_X/Y/Z, s_x, s_z, a, b, r, delta, alpha_min/max, pivot_pin_diameter, rod_offset, m_*, eta_*, SF_*…). Angles use the Q1 convention: q_h = −90° − θ2, q_k = −φ, delta = 90° + γ0. For the parallelogram, b and r are expressions (L_1, a).
- **Gait servo angles…** (top bar; also under Print Optimizer → Export → Robot leg drawings): inverse kinematics of one cycle of each gait (*Walking* crawl, *Running* trot, *Stand*, *Down*) for all four legs. The foot paths and leg phase leads are the gait simulator's (LF, RF, LH, RH; crawl LH → LF → RH → RF, trot diagonal pairs), and the TS solve matches the Rust engine sample for sample. For each step and leg: foot target → θ2, φ (knee-back IK) → knee servo angle α through the knee drive → command = joint angle − horn centre (the calibration sheet's centres) → pulse = centre µs + command · µs/°. *Right-side servos mirrored* (default on) flips the sign for servos mounted mirror-image. Pick the gaits and *Steps per cycle* (24 / 48 / 96 / 192), then save any of:
  - **Arduino / C header** `<title>-gait.h`: `GAIT_SERVOS`, a `GAIT_CH_<LEG>_<JOINT>` index per channel, and per gait `GAIT_<MODE>_STEPS`, `GAIT_<MODE>_DT_US`, `GAIT_<MODE>_US[steps][servos]` (pulse µs) and `GAIT_<MODE>_CDEG` (command, centi-degrees) in `PROGMEM`. Play back by writing row i every DT_US and wrapping at STEPS. It compiles as C99 and C++.
  - **CSV per gait**: time, phase, stance flags, each leg's foot x / z, θ2, φ, α, then every servo's command and pulse.
  - **JSON**: all gaits with channels, horn centres, calibration and the same rows.
  The dialog lists the cycle and step time of each gait and warns about steps where a foot is out of reach (clamped), the knee drive cannot reach the pose, a servo runs past its rotation limit, or a pulse is clamped. With the default leg, *Running* (stride ×1.4) clamps a few steps at the ends of the stride. 3-DOF legs get 12 channels with the roll servos held at their centre.

The servo library lives in [`src/data/servo-library.json`](src/data/servo-library.json). It includes MG996R (metal gear, metal wheel horn), MG995, DS3218, DS3225, TD-8130MG (30 kg, metal wheel), DS3235, STS3215, MG90S and SG90. Each entry stores ratings per voltage, travel, pulse range, mass, body, tabs, hole pitch, shaft offset, spline and horn. Use *Custom servo…* to enter your own measurements, then *Save library JSON…* to write a library file you can drop back into `src/data/`. Seller dimensions vary between batches, so measure tabs and hole pitch with calipers before printing a tight mount.

## Tests

```bash
cargo test --manifest-path src-tauri/Cargo.toml   # Print Optimizer commands on the ledge fixture
npm run test:leg     # Robot leg kinematics/torques vs the spec, servo library, optimizer, PDF/SVG sheets
npm run test:hirth   # Hirth coupling math, mesh topology and mating checks
npm run test:timelapse  # G-code parser, layers, frame planning, parking, generation + validation (uses docs/ sample if present)
npm run test:sample  # PCB G-code samples
```

---

# PCB CNC Simulator

Web-based **3D PCB CNC G-code simulator** for FlatCAM `.nc` files. Shows the expected final board (copper + FR4 after milling), not only toolpath lines.

![Sample board preview](./sample_screenshot.png)

Open **PCB CNC**, then **Load sample** (or it auto-loads `00000_gcode-test-F_Cu.gbr_iso_combined_cnc.nc`).

**Open .nc** replaces any previously loaded job and resets stock, simulation, measurements, and helper fields.

## Features

- V-bit / end-mill / drill tools with depth-dependent V-bit width  
  `effectiveDiameter = tipDiameter + 2 × depth × tan(angle / 2)`
- **FlatCAM Tool Dia helper** (side panel): V tip width ≠ FlatCAM Tool Dia (effective width at Cut Z)
- Height-field material removal (copper mask + cut depth)
- Final PCB, toolpaths, heatmap, and combined views
- Top orthographic view with **zoom %**; **100% = actual size** (CSS 96 dpi) for ruler checks
- On-plot **2 cm comparison ruler** plus PCB **width / height** dimension lines
- Playback, warnings, and distance measurement
- G-code parsing / simulation in a Web Worker

## FlatCAM Tool Dia vs V tip width

FlatCAM’s **Tool Dia** is the **effective cutting width at Cut Z**, used for isolation offsets. It is **not** the physical V-tip width and not the shank (e.g. 3.175 mm).

```
FlatCAM Tool Dia = V tip width + 2 × |Cut Z| × tan(angle / 2)
|Cut Z|          = (Tool Dia − tip) / (2 × tan(angle / 2))
Cut Z            = −|Cut Z|   (standard CNC)
```

### Rewrite G-code from Tool Dia

In the left **FlatCAM Tool Dia helper** → **Tool Dia → Cut Z**:

1. Enter desired Tool Dia, V tip width, and V angle  
2. See calculated **Cut Z (negative)**  
3. **Apply Cut Z & resimulate** — rewrites plunge Z + comments, then resims  
4. **Download updated .nc** — same rewrite, saves a file  

## Sample test

```bash
npm run test:sample
```

The bundled isolation sample comments `TOOL DIAMETER: 0.05 mm` with `Z_Cut: 0.0933 mm` → at 30° that implies tip ≈ **0 mm** and effective groove ≈ **0.050 mm**.
