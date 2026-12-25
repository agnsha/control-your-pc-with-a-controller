"""Builds the Windows program and puts it in a zip with its notes.

Usage, on Windows: python tools/package/make-zip.py OUTPUT_FOLDER
"""

import json
import pathlib
import subprocess
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]


def run(*command: str) -> bytes:
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout


def windows_lines(data: bytes) -> bytes:
    return data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "controller"], cwd=ROOT, check=True)
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--no-deps"))
    program = pathlib.Path(meta["target_directory"]) / "release" / "controller.exe"
    notes = {
        "READ ME FIRST.txt": (ROOT / "tools/package/read-me-first.txt").read_bytes(),
        "What the buttons do.txt": (ROOT / "apps/controller/src/buttons.txt").read_bytes(),
        # Fails, and so stops the zip, if a library's licence does not fit.
        "LICENCES.txt": run(sys.executable, "-I", "tools/package/licences.py"),
    }
    out = pathlib.Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    zip_path = out / "controller-app.zip"
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zipped:
        zipped.write(program, "Controller app/Controller app.exe")
        for name, data in notes.items():
            zipped.writestr(f"Controller app/{name}", windows_lines(data))
    print(f"{zip_path}: {zip_path.stat().st_size} bytes")


main()
