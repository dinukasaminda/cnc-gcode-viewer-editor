#!/usr/bin/env python3
"""Enforce AGENTS.md's physical-line limit for maintained repository text files."""

from pathlib import Path
import subprocess
import sys


MAX_LINES = 800
# Cargo generates this file. Do not exempt authored files to avoid splitting them.
GENERATED_FILES = {"Cargo.lock"}
# Unmodified upstream packages copied under third_party/<name>/ are not
# maintained here. Only a folder whose VENDORED.md records the provenance is
# exempt, and that record itself is still checked.
VENDOR_ROOT = "third_party"
VENDOR_RECORD = "VENDORED.md"


def is_vendored(root: Path, relative: Path) -> bool:
    parts = relative.parts
    return (
        len(parts) >= 3
        and parts[0] == VENDOR_ROOT
        and relative.name != VENDOR_RECORD
        and (root / VENDOR_ROOT / parts[1] / VENDOR_RECORD).is_file()
    )


def check_repository(root: Path) -> list[str]:
    """Return violations, including unreadable files; let Git errors fail the check."""
    result = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        cwd=root,
        check=True,
        stdout=subprocess.PIPE,
    )
    violations = []
    for name in sorted(set(result.stdout.split(b"\0")) - {b""}):
        relative = Path(name.decode("utf-8", errors="surrogateescape"))
        if relative.as_posix() in GENERATED_FILES or is_vendored(root, relative):
            continue
        path = root / relative
        # Git can still list files removed in the working tree. Do not follow
        # symlinks into unrelated directories or inspect submodule worktrees.
        if path.is_symlink() or not path.exists() or path.is_dir():
            continue
        try:
            content = path.read_bytes()
            if b"\0" in content:
                continue
            text = content.decode("utf-8")
        except UnicodeDecodeError:
            continue  # Binary asset, not an authored UTF-8 text file.
        except OSError as error:
            violations.append(f"{relative}: cannot read: {error}")
            continue
        # Count physical lines, including a final line without a newline. CRLF
        # counts once, just as LF does; Unicode separators are not source lines.
        count = text.count("\n") + int(bool(text) and not text.endswith("\n"))
        if count > MAX_LINES:
            violations.append(f"{relative}: {count} lines (maximum {MAX_LINES})")
    return violations


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    try:
        violations = check_repository(root)
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"Cannot audit repository file lengths: {error}", file=sys.stderr)
        return 1
    if violations:
        print("File length check failed:", file=sys.stderr)
        print("\n".join(violations), file=sys.stderr)
        return 1
    print(
        f"File lengths pass (maximum {MAX_LINES}; Cargo.lock and recorded "
        f"{VENDOR_ROOT}/ packages exempt)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
