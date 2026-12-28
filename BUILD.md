# Python build path policy

Native extensions built from the checkout or from an sdist must not contain
absolute paths to the build checkout, temporary directories, Cargo sources,
the Rust installation, or other build-machine locations. Keep path remapping
in the shared build code used by both the PEP 517 backend and the release wheel
builder. The virtual `/rustc/<commit>/` paths in the prebuilt Rust standard
library are allowed.

Before releasing a Python distribution, build the sdist, install it with an
ordinary `python -m pip install --no-cache-dir <sdist>` in a fresh virtual
environment, and run the following from the source checkout:

```sh
python tools/check_python.py --installed-native
python -I -m unittest discover -s bindings/python/tests -v
```

Run this check on macOS and Linux arm64, and check each release wheel with
`python tools/check_python.py <wheel>`. A build-path finding or a failed test
blocks release. Record the platforms, toolchain versions, and results.

The [sdist build paths workflow](.github/workflows/sdist.yml) runs the sdist
installation, native path check, and Python tests on macOS and Linux arm64
for pull requests and pushes to `main`. It can also be started manually.
