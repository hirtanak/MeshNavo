# MeshNavo

[日本語](README.ja.md)

MeshNavo generates line, planar shell, and first-order tetrahedral meshes. The Rust workspace also includes a reader and writer for supported Gmsh MSH formats.

This source tree is version 0.5.1. The PyPI install command below uses the published version 0.5.0.

```sh
python -m pip install meshnavo==0.5.0
cargo test --locked --workspace --all-features
```

PyPI provides macOS arm64 and manylinux 2.28 arm64 wheels and a source distribution. See the [PyPI release page](https://pypi.org/project/meshnavo/0.5.0/) for available files.

## Build and install requirements

- The Rust workspace was tested with Rust 1.100.1, including Cargo. The minimum supported Rust version has not been established.
- MeshNavo 0.5.0 requires Python 3.11 or later. Installation and tests were verified on CPython 3.11 through 3.14.
- Installing a compatible wheel does not require a Rust toolchain. If pip builds from the source distribution (sdist), install Rust and Cargo and a native linker for your platform. With default build isolation, pip installs the declared build backend, maturin 1.12.3.

MeshNavo is available under the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE). The software is provided AS IS under those terms. See the [third-party notices](bindings/python/THIRD_PARTY.txt) for Python distribution components.
