# SPDX-License-Identifier: MIT OR Apache-2.0
"""Verify the reviewed Python build graph and installed-wheel contract."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BIND = ROOT / "bindings/python"
SBOM = BIND / "sboms/meshnavo-python.cyclonedx.json"
RUNTIME_SBOM = BIND / "sboms/meshnavo-rust-runtime.cyclonedx.json"
BUNDLED_REVIEW = {
    BIND / "THIRD_PARTY.txt": "5584565b1223ff8bbc66eee494863290d85fbe8591459b9d79a84b98e3b96e0d",
    BIND / "RUST-COPYRIGHT.html": "626556344c12679d7cab2c1aa2ce80de01937b62c2c88c62f0650a469be18799",
    RUNTIME_SBOM: "7f263a0ee029b205c999253d0b4573299ab3f47c91411f7634052386ecbcb18e",
}


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def verify_public_paths(value):
    if isinstance(value, dict):
        for child in value.values():
            verify_public_paths(child)
    elif isinstance(value, list):
        for child in value:
            verify_public_paths(child)
    elif isinstance(value, str):
        require(
            not re.search(r"\bfile:|^(?:[A-Za-z]:[/\\]|[/\\])", value, re.IGNORECASE),
            "SBOM contains a local path",
        )


def verify_sbom(data, packages):
    verify_public_paths(data)
    components = data["components"]
    root = data["metadata"]["component"]
    actual = {(p["name"], p["version"]): p for p in [root, *components]}
    expected = {(p["name"], p["version"]): p for p in packages}
    require(len(actual) == len(components) + 1 and actual.keys() == expected.keys(),
            "Wheel SBOM components differ from Cargo.lock")
    refs = {p["name"]: p["bom-ref"] for p in actual.values()}
    require(len(refs) == len(actual) and len(set(refs.values())) == len(actual),
            "Ambiguous Cargo package in SBOM")
    for key, package in expected.items():
        if "checksum" in package:
            hashes = actual[key].get("hashes", [])
            require(any(h["alg"] == "SHA-256" and h["content"] == package["checksum"]
                        for h in hashes), "SBOM checksum differs for " + package["name"])
    graph = data["dependencies"]
    edges = {row["ref"]: set(row.get("dependsOn", [])) for row in graph}
    expected_edges = {
        refs[p["name"]]: {refs[name.split()[0]] for name in p.get("dependencies", [])}
        for p in packages
    }
    require(len(graph) == len(edges) and edges == expected_edges,
            "Wheel SBOM dependency graph differs from Cargo.lock")


def verify_native_binary(native, name):
    # Search native string data, including UTF-16 paths emitted on Windows.
    # /rustc/<commit>/ is a virtual prefix in the prebuilt standard library.
    absolute = re.compile(
        rb"(?i)(?:\b[A-Z]:[/\\]|\\\\[A-Za-z0-9_.-]+\\[A-Za-z0-9_.$-]+\\|"
        rb"(?:^|[^A-Za-z0-9_./\\-])/(?:Users|home|private|tmp|var|root|workspace|opt|build|mnt|Volumes)/)"
    )
    wide = re.findall(rb"(?:[ -~]\x00){6,}", native)
    require(not absolute.search(native) and not any(
        absolute.search(value[::2]) for value in wide
    ), "Native binary contains an absolute build path: " + str(name))


def verify_native_paths(archive):
    for name in archive.namelist():
        if name.endswith((".so", ".pyd", ".dylib", ".dll")):
            verify_native_binary(archive.read(name), name)


def verify(wheel, *, install=False):
    lock = tomllib.loads((BIND / "Cargo.lock").read_text(encoding="utf-8"))
    approved = json.loads((ROOT / "compliance/provenance/python-deps.json").read_text())
    actual = {p["name"] + "-" + p["version"]: p["checksum"]
              for p in lock["package"] if "source" in p}
    require(actual == approved, "Python dependency change requires review")
    for name in ("LICENSE-MIT", "LICENSE-APACHE"):
        require((ROOT / name).read_bytes() == (BIND / name).read_bytes(), name)
    text = (BIND / "THIRD_PARTY.txt").read_bytes()
    for path, digest in BUNDLED_REVIEW.items():
        require(hashlib.sha256(path.read_bytes()).hexdigest() == digest,
                "Review bundled third-party material: " + path.name)
    runtime_sbom = RUNTIME_SBOM.read_bytes()
    verify_public_paths(json.loads(runtime_sbom))
    for name in actual:
        require((name + "/LICENSE").encode() in text, "Missing notice " + name)
    checked_sbom = SBOM.read_bytes()
    verify_sbom(json.loads(checked_sbom), lock["package"])
    if not wheel:
        return
    with zipfile.ZipFile(wheel) as archive:
        verify_native_paths(archive)
        def member(suffix):
            hits = [n for n in archive.namelist() if n.endswith("/" + suffix)]
            require(len(hits) == 1, "Missing or ambiguous " + suffix)
            return archive.read(hits[0])

        for name in ("LICENSE-MIT", "LICENSE-APACHE", "THIRD_PARTY.txt", "RUST-COPYRIGHT.html"):
            require(member("licenses/" + name) == (BIND / name).read_bytes(), name)
        require(member("sboms/" + SBOM.name) == checked_sbom,
                "Wheel did not include the checked SBOM")
        require(member("sboms/" + RUNTIME_SBOM.name) == runtime_sbom,
                "Wheel did not include the checked Rust runtime SBOM")
        for name in archive.namelist():
            if ".dist-info/sboms/" in name and name.endswith(".json"):
                verify_public_paths(json.loads(archive.read(name)))
        print("Verified wheel", hashlib.sha256(Path(wheel).read_bytes()).hexdigest())
    if install:
        subprocess.run([sys.executable, "-m", "pip", "install", "--no-deps",
                        "--force-reinstall", str(wheel)], check=True)
    subprocess.run([sys.executable, "-I", "-m", "unittest", "discover",
                    "-s", "bindings/python/tests", "-v"], cwd=ROOT, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("wheel", nargs="?", type=Path)
    selection.add_argument("--install-from", type=Path, metavar="WHEEL_DIRECTORY",
                           help="verify and install the single wheel in the directory, then test it")
    selection.add_argument("--installed-native", action="store_true",
                           help="check the installed native module for build paths")
    args = parser.parse_args()
    if args.installed_native:
        from importlib.util import find_spec

        native = Path(find_spec("meshnavo._native").origin)
        verify_native_binary(native.read_bytes(), native)
        print("Verified installed native module has no absolute build paths")
    elif args.install_from is None:
        verify(args.wheel)
    else:
        wheels = list(args.install_from.glob("*.whl"))
        require(len(wheels) == 1, f"Expected one wheel, found {len(wheels)}")
        verify(wheels[0], install=True)
