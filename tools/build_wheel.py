# SPDX-License-Identifier: MIT OR Apache-2.0
"""Build a release wheel with relative paths for local Rust sources."""
import json
from pathlib import Path
import subprocess
import sys
import tomllib


def main():
    root = Path(__file__).resolve().parents[1]
    sdist = (root / "pyproject.toml").is_file()
    manifest = root / "bindings/python/Cargo.toml"
    if sdist:
        # maturin puts pyproject.toml at the root of the source distribution.
        project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))
        manifest = root / project["tool"]["maturin"]["manifest-path"]

    sys.path.insert(0, str(root if sdist else manifest.parent))
    from meshnavo_build import build_environment

    runtime_sbom = manifest.parent / "sboms/meshnavo-rust-runtime.cyclonedx.json"
    runtime = json.loads(runtime_sbom.read_text(encoding="utf-8"))["metadata"]["component"]
    expected_commit = next(p["value"] for p in runtime["properties"]
                           if p["name"] == "meshnavo:rustc-commit")
    compiler = subprocess.check_output(["rustc", "-vV"], cwd=root, text=True).splitlines()
    if f"release: {runtime['version']}" not in compiler or f"commit-hash: {expected_commit}" not in compiler:
        raise SystemExit("Rust toolchain differs from the reviewed runtime SBOM")

    env = build_environment(root, manifest)
    command = [sys.executable, "-m", "maturin", "build", "--release", "--locked"]
    if not sdist:
        command.extend(("-m", str(manifest)))
    command.extend(("-i", sys.executable, *sys.argv[1:]))
    subprocess.run(command, cwd=root, env=env, check=True)


if __name__ == "__main__":
    main()
