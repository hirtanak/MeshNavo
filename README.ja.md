# MeshNavo

[English](README.md)

MeshNavo は線、平面シェル、一次四面体のメッシュを生成します。Rust ワークスペースには、対応する Gmsh MSH 形式の読み書き機能も含まれます。

このソースツリーは 0.5.1 です。次のインストールコマンドでは、PyPI で公開済みの 0.5.0 を指定します。

```sh
python -m pip install meshnavo==0.5.0
cargo test --locked --workspace --all-features
```

PyPI では macOS arm64 と manylinux 2.28 arm64 の wheel、および sdist を配布しています。ファイルは [PyPI のリリースページ](https://pypi.org/project/meshnavo/0.5.0/)で確認できます。

## ビルドとインストールの要件

- Rust ワークスペースは、Cargo を含む Rust 1.100.1 で動作を確認しました。対応する Rust の最小バージョンは未確認です。
- MeshNavo 0.5.0 には Python 3.11 以降が必要です。CPython 3.11〜3.14 でインストールと試験を確認しました。
- 対応する wheel のインストールには Rust ツールチェーンは不要です。pip でソース配布物（sdist）からビルドする場合は、Rust、Cargo、お使いの環境に対応するリンカーを導入してください。pip は標準のビルド分離を使うと、ビルドバックエンドとして指定された maturin 1.12.3 を導入します。

MeshNavo は [MIT License](LICENSE-MIT) または [Apache License 2.0](LICENSE-APACHE) の条件で利用できます。ソフトウェアは、各ライセンスの条件に従って現状のまま（AS IS）提供されます。Python 配布物の同梱物については[第三者通知](bindings/python/THIRD_PARTY.txt)を参照してください。
