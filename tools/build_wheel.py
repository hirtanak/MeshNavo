# SPDX-License-Identifier: MIT OR Apache-2.0
"""Build a release wheel with relative paths for local Rust sources."""
import json
import os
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

    runtime_sbom = manifest.parent / "sboms/meshnavo-rust-runtime.cyclonedx.json"
    runtime = json.loads(runtime_sbom.read_text(encoding="utf-8"))["metadata"]["component"]
    expected_commit = next(p["value"] for p in runtime["properties"]
                           if p["name"] == "meshnavo:rustc-commit")
    compiler = subprocess.check_output(["rustc", "-vV"], cwd=root, text=True).splitlines()
    if f"release: {runtime['version']}" not in compiler or f"commit-hash: {expected_commit}" not in compiler:
        raise SystemExit("Rust toolchain differs from the reviewed runtime SBOM")

    env = os.environ.copy()
    separator = "\x1f"
    flags = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = (flags.split(separator) if flags else []) if flags is not None else env.get("RUSTFLAGS", "").split()
    cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    rustup_home = Path(env.get("RUSTUP_HOME", Path.home() / ".rustup")).resolve()
    paths = {root: "meshnavo", cargo_home: "cargo", rustup_home: "rust-toolchain"}
    if "CARGO_TARGET_DIR" in env:
        paths[Path(env["CARGO_TARGET_DIR"]).resolve()] = "target"
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--manifest-path", str(manifest)],
        cwd=root,
    ))
    # A Cargo source replacement can place vendor crates outside the checkout and CARGO_HOME.
    for package in metadata["packages"]:
        if package["source"] is not None:
            paths[Path(package["manifest_path"]).parent.resolve()] = (
                f"dependencies/{package['name']}-{package['version']}"
            )
    # rustc applies the last matching rule. Put nested paths after their parents.
    for path, replacement in sorted(paths.items(), key=lambda entry: len(str(entry[0]))):
        for spelling in dict.fromkeys((str(path), path.as_posix())):
            flags.append(f"--remap-path-prefix={spelling}={replacement}")
    env["CARGO_ENCODED_RUSTFLAGS"] = separator.join(flags)
    command = [sys.executable, "-m", "maturin", "build", "--release", "--locked"]
    if not sdist:
        command.extend(("-m", str(manifest)))
    command.extend(("-i", sys.executable, *sys.argv[1:]))
    subprocess.run(command, cwd=root, env=env, check=True)


if __name__ == "__main__":
    main()
