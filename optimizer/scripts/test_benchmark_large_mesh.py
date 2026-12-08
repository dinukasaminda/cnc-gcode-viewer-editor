import copy
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import benchmark_large_mesh as benchmark


class BenchmarkTests(unittest.TestCase):
    def report(self):
        sample = {name: 2.0 for name in ['import_ms', 'inspect_ms', 'scene_ms', 'topology_ms', 'pick_batch_ms']}
        sample.update(picks=64, pick_hits=64, connected_faces=200,
                      scene_cancel={'observed': True, 'request_to_join_ms': 1.0},
                      topology_cancel={'observed': False, 'request_to_join_ms': 3.0})
        return {'source_preserved': True, 'triangles': 200, 'samples': [sample, copy.deepcopy(sample)]}

    def test_summary_distinguishes_cancelled_probes_from_completion_races(self):
        report = self.report()
        report['samples'][1]['import_ms'] = 4.0
        summary = benchmark.summarize(report)
        self.assertEqual(summary['import_ms'], {'median': 3.0, 'min': 2.0, 'max': 4.0})
        self.assertEqual(summary['scene_cancel']['observed_samples'], 2)
        self.assertEqual(summary['topology_cancel']['completed_races'], 2)
        self.assertIsNone(summary['topology_cancel']['median_ms'])
        for field, value in [('pick_hits', 63), ('connected_faces', 199), ('import_ms', float('nan'))]:
            changed = self.report()
            changed['samples'][0][field] = value
            with self.assertRaises(ValueError):
                benchmark.summarize(changed)
        report['source_preserved'] = False
        with self.assertRaises(ValueError):
            benchmark.summarize(report)

    def test_memory_units_are_explicit_and_unsupported_platforms_remain_unmeasured(self):
        self.assertEqual(benchmark.peak_rss_bytes(1024, 'Darwin'), 1024)
        self.assertEqual(benchmark.peak_rss_bytes(1024, 'Linux'), 1048576)
        self.assertIsNone(benchmark.peak_rss_bytes(1024, 'Windows'))

    def test_process_timeout_is_recorded_as_failure_and_reports_cannot_be_overwritten(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / 'binary'
            binary.write_bytes(b'test binary identity')
            out = root / 'results'
            args = ['benchmark', '--binary', str(binary), '--out', str(out), '--triangles', '200',
                    '--hardware-description', 'test CPU', '--environment-notes', 'unit test']
            with mock.patch('sys.argv', args), mock.patch.object(benchmark, 'run_child', side_effect=subprocess.TimeoutExpired('benchmark', 1)):
                self.assertEqual(benchmark.main(), 1)
                report = (out / 'report.json').read_bytes()
                self.assertFalse(json.loads(report)['passed'])
                with self.assertRaises(FileExistsError):
                    benchmark.main()
                self.assertEqual((out / 'report.json').read_bytes(), report)


if __name__ == '__main__':
    unittest.main()
