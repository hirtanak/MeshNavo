# SPDX-License-Identifier: MIT OR Apache-2.0
"""PEP 517 backend that removes local paths from compiled Rust code."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib

import maturin


def build_environment(root, manifest):
    env = os.environ.copy()
    separator = "\x1f"
    flags = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = (flags.split(separator) if flags else []) if flags is not None else env.get("RUSTFLAGS", "").split()
    cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    rustup_home = Path(env.get("RUSTUP_HOME", Path.home() / ".rustup")).resolve()
    paths = {Path(tempfile.gettempdir()).resolve(): "build-temp",
             root: "meshnavo", cargo_home: "cargo", rustup_home: "rust-toolchain"}
    if "CARGO_TARGET_DIR" in env:
        paths[Path(env["CARGO_TARGET_DIR"]).resolve()] = "target"
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--manifest-path", str(manifest)],
        cwd=root, env=env,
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
    return env


@contextmanager
def remapped_build():
    root = Path(__file__).resolve().parent
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))
    manifest = root / project["tool"]["maturin"].get("manifest-path", "Cargo.toml")
    key = "CARGO_ENCODED_RUSTFLAGS"
    previous = os.environ.get(key)
    # maturin moves pyproject.toml to the root when it creates an sdist.
    source_root = root.parents[1] if manifest.parent == root else root
    os.environ[key] = build_environment(source_root, manifest)[key]
    try:
        yield
    finally:
        if previous is None:
            os.environ.pop(key, None)
        else:
            os.environ[key] = previous


def build_wheel(wheel_directory, config_settings=None, metadata_directory=None):
    with remapped_build():
        return maturin.build_wheel(wheel_directory, config_settings, metadata_directory)


def build_editable(wheel_directory, config_settings=None, metadata_directory=None):
    with remapped_build():
        return maturin.build_editable(wheel_directory, config_settings, metadata_directory)


prepare_metadata_for_build_wheel = maturin.prepare_metadata_for_build_wheel
prepare_metadata_for_build_editable = maturin.prepare_metadata_for_build_editable
get_requires_for_build_editable = maturin.get_requires_for_build_editable
build_sdist = maturin.build_sdist
get_requires_for_build_wheel = maturin.get_requires_for_build_wheel
get_requires_for_build_sdist = maturin.get_requires_for_build_sdist
