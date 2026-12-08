#!/usr/bin/env python3
"""Run one headless desktop CPU qualification with provenance and process peak RSS."""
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


def digest(path):
    hasher = hashlib.sha256()
    with path.open('rb') as source:
        for block in iter(lambda: source.read(1024 * 1024), b''):
            hasher.update(block)
    return hasher.hexdigest()


def peak_rss_bytes(raw, system):
    """Darwin reports bytes; Linux reports KiB. Other systems remain unmeasured."""
    if system == 'Darwin':
        return int(raw)
    if system == 'Linux':
        return int(raw * 1024)
    return None


def run_child(command, timeout):
    """Runs the single benchmark child; tests replace this seam, not subprocess globally."""
    return subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=timeout, check=True)


def summarize(report):
    samples = report['samples']
    if not samples or not report['source_preserved']:
        raise ValueError('missing samples or changed source')
    stages = ['import_ms', 'inspect_ms', 'scene_ms', 'topology_ms', 'pick_batch_ms']
    summary = {}
    for sample in samples:
        if sample['connected_faces'] != report['triangles'] or sample['picks'] != 64 or sample['pick_hits'] != 64:
            raise ValueError('selection or picking invariant failed')
    for stage in stages:
        values = [sample[stage] for sample in samples]
        if any(not math.isfinite(value) or value < 0 for value in values):
            raise ValueError('invalid stage timing')
        summary[stage] = {'median': statistics.median(values), 'min': min(values), 'max': max(values)}
    for stage in ['scene_cancel', 'topology_cancel']:
        for sample in samples:
            probe = sample[stage]
            if not isinstance(probe['observed'], bool) or not math.isfinite(probe['request_to_join_ms']) or probe['request_to_join_ms'] < 0:
                raise ValueError('invalid cancellation probe')
        observed = [sample[stage]['request_to_join_ms'] for sample in samples if sample[stage]['observed']]
        summary[stage] = {
            'observed_samples': len(observed), 'completed_races': len(samples) - len(observed),
            'median_ms': statistics.median(observed) if observed else None,
            'max_ms': max(observed) if observed else None,
        }
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/dpo-desktop')
    parser.add_argument('--out', type=Path, required=True, help='New output directory')
    parser.add_argument('--triangles', type=int, default=250000)
    parser.add_argument('--repeats', type=int, default=5)
    parser.add_argument('--timeout-seconds', type=int, default=300)
    parser.add_argument('--hardware-description', required=True)
    parser.add_argument('--environment-notes', required=True)
    args = parser.parse_args()
    if args.triangles < 2 or args.triangles > 250000 or args.triangles % 2:
        parser.error('triangles must be even and between 2 and 250000')
    if not 1 <= args.repeats <= 10 or not 1 <= args.timeout_seconds <= 3600:
        parser.error('repeats must be 1–10 and timeout 1–3600 seconds')
    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error(f'Build the release desktop binary first: {binary}')
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    result = {
        'schema_version': 1, 'started_at_utc': datetime.now(timezone.utc).isoformat(),
        'platform': platform.platform(), 'machine': platform.machine(),
        'hardware_description': args.hardware_description, 'environment_notes': args.environment_notes,
        'binary_sha256': digest(binary), 'cargo_lock_sha256': digest(ROOT / 'Cargo.lock'),
        'harness_sha256': digest(Path(__file__).resolve()),
        'peak_rss_bytes': None,
        'memory_scope': 'Maximum resident set of the single benchmark child process including fixture generation, warmup, preparation and cancellation probes; not allocation totals or GPU memory',
        'timing_scope': 'In-process CPU stage samples, one warmup discarded; picking is a batch of 64 known face-centroid queries; caches not flushed',
        'thermal_state': 'not_instrumented', 'slicing': 'not_run', 'physical_validation': 'not_run',
        'passed': False,
    }
    started = time.perf_counter()
    try:
        # This harness starts exactly one child, so RUSAGE_CHILDREN is not a cumulative
        # high-water mark from unrelated commands. Build before starting the harness.
        process = run_child([
            str(binary), '--benchmark-mesh', str(out / 'samples.json'),
            '--benchmark-triangles', str(args.triangles), '--benchmark-repeats', str(args.repeats),
        ], args.timeout_seconds)
        (out / 'stderr.txt').write_text(process.stderr)
        report = json.loads((out / 'samples.json').read_text())
        if report['debug_assertions']:
            raise ValueError('qualification requires a release binary')
        if report['triangles'] != args.triangles or len(report['samples']) != args.repeats:
            raise ValueError('benchmark output does not match requested workload')
        result['summary'] = summarize(report)
        result['samples_sha256'] = digest(out / 'samples.json')
        result['passed'] = True
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        result['error'] = str(error)
        if isinstance(error, subprocess.CalledProcessError):
            (out / 'stderr.txt').write_text(error.stderr)
    finally:
        result['harness_wall_ms'] = (time.perf_counter() - started) * 1000
        try:
            import resource
            result['peak_rss_bytes'] = peak_rss_bytes(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, platform.system())
        except ImportError:
            pass
        (out / 'report.json').write_text(json.dumps(result, indent=2) + '\n')
    print(f'{"Passed" if result["passed"] else "Failed"}: {out / "report.json"}')
    return 0 if result['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
