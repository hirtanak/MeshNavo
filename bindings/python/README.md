
# MeshNavo

MeshNavo generates meshes for lines, planar shells, and first-order
tetrahedral solids. The Python interface uses NumPy arrays for mesh data.

## Supported environments

The package requires Python 3.11 or later. Installation and tests have been
verified with CPython 3.11 through 3.14. The wheel platforms are macOS arm64
and Linux arm64 with glibc 2.28 or later.

On a system without a compatible wheel, installation from the source
distribution requires Rust, Cargo, and a native linker. Rust 1.100.1 was
used for validation. With default build isolation, pip installs the pinned
maturin build backend automatically.

See the [MeshNavo source repository](https://github.com/hirtanak/MeshNavo)
for the source code and build documentation.
