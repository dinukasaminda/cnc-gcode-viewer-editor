# Dhorix Prints

Workshop tools for 3D printing, CNC and electronics. One codebase ships as a **web app** and as a **macOS desktop app** (Tauri).

The home page shows a card for each tool:

| Tool | Route |
|---|---|
| Hirth Coupling — indexed face-serrated joint: dimensions + 3D verification | `/tools/hirth-coupling` |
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

## Tests

```bash
npm run test:hirth   # Hirth coupling math, mesh topology and mating checks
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
