# Dhorix Print Optimizer — agent working rules

These instructions apply throughout this repository.

## Rust conventions

- Follow [Google's Rust Style Guide](https://google.github.io/styleguide/rustguide.html),
  the public Rust style guide, and Rust API Guidelines. Apply Google rules marked
  for Chromium, Fuchsia, or another specific platform only in that environment.
  This project uses Cargo and the stable toolchain pinned in `rust-toolchain.toml`.
- Prefer small, cohesive modules with clear names and narrow visibility. Keep
  application code direct; introduce abstractions only when there is a concrete need.
- Use explicit imports, grouped by their source module. Qualify free functions
  through their module. Avoid glob imports except the guide's explicit exceptions
  (such as `use super::*` inside inline test modules).
- Run rustfmt; do not compress statements or suppress formatting to meet size limits.
- Prefer borrowing and slices over unnecessary allocation or cloning. Use `Arc`
  for actual shared ownership across workers or renderer callbacks, not by default.
- Use enums to express distinct states and operations; derive standard traits where
  appropriate. Keep units, coordinate frames, and geometry invariants explicit.
- Return contextual, typed errors from reusable libraries. Propagate recoverable
  errors with `Result` and `?`; avoid panics for malformed input. Match on optional
  values instead of check-then-unwrap. Use descriptive `expect` messages for proven
  invariants and test setup when touching that code.
- Keep `unsafe_code = "forbid"`, stable APIs, and the workspace Clippy checks.
  Do not hide warnings with broad lint allowances.
- Bound input sizes and worker resources. Keep expensive mesh, import, optimization,
  and export work off the UI thread. Preserve cancellation and stale-result checks.
- Document public contracts and non-obvious decisions. Test observable behavior,
  error paths, and engineering invariants rather than duplicating implementation.

## File size limit

- **Maximum: 800 physical lines per maintained text file**, including blank lines
  and comments. This includes Rust, shaders, tests, scripts, configuration, and docs.
- Split files by responsibility before reaching the limit. Keep documentation
  sections and tests intact; link documentation continuations from the original file.
- The only generated-text exemption is `Cargo.lock`, which Cargo owns. Unmodified
  upstream packages vendored under `third_party/<name>/` with a `VENDORED.md`
  provenance record (source, version, licence) are not maintained here and are
  exempt; the record itself is checked. Binary
  assets are not line-counted. Git-ignored build outputs, downloaded samples, and
  local run artifacts are outside the maintained-file set. Do not ignore authored
  files or add exemptions to evade the limit.
- Check with `python3 scripts/check_file_lengths.py`. It includes tracked files
  and non-ignored untracked files, so new files must comply before staging.

## Product and engineering constraints

- Continue from `docs/IMPLEMENTATION_STATUS.md` and the phased development roadmap.
  Distinguish implemented behavior from proposed features and unverified gates.
- Preserve the workflow in `docs/WORKFLOW.md`:
  **Model → Optimization → Inspection → Structural Analysis → Printer Parameters → Export**.
  Section Analysis is a separate, unnumbered toolbar tool available alongside every
  stage. Opening, closing or using it must not change the active workflow stage;
  keep its controls across stage changes. Open each workspace panel from the toolbar.
- Use labeled dropdowns for configuration choices where appropriate, reveal custom
  fields on demand and preserve custom input when switching choices. Keep frequent
  viewport actions and workflow navigation directly accessible; follow the UX
  guidance in `docs/WORKFLOW.md`.
- Preserve the ordered optimization stack and bottom history timeline across
  workflow stages. Each step consumes the preceding state; removals rebuild
  descendants atomically, and inspecting an earlier state must not truncate history.
  Step edits and reordering must preserve the last complete recipe on failure;
  protect unapplied drafts and retain the edited/moved step selection on success.
  Only expose implemented methods, with geometric proxies labeled as such. Reopen
  exported histories only after bounded replay verification against the matching
  source/project; never replace permissions or annotations from a history report.
- Use the supplied `logo.png` for application branding.
- The active printer workflow is manual parameter transfer. Do not launch Bambu
  Studio, Creality Print or another slicer without a new explicit user request.
  Prepare configurable settings lists for A1 mini/Bambu Studio and Ender-3 V3
  Plus/Creality Print, including PLA, PETG and custom materials. Distinguish
  user-entered baselines and unverified trials from measured optimization results.
- Preserve imported source bytes and geometry. Regional permissions, protected
  features, explicit units, and project validation must remain enforced.
- Preserve read compatibility with schema-1 projects. Schema 2 stores named face
  selections bound to ordered source geometry; reject stale references and keep
  these annotations separate from region permissions. Opening an old project must
  not rewrite it; upgraded data is saved only to a new project copy.
- Keep geometric proxies clearly labeled. Never report estimated print time,
  filament savings, structural strength, or physical validation without evidence
  from the corresponding slicer, solver, or measured test.
- Keep third-party sample files, caches, run outputs, build artifacts, and local
  project directories out of Git; preserve fixture provenance and licenses.
- Preserve existing user changes. Do not add remotes, publish, or perform destructive
  repository operations merely as part of an implementation change.

## Verification

Run the checks appropriate to the change; after Rust module or behavior changes:

```sh
python3 scripts/check_file_lengths.py
python3 -m unittest discover -s scripts -p 'test_*.py'
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo test --workspace --offline --locked
git diff --check
```

When the licensed real-world fixture cache is available, also run the opt-in
fixture tests with `cargo test --workspace --offline --locked -- --include-ignored`.
Use existing headless UI tests for interaction changes and a native screenshot
smoke check for rendering changes. Report what actually ran and any remaining gaps.
