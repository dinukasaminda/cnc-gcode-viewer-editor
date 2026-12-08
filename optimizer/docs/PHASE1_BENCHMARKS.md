# Phase 1 real-model verification — 03 November 2026

The three selected original STL bodies have been downloaded, hashed, imported, rendered, exported to OBJ and re-imported, and saved/reopened as `.dpo` directory projects. Source bytes remained unchanged. This is local geometry/import verification, not a sliced or physical benchmark.

## Exact sources and licenses

| ID | Original file | Source-page license observed | Cache location |
|---|---|---|---|
| BM-01 | `wall hook v1.stl` | [CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/) — Mathijs Van Wijk | `benchmarks/cache/bm01_wall_hook/source.stl` |
| BM-02 | `Remote_HolderV1.stl` | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) — Minitobi26 | `benchmarks/cache/bm02_remote_holder/source.stl` |
| BM-03 | `shelf_bracket.stl` | [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) — fuchsr | `benchmarks/cache/bm03_shelf_bracket/source.stl` |

Download pages: [hook](https://www.printables.com/model/936229-wall-hook/files), [remote holder](https://www.printables.com/model/506706-remote-holder-tablewall/files), [bracket](https://www.printables.com/model/49042-shelf-bracket/files). Only the listed STL bodies were selected: hook plugs, bracket G-code, slicer projects and CAD sources were not included. Browser-visible license sections were recorded on 2026-11-03 in `tests/fixtures/real_world/*/source_license.md`; these are observations of author claims, not independent ownership verification or commercial permission.

Exact SHA-256 values, byte counts, geometry baselines, provenance and unmeasured statuses are in [the fixture manifest](../tests/fixtures/real_world/manifest.json). All original/converted models and screenshots remain in ignored local folders. BM-01/BM-03 have noncommercial restrictions; this work does not authorize commercial bundling or redistribution. Ordinary CI validates the manifest but does not download those models.

The files supplied in `sample-files` were also checked: both `Remote_HolderV1 (1).stl` and `Remote_HolderV1 (2).stl` match BM-02 exactly; `shelf_bracket (1).stl` matches BM-03. They were left unchanged, and this local download folder is Git-ignored.

## Observed geometry

STL carries no units. Millimetres are an explicit benchmark assumption; physical dimensions and functional fit have not been independently verified.

| Model | Vertices / triangles | Dimensions assuming mm | Fits 180 × 180 × 180 after translation only |
|---|---:|---|---|
| Hook | 713 / 1,430 | 38.6104 × 47.5119 × 50 | Yes |
| Remote holder | 601 / 1,202 | 134 × 29.5 × 33 | Yes |
| Shelf bracket | 316 / 644 | 193.4000 × 29.2000 × 118 | **No** |

Each has one edge-connected component and zero reported boundary/non-manifold/winding-conflict edges, duplicate triangles or degenerate triangles. Self-intersections, shell nesting and vertex manifoldness remain unchecked. The bracket was not resized or reoriented. Its supplied orientation does not fit the 180 mm envelope; arbitrary-angle placement and physical mounting constraints have not been assessed.

All three roundtrips preserve indexed vertex coordinates and triangles through OBJ and project reopening. Tests compare analytic geometry summaries using relative/absolute `1e-8` tolerance, while untouched source bytes use exact hashes.

## Local timing and rendering evidence

Run: `benchmarks/results/phase1-2026-11-03/report.json` (ignored local artifact). Hardware: Apple M4 Pro, 24 GiB RAM, macOS 26.2 arm64; release binaries. CPU/RAM were read using `sysctl`. Browser and Codex were open; thermal state was not instrumented. Each source had one warmup and five measured runs with normal OS caching.

| Model | Median CLI process wall time | Range, five measured runs |
|---|---:|---:|
| Hook | 3.962 ms | 3.042–5.109 ms |
| Remote holder | 3.436 ms | 3.296–3.701 ms |
| Shelf bracket | 3.396 ms | 2.921–4.937 ms |

These small-file timings include process startup, import, diagnostics and JSON serialization. They are not viewport frame times, large-model performance results or evidence of speedup over another version. Raw samples, executable hashes, lockfile/manifest hashes and machine information are retained in the report.

The harness captured 12 native macOS GPU screenshots: solid, solid+edges, wireframe and normals for each model. All screenshot processes exited successfully and produced PNGs. The three solid+edges screenshots were visually reviewed: models and bounds are visible, with matching sidebar dimensions/counts. The other nine captures retain `visual_review: pending`; image existence is not visual approval. No automated OS mouse/keyboard interaction or hosted cross-platform rendering qualification is claimed.

## Reproduce locally

Download the exact listed files, respect their source terms, and place unmodified copies at the cache locations above. Keep original downloads elsewhere if desired. A hash mismatch fails verification; do not update the manifest merely to make a changed file pass.

```sh
cargo test --locked -p dpo-io --test real_world -- --include-ignored
cargo build --release --locked -p dpo-app -p dpo-desktop
python3 scripts/verify_phase1.py \
  --out benchmarks/results/phase1-local-new \
  --hardware-description 'YOUR CPU MODEL AND RAM' \
  --environment-notes 'YOUR THERMAL/WORKLOAD/CACHE NOTES' \
  --render
```

The report directory must be new. Omitting `--render` performs headless CLI checks only. The harness verifies hashes before invoking binaries, uses subprocess deadlines, checks expected geometry and the known bracket envelope failure, and rechecks original hashes afterwards. Source failures stop the preflight; per-fixture execution failures are recorded and cause a nonzero exit. Screenshot review remains an explicit separate step. The provenance test runs with the local Rust tests (GitHub CI no longer runs Rust checks); the asset-dependent Rust test is ignored unless explicitly requested and fails clearly if files are missing.

## Large-mesh qualification

Build the release desktop binary first, then run one headless qualification into a
new directory:

```sh
cargo build --release --locked -p dpo-desktop
python3 scripts/benchmark_large_mesh.py \
  --out runs/large-mesh-qualification \
  --hardware-description 'YOUR CPU MODEL AND RAM' \
  --environment-notes 'YOUR THERMAL/WORKLOAD NOTES'
```

The harness runs one child process (`dpo-desktop --benchmark-mesh`) over a
synthetic 250,000-triangle grid: import, inspection, scene, topology, 64 indexed
picks and scene/topology cancellation probes, with one warmup discarded. It
refuses debug builds and existing output, and records hashes, per-stage
median/min/max, cancellation request-to-join times and the child's peak RSS.

Local run, 2026-11-04, Apple M4 Pro, 24 GiB, macOS, release build, other apps
open: passed; medians import 28.3 ms, inspection 60.2 ms, scene 19.9 ms, topology
18.0 ms, 64 picks 0.21 ms; cancellation observed 5/5 with median 0.03 ms; peak
RSS 162 MiB. The report stays in the ignored `runs/` folder. GPU memory, frame
time and thermal state are not instrumented.

## Remaining gates

The subsequent [indexed picking check](DESKTOP_VIEWER.md#indexed-face-picking)
compares 64 queries on a synthetic 250,000-triangle grid against the former linear
path. Exact face IDs match; the indexed queries test at most 24 triangles each on
that fixture. Scene/index cancellation has deterministic checkpoint tests. These
are separate from the three real-source measurements above and do not qualify
peak memory, release-build latency distributions, or cancellation latency.

The mandatory three-body local import/render/source-preservation check now has evidence. Headless egui interaction and a generated 250,000-triangle display-boundary regression are now covered separately (see the desktop guide). Phase 1 still needs wider malformed-input fuzzing, GPU memory/frame-time and cross-platform large-mesh runs beyond the local [large-mesh qualification](#large-mesh-qualification), OS interaction/accessibility qualification and hosted platform checks. No slicing, real print time/material results, functional clearance measurement, physical load test or commercial-license clearance is implied. Phase 2 region tools must retain these source-preservation guarantees.
