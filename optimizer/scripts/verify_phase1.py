#!/usr/bin/env python3
"""Hash-pinned local fixture qualification; no downloads or original-file writes."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / 'tests/fixtures/real_world/manifest.json'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def invoke(command, timeout=60):
    started = time.perf_counter()
    result = subprocess.run([str(a) for a in command], cwd=ROOT, capture_output=True,
                            text=True, timeout=timeout, check=True)
    return result.stdout, (time.perf_counter() - started) * 1000


def check_geometry(report, fixture):
    if report['source']['sha256'] != fixture['sha256']:
        raise ValueError('CLI source hash mismatch')
    for key, expected in fixture['expected'].items():
        actual = report['geometry'][key]
        pairs = zip(actual, expected, strict=True) if isinstance(expected, list) else [(actual, expected)]
        for a, e in pairs:
            if isinstance(e, float):
                if not math.isclose(a, e, rel_tol=1e-8, abs_tol=1e-8):
                    raise ValueError(f'geometry mismatch: {key}: {a} != {e}')
            elif a != e:
                raise ValueError(f'geometry mismatch: {key}: {a} != {e}')
    if len(report['geometry']['components']) != fixture['expected_components']:
        raise ValueError('component count mismatch')
    if report['fits_after_translation_without_rotation'] != fixture['fits_after_translation_without_rotation']:
        raise ValueError('build-envelope result mismatch')
    if report['slicer_metrics'] is not None or report['structural_results'] is not None:
        raise ValueError('unexpected slicing/structural measurements')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bin-dir', type=Path, default=ROOT / 'target/release')
    parser.add_argument('--out', type=Path, required=True, help='New results directory')
    parser.add_argument('--render', action='store_true', help='Launch native viewers for all four display modes')
    parser.add_argument('--hardware-description', required=True, help='Recorded CPU model and RAM capacity')
    parser.add_argument('--environment-notes', required=True, help='Thermal state, competing workloads and caveats')
    args = parser.parse_args()
    suffix = '.exe' if sys.platform == 'win32' else ''
    cli = (args.bin_dir / ('dpo' + suffix)).resolve()
    viewer = (args.bin_dir / ('dpo-desktop' + suffix)).resolve()
    for binary in [cli] + ([viewer] if args.render else []):
        if not binary.is_file():
            parser.error(f'Build required binary first: {binary}')
    fixtures = json.loads(MANIFEST.read_text())['fixtures']
    # Fail before reserving output if assets are absent or not the pinned originals.
    for fixture in fixtures:
        path = ROOT / fixture['cache_path']
        if not path.is_file() or digest(path) != fixture['sha256']:
            parser.error(f'{fixture["id"]}: missing or changed source; see docs/PHASE1_BENCHMARKS.md')
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    result = {
        'schema_version': 1, 'started_at_utc': datetime.now(timezone.utc).isoformat(),
        'platform': platform.platform(), 'machine': platform.machine(),
        'processor': platform.processor(), 'python': platform.python_version(),
        'hardware_description': args.hardware_description,
        'environment_notes': args.environment_notes,
        'cli_sha256': digest(cli), 'viewer_sha256': digest(viewer) if args.render else None,
        'manifest_sha256': digest(MANIFEST), 'cargo_lock_sha256': digest(ROOT / 'Cargo.lock'),
        'timing_scope': 'CLI process wall time including startup, import, diagnostics and JSON serialization; not viewport frame time',
        'cache_policy': 'one warmup followed by five measured runs; OS caches not flushed',
        'thermal_state': 'not_instrumented', 'slicing': 'not_run', 'physical_validation': 'not_run',
        'fixtures': [],
    }
    for fixture in fixtures:
        path = ROOT / fixture['cache_path']
        entry = {'id': fixture['id'], 'status': 'failed', 'screenshots': []}
        try:
            command = [cli, 'inspect', path, '--units', fixture['input_units'], '--bed', '180,180,180', '--json']
            samples = []
            for index in range(6):
                stdout, elapsed = invoke(command)
                report = json.loads(stdout)
                check_geometry(report, fixture)
                if index:
                    samples.append(elapsed)
            (out / f'{fixture["id"]}-inspection.json').write_text(json.dumps(report, indent=2) + '\n')
            entry['inspection'] = report
            entry['timings_ms'] = samples
            entry['median_ms'] = statistics.median(samples)
            entry['min_ms'] = min(samples)
            entry['max_ms'] = max(samples)
            if args.render:
                for mode in ['solid', 'edges', 'wireframe', 'normals']:
                    image = out / f'{fixture["id"]}-{mode}.png'
                    invoke([viewer, path, '--units', fixture['input_units'], '--view', mode, '--screenshot', image], timeout=90)
                    if not image.is_file() or image.stat().st_size < 1000 or image.read_bytes()[:8] != b'\x89PNG\r\n\x1a\n':
                        raise ValueError(f'missing/invalid screenshot: {mode}')
                    entry['screenshots'].append({'path': image.name, 'sha256': digest(image), 'visual_review': 'pending'})
            entry['status'] = 'passed'
        except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
            entry['error'] = str(error)
            if isinstance(error, subprocess.CalledProcessError):
                entry['stderr'] = error.stderr
        finally:
            entry['source_unchanged'] = path.is_file() and digest(path) == fixture['sha256']
            if not entry['source_unchanged']:
                entry['status'] = 'failed'
            result['fixtures'].append(entry)
        print(f'{entry["id"]}: {entry["status"]}', flush=True)
    result['passed'] = all(f['status'] == 'passed' for f in result['fixtures'])
    (out / 'report.json').write_text(json.dumps(result, indent=2) + '\n')
    print(f'Report: {out / "report.json"}')
    return 0 if result['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
