# MeshNavo

[English](README.md)

MeshNavo は線、平面シェル、一次四面体のメッシュを生成します。Rust ワークスペースには、対応する Gmsh MSH 形式の読み書き機能も含まれます。

```sh
python -m pip install meshnavo==0.5.0
cargo test --locked --workspace --all-features
```

PyPI では macOS arm64 と manylinux 2.28 arm64 の wheel、および sdist を配布しています。ファイルは [PyPI のリリースページ](https://pypi.org/project/meshnavo/0.5.0/)で確認できます。

MeshNavo は [MIT License](LICENSE-MIT) または [Apache License 2.0](LICENSE-APACHE) の条件で利用できます。ソフトウェアは、各ライセンスの条件に従って現状のまま（AS IS）提供されます。Python 配布物の同梱物については[第三者通知](bindings/python/THIRD_PARTY.txt)を参照してください。
