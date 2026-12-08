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
  - *D — timing belt or cable:* servo on the hip axis. GT2 / HTD 3M / HTD 5M pulleys, or cable drums. Ratio i = R_knee / R_servo divides knee torque by i and multiplies servo travel by i. Checks tension against the allowable and gives the belt loop.

  The results panel and sheet 3 compare A–D on the same leg: knee torque, servo travel, swinging mass, hip inertia, swing speeds and pass/fail. *Use* applies that variant. B is synthesized with the knee servo at (−10, +10) mm when the current design is not already B.
- **Q1 calculations:** velocity ratios φ̇ = k_h·θ̇2 + k_a·α̇ for each pose and a near-singularity sweep. Joint torques τ = Jᵀ F mapped to the actuators: τ_m,h = τ_h + k_h·τ_k and τ_m,k = k_a·τ_k / η. Also gravity torque at the swing apex (the knee carries only the shin and foot), peak servo speed and τ·ω power over the swing, link bending σ = 6M / (w·h²), pin bearing p = F / (d·t), and battery runtime. Choose a 2-DOF leg (Q1, 8-DOF robot) or 3-DOF leg (with hip roll).
- **Inputs:** requirements (mass, stance legs, safety factor, heights, stride, step height, swing time, joint limits, μ window, maximum leg length, leg DOF), leg geometry and link masses, drive parameters, efficiencies η, link section and pins with allowables, battery, and servo placement (knee servo X/Z, drive plane offset, roll offset).
- **Checks:** reachability of every posture, drive assembly over the full range, transmission angle, servo travel, hip / knee / roll torque, swing gravity and speed, structure and pins against the selected servo and material. Torque uses the spec §7 method or the exact Jacobian / transmission method.
- **Optimize leg…:** a deterministic search (seeded sampling, then pattern search) over the variables you mark free. It keeps every check passing and minimises peak torque, transmission-angle error, knee travel or hip inertia.
- **Export drawings…:** vector PDF (all sheets), PNG or SVG on A3 or A4. Sheet 1 is a dimensioned side and front assembly with servo bodies, tabs and holes taken from the library, the workspace, range-of-motion arcs and ghost postures. Sheet 2 holds the parameters, postures (with k_a / k_h), checks, a μ-φ chart and the PWM calibration. Sheet 3 holds the A–D options table, the Q1 §12 decision criteria, a k_a / k_h chart, structure and swing / power tables.
- **3D model tab:** next to the sheets. Shows the leg, servos (with tabs), crank / rod / rocker, belt and pulleys or knee servo, at any key posture or with manual θ2 / φ sliders. Drag a part to move its joint: the thigh swings the hip, the shin or foot bends the knee, and the knee servo (or crank / servo pulley) turns the knee servo, with the knee solved through the drive. Joint limits and linkage toggle stop the drag. Right-drag orbits, left-drag on empty space pans, scroll zooms; the view cube snaps views.
- **Fusion 360 parameters…:** CSV (Name, Unit, Expression, Comment) and JSON using the Q1 §9 names (L_1, L_2, q_h_min…, servo_case_X/Y/Z, s_x, s_z, a, b, r, delta, alpha_min/max, pivot_pin_diameter, rod_offset, m_*, eta_*, SF_*…). Angles use the Q1 convention: q_h = −90° − θ2, q_k = −φ, delta = 90° + γ0. For the parallelogram, b and r are expressions (L_1, a).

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
