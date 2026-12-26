# Densebench Design System

Densebench は、対象の操作と結果の観察・比較を同じ画面で行うための GUI デザインシステムである。高密度の操作部、伸縮する作業領域、利用者の指定を優先する自動調整を組み合わせる。

[設計書](https://bem130.github.io/densebench/) · [操作見本](https://bem130.github.io/densebench/lab/) · [目次](docs/SUMMARY.md)

## 設計書

- [原則](docs/principles.md)で、作業の目的に照らして設計案を評価する。
- [機能の選定](docs/decisions.md)で、固定する条件と利用者が変更できる範囲を決める。
- [状態と操作](docs/state.md)で保持する値と再計算する値を区別し、[入力方法と操作の等価性](docs/input.md)でマウス、トラックパッド、キーボード、タッチに共通の動作を定める。
- [領域の配分](docs/space.md)、[分割と配置換え](docs/split.md)、[グラフの比較](docs/charts.md)から、目的に対応する規則を参照する。
- [設計の検証](docs/review.md)で、画面の変化や操作の前後に維持すべき状態を確認する。

[操作見本](docs/examples.md)では、模擬信号を使って分割、配置換え、最大化、表示対象の変更、UI 倍率の調整を確認できる。[数値入力とスライダー](https://bem130.github.io/densebench/numeric.html#range)には、利用可能な幅に応じて目盛りを拡張または移動する操作例がある。

## ビルドと配信

Git、mdBook 0.5.4、Python 3、Node.js 22 以上を使用する。追加の Python パッケージや npm パッケージは不要である。

```sh
node --test
python tools/build.py
python -m http.server 8000 --directory book
```

[ローカルの設計書](http://localhost:8000/)を開く。執筆時は `mdbook serve` で変更を逐次確認できる。

`main` へのプッシュ時に GitHub Actions がテストとビルドを実行し、GitHub Pages に配信する。`tools/build.py` はビルド時のコミットを各ページに埋め込む。作業ツリーに変更がある場合、ローカル版には「編集中」と表示する。

## ライセンス

- ソースコード（HTML、CSS、JavaScript、ビルドスクリプト、テスト、設定を含む）には [MIT License](LICENSE-MIT) を適用する。
- 文書、図、その他の非コード部分には [CC BY 4.0](LICENSE-CC-BY-4.0) を適用する。著作者は bem130 である。
- 第三者の著作物には、それぞれのライセンスが適用される。

標準書体 [Klee One](https://github.com/google/fonts/tree/main/ofl/kleeone) は Regular と SemiBold を WOFF2 形式で同梱する。書体には [SIL Open Font License 1.1](docs/lab/fonts/OFL.txt) が適用される。

設計思想を参考にして独自に GUI を実装する場合、Densebench Design System 独自のクレジット表記は不要である。
