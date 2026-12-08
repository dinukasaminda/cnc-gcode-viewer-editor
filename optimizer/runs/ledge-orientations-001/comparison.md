# Orientation screening

Outcome: **ProxyTradeoffsFound**

Run: `bc3eec6fff11480dd582fae60538275b69cda1a09fc4fc5f2518c2983d2a1b2c`

This comparison uses geometric proxies only. Slicing and structural analysis have not run.

| Candidate | Baseline | Status | Proxy Pareto | Overhang proxy (mm²) | Height (mm) | Bed contact (mm²) |
|---|---|---|---|---:|---:|---:|
| candidate-13697d179cd5a0c728f8 | true | Screened | false | 200.000000 | 40.000000 | 100.000000 |
| candidate-e24b57bdc43a63435ff1 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-b748457d7f94d62cc8ac | false | Screened | false | 300.000000 | 30.000000 | 100.000000 |
| candidate-4401d4f0fc3937798d02 | false | Screened | false | 200.000000 | 40.000000 | 100.000000 |
| candidate-1de76441d64545953135 | false | Screened | false | 0.000000 | 30.000000 | 400.000000 |
| candidate-157ea003d98af59db0a8 | false | Screened | false | 0.000000 | 40.000000 | 300.000000 |
| candidate-3fd469ff965e864dfab1 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-71d966bb387aab626017 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-72b6b18faa19ad853a42 | false | Screened | false | 0.000000 | 40.000000 | 300.000000 |
| candidate-9211e720dcf1b6242b40 | false | Screened | false | 0.000000 | 30.000000 | 400.000000 |
| candidate-bd2c82443e0e1e7c473f | false | Screened | false | 0.000000 | 30.000000 | 400.000000 |
| candidate-81c0995d330690485765 | false | Screened | false | 300.000000 | 30.000000 | 100.000000 |
| candidate-d137143078d42a280ab3 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-3d129464c3cccd1b3af8 | false | Screened | false | 200.000000 | 40.000000 | 100.000000 |
| candidate-e670e215834d86b0f0c3 | false | Screened | false | 300.000000 | 30.000000 | 100.000000 |
| candidate-645e406a57beabd281ea | false | Screened | false | 0.000000 | 40.000000 | 300.000000 |
| candidate-3e2e9fa0b2ca16639a6e | false | Screened | false | 300.000000 | 30.000000 | 100.000000 |
| candidate-99932f9400cbc6c1fe97 | false | Screened | false | 0.000000 | 30.000000 | 400.000000 |
| candidate-b759681d696cc3eff4e2 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-5ea3c1bb1ba50d85c8e0 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-9bec5b310048769f00e3 | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-f711950836a61d4f17f6 | false | Screened | false | 200.000000 | 40.000000 | 100.000000 |
| candidate-b13977c14889b584168d | false | Screened | true | 0.000000 | 10.000000 | 600.000000 |
| candidate-bfd3e9151dc6a7223da1 | false | Screened | false | 0.000000 | 40.000000 | 300.000000 |

## Rejections

None.

## Scope and limitations

- Self-intersections, shell nesting and vertex manifoldness are not checked; this report does not certify printability.
- Geometry screening only: overhang area and height are not support grams, filament savings or print time. Slicing has not run.
- Whole-part placement changes the print coordinate frame; all regions remain unchanged in model coordinates. No local geometry or process settings were edited.
- Orientation changes may affect FDM strength and surface quality. Loads, anisotropy, adhesion, stability, bridges, occlusion and printer keep-outs are not evaluated.
- The Pareto front minimizes overhang-area proxy and build height; equal alternatives are retained. This is not a print recommendation.

Exported OBJ coordinates are millimetres in the print frame. Region masks remain in the original model frame in report.json; each candidate records the transform. Open an OBJ with explicit millimetre units and slice with a validated profile before making print decisions.
