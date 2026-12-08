#!/usr/bin/env python3
"""Build Dhorix Print Optimizer as a macOS app bundle and optionally install it.

The bundle holds the desktop app (`dpo-desktop`, launched by Finder) plus the
`dpo-mcp` server and `dpo` CLI, so MCP clients can point at
`/Applications/Dhorix Print Optimizer.app/Contents/MacOS/dpo-mcp`. The app is
signed ad hoc for this Mac; it is not notarized for distribution.

    python3 scripts/package_macos.py            # build target/macos/<app>
    python3 scripts/package_macos.py --install  # also copy to /Applications

Installing never replaces an app with another bundle identifier, and replaces
an earlier copy of this app only with --replace.
"""

from __future__ import annotations

import argparse
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

APP_NAME = "Dhorix Print Optimizer"
BUNDLE_ID = "com.dhorix.print-optimizer"
EXECUTABLE = "dpo-desktop"
HELPERS = ("dpo-mcp", "dpo")
ICON_SIZES = (16, 32, 128, 256, 512)


def workspace_version(cargo_toml: str) -> str:
    """The `[workspace.package]` version from Cargo.toml text."""
    section = re.search(r"^\[workspace\.package\](.*?)(?=^\[|\Z)", cargo_toml, re.M | re.S)
    match = section and re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.M)
    if not match:
        raise ValueError("Cargo.toml has no [workspace.package] version")
    return match.group(1)


def info_plist(version: str) -> bytes:
    return plistlib.dumps(
        {
            "CFBundleName": APP_NAME,
            "CFBundleDisplayName": APP_NAME,
            "CFBundleIdentifier": BUNDLE_ID,
            "CFBundleExecutable": EXECUTABLE,
            "CFBundleIconFile": "AppIcon",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version,
            "CFBundleVersion": version,
            "CFBundleInfoDictionaryVersion": "6.0",
            "LSMinimumSystemVersion": "11.0",
            "LSApplicationCategoryType": "public.app-category.graphics-design",
            "NSHighResolutionCapable": True,
        }
    )


def assemble(bundle: Path, binaries: dict[str, Path], icon: Path | None, version: str) -> None:
    """Write a new bundle directory; `bundle` must not exist."""
    contents = bundle / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    (contents / "Info.plist").write_bytes(info_plist(version))
    for name, source in binaries.items():
        target = contents / "MacOS" / name
        shutil.copy2(source, target)
        target.chmod(0o755)
    if icon is not None:
        shutil.copy2(icon, contents / "Resources" / "AppIcon.icns")


def bundle_identifier(bundle: Path) -> str | None:
    try:
        with open(bundle / "Contents" / "Info.plist", "rb") as handle:
            return plistlib.load(handle).get("CFBundleIdentifier")
    except (OSError, plistlib.InvalidFileException):
        return None


def install(bundle: Path, destination: Path, replace: bool) -> Path:
    """Copy `bundle` into `destination`; returns the installed path."""
    target = destination / bundle.name
    if target.exists() or target.is_symlink():
        if bundle_identifier(target) != BUNDLE_ID:
            raise SystemExit(f"{target} exists and is not this app; nothing was changed")
        if not replace:
            raise SystemExit(f"{target} is already installed; pass --replace to update it")
        shutil.rmtree(target)
    shutil.copytree(bundle, target, symlinks=True)
    return target


def make_icon(png: Path, out: Path) -> Path:
    """AppIcon.icns from the supplied logo with macOS sips and iconutil."""
    iconset = out / "AppIcon.iconset"
    iconset.mkdir()
    for size in ICON_SIZES:
        for scale in (1, 2):
            pixels = size * scale
            name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
            subprocess.run(
                ["sips", "-z", str(pixels), str(pixels), str(png), "--out", str(iconset / name)],
                check=True,
                stdout=subprocess.DEVNULL,
            )
    icns = out / "AppIcon.icns"
    subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(icns)], check=True)
    return icns


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--install", action="store_true", help="copy the app to --destination")
    parser.add_argument("--destination", type=Path, default=Path("/Applications"))
    parser.add_argument("--replace", action="store_true", help="update an installed copy")
    parser.add_argument("--offline", action="store_true", help="build with cargo --offline")
    args = parser.parse_args()
    if sys.platform != "darwin":
        raise SystemExit("macOS app bundles are built on macOS")
    root = Path(__file__).resolve().parent.parent
    version = workspace_version((root / "Cargo.toml").read_text(encoding="utf-8"))
    build = ["cargo", "build", "--release", "--locked", "-p", "dpo-desktop", "-p", "dpo-mcp"]
    build += ["-p", "dpo-app"] + (["--offline"] if args.offline else [])
    subprocess.run(build, cwd=root, check=True)
    release = root / "target" / "release"
    binaries = {name: release / name for name in (EXECUTABLE, *HELPERS)}
    out_dir = root / "target" / "macos"
    out_dir.mkdir(parents=True, exist_ok=True)
    bundle = out_dir / f"{APP_NAME}.app"
    if bundle.exists():
        shutil.rmtree(bundle)  # a build output this script created
    with tempfile.TemporaryDirectory() as scratch:
        icon = make_icon(root / "logo.png", Path(scratch))
        assemble(bundle, binaries, icon, version)
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(bundle)], check=True)
    print(f"Built {bundle} (version {version}, ad-hoc signed)")
    if args.install:
        target = install(bundle, args.destination, args.replace)
        print(f"Installed {target}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
