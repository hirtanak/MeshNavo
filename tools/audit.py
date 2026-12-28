# SPDX-License-Identifier: MIT OR Apache-2.0
"""Offline preflight for MeshNavo's own files, including untracked files."""
import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXPRESSION = "MIT OR Apache-2.0"
APACHE_SHA = "074e6e32c86a4c0ef8b3ed25b721ca23aca83df277cd88106ef7177c354615ff"
MIT_SHA = "974b44e1c01f2679654858aa941d93437778a9901ddc2cc23f58bf9808a85050"


def check():
    for name, digest in [("LICENSE-APACHE", APACHE_SHA), ("LICENSE-MIT", MIT_SHA)]:
        path = ROOT / name
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            yield f"{name}: missing or changed, review baseline"
    raw = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT,
    )
    for item in sorted(set(raw.split(b"\0")) - {b""}):
        path = ROOT / item.decode()
        if path.is_symlink():
            yield f"{path}: review link"
            continue
        if not path.is_file() or path.name == ".gitkeep":
            continue
        if path.relative_to(ROOT).parts[0] not in {"src", "tests", "tools", "examples", "crates", "modules", "bindings", "compatibility", "cli", "integrations", ".github", "Cargo.toml", "deny.toml"}:
            continue
        if path.parent == ROOT / "bindings/python" and path.name in ("LICENSE-MIT", "LICENSE-APACHE", "THIRD_PARTY.txt", "RUST-COPYRIGHT.html"):
            # License files and third-party notices are checked by the wheel verifier.
            from check_python import verify
            verify(None)
            continue
        if path.name.endswith(".license"):
            continue
        sidecar = Path(str(path) + ".license")
        source = sidecar if sidecar.is_file() else path
        with source.open("rb") as stream:
            lines = stream.read(4096).decode(errors="replace").splitlines()[:10]
        tags = [line.split("SPDX-License-Identifier:", 1)[1].strip().removesuffix("*/").strip()
                for line in lines if "SPDX-License-Identifier:" in line]
        if tags != [EXPRESSION]:
            yield f"{path}: check SPDX identifier"


if __name__ == "__main__":
    issues = list(check())
    for issue in issues:
        print(issue)
    print(f"Preflight findings: {len(issues)}")
    if "--release" in sys.argv and "<copyright holders>" in (ROOT / "LICENSE-MIT").read_text():
        issues.append("HOLD: MIT copyright attribution pending")
        print(issues[-1])
    sys.exit(bool(issues))
