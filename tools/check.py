# SPDX-License-Identifier: MIT OR Apache-2.0
"""Run the same development checks locally and in CI."""
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def run(*cmd, capture=False):
    print("+", *cmd, flush=True)
    return subprocess.run(cmd, cwd=ROOT, check=True, text=True,
                          stdout=subprocess.PIPE if capture else None).stdout


def check():
    run(sys.executable, "tools/audit.py")
    run("cargo", "fmt", "--all", "--", "--check")
    run("cargo", "clippy", "--workspace", "--all-targets", "--all-features",
        "--locked", "--", "-D", "warnings")
    run("cargo", "deny", "--locked", "check", "licenses", "bans", "sources")
    data = json.loads(run("cargo", "metadata", "--locked", "--all-features",
                          "--format-version", "1", capture=True))
    for package in data["packages"]:
        if package["id"] not in data["workspace_members"]:
            raise SystemExit("Unreviewed dependency: " + package["name"])
        if package["license"] != "MIT OR Apache-2.0" or package["publish"] != []:
            raise SystemExit("Check license/publish policy: " + package["name"])
    run("cargo", "test", "--locked", "--workspace", "--all-features", "--quiet")
    for feature in ("diagnostics", "msh", "mesh1d", "mesh2d", "mesh3d"):
        for enabled in (False, True, False, True):
            opts = ["-p", "meshnavo", "--locked", "--no-default-features"]
            if enabled:
                opts.extend(["--features", feature])
            tree = run("cargo", "tree", *opts, "--prefix", "none", capture=True)
            if (f"meshnavo-{feature} " in tree) != enabled:
                raise SystemExit("Unexpected optional dependency")
            run("cargo", "test", *opts, "--tests", "--quiet")
    run("cargo", "build", "--release", "--locked", "-p", "meshnavo")
    run("cargo", "bench", "--locked", "--bench", "context")
    run("cargo", "bench", "--locked", "--features", "msh", "--bench", "msh")
    run("cargo", "bench", "--locked", "--features", "mesh1d,mesh2d", "--bench", "generation")


if __name__ == "__main__":
    check()
