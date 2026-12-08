"""Tests for the macOS bundle layout and the install safety rules."""

import plistlib
import tempfile
import unittest
from pathlib import Path

import package_macos as package


class PackageMacosTests(unittest.TestCase):
    def test_version_comes_from_the_workspace_package(self):
        text = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.2.3"\nedition = "2021"\n'
        self.assertEqual(package.workspace_version(text), "1.2.3")
        with self.assertRaises(ValueError):
            package.workspace_version('[package]\nversion = "9.9.9"\n')

    def test_bundle_layout_and_info_plist(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binaries = {}
            for name in ("dpo-desktop", "dpo-mcp"):
                binaries[name] = root / name
                binaries[name].write_bytes(b"binary")
            bundle = root / "Test.app"
            package.assemble(bundle, binaries, None, "0.4.0")
            info = plistlib.loads((bundle / "Contents" / "Info.plist").read_bytes())
            self.assertEqual(info["CFBundleExecutable"], "dpo-desktop")
            self.assertEqual(info["CFBundleIdentifier"], package.BUNDLE_ID)
            self.assertEqual(info["CFBundleShortVersionString"], "0.4.0")
            executable = bundle / "Contents" / "MacOS" / "dpo-mcp"
            self.assertTrue(executable.stat().st_mode & 0o111)

    def test_install_never_replaces_other_apps_and_updates_only_on_request(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "build" / f"{package.APP_NAME}.app"
            package.assemble(source, {}, None, "1.0.0")
            apps = root / "Applications"
            apps.mkdir()
            installed = package.install(source, apps, replace=False)
            self.assertTrue((installed / "Contents" / "Info.plist").is_file())
            with self.assertRaises(SystemExit):
                package.install(source, apps, replace=False)
            package.install(source, apps, replace=True)
            other = root / "other" / f"{package.APP_NAME}.app"
            (other / "Contents").mkdir(parents=True)
            (other / "Contents" / "Info.plist").write_bytes(
                plistlib.dumps({"CFBundleIdentifier": "com.example.other"})
            )
            foreign = root / "foreign"
            foreign.mkdir()
            package.install(other, foreign, replace=False)
            with self.assertRaises(SystemExit):
                package.install(source, foreign, replace=True)
            info = plistlib.loads(
                (foreign / other.name / "Contents" / "Info.plist").read_bytes()
            )
            self.assertEqual(info["CFBundleIdentifier"], "com.example.other")


if __name__ == "__main__":
    unittest.main()
