#!/usr/bin/env python3
"""Create the git-ignored `.venv-cad` that runs `.dhx` CadQuery part scripts.

The CadQuery source is vendored in `third_party/cadquery`; this installs only
its binary runtime (OpenCascade's `cadquery-ocp` and the other packages listed
in `scripts/cadquery_requirements.txt`) with uv, then checks that the vendored
package imports and builds a box.
"""

from pathlib import Path
import os
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
VENV = ROOT / ".venv-cad"
PYTHON_VERSION = "3.12"
CHECK = "import cadquery as cq; print(cq.Workplane().box(1, 2, 3).val().Volume())"


def venv_python(venv: Path) -> Path:
    return venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def main() -> int:
    uv = shutil.which("uv")
    if uv is None:
        print("uv is required: https://docs.astral.sh/uv/", file=sys.stderr)
        return 1
    python = venv_python(VENV)
    if not python.exists():
        subprocess.run([uv, "venv", str(VENV), "--python", PYTHON_VERSION], check=True)
    requirements = ROOT / "scripts" / "cadquery_requirements.txt"
    subprocess.run(
        [uv, "pip", "install", "--python", str(python), "-r", str(requirements)],
        check=True,
    )
    env = dict(os.environ, PYTHONPATH=str(ROOT / "third_party" / "cadquery"))
    result = subprocess.run(
        [str(python), "-c", CHECK], env=env, stdout=subprocess.PIPE, text=True
    )
    if result.returncode != 0 or abs(float(result.stdout.strip() or 0) - 6.0) > 1e-6:
        print("The vendored CadQuery did not build a test box.", file=sys.stderr)
        return 1
    print(f"CadQuery ready: {python}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
