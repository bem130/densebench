# Densebench Design System

Densebench Design System (DBDS) は、描画、回路設計、テキスト編集、計測、分析などに用いる高密度な作業環境のための GUI デザインシステムである。主領域を広く確保し、操作部品を左端または上端に集約する。ダークモードを既定とし、ライトモードにも切り替えられる。

[設計書](https://bem130.github.io/densebench/) · [操作部品の見本](https://bem130.github.io/densebench/controls.html) · [分割と配置の見本](https://bem130.github.io/densebench/lab/) · [目次](docs/SUMMARY.md)

## 設計書

- [原則](docs/principles.md)で、作業の目的に照らして設計案を評価する。
- [機能の選定](docs/decisions.md)で、固定する条件と利用者が変更できる範囲を決める。
- [状態と操作](docs/state.md)で保持する値と再計算する値を区別し、[入力方法と操作の等価性](docs/input.md)でマウス、トラックパッド、キーボード、タッチに共通の動作を定める。
- [領域の配分](docs/space.md)と[分割と配置換え](docs/split.md)で画面構成を決め、[視覚表現](docs/visual.md)で配色と書体を確認する。
- [編集の確定・履歴・保存](docs/editing.md)を基に、[描画と盤面の編集](docs/canvas.md)や[テキスト編集](docs/text.md)で変更を確定する単位を決める。
- [階層とエクスプローラー](docs/workspace.md)と[グラフの比較](docs/charts.md)で、対象の探索や照合に必要な情報を選ぶ。
- [設計の検証](docs/review.md)で、画面の変化や操作の前後に維持すべき状態を確認する。

[操作見本](docs/examples.md)では、模擬信号を使って分割、配置換え、最大化、表示対象の変更、UI 倍率の調整を確認できる。[数値入力とスライダー](https://bem130.github.io/densebench/numeric.html#range)には、利用可能な幅に応じて目盛りを拡張または移動する操作例がある。

## ライブラリの試作

[描画比較](tools/gallery/README.md)では、Web、GPUI、egui、RGB111（8 色）、RGB332（256 色）の描画結果を 800 × 480 で比較できる。組み込み向けには、SPI LCD の RGB565（240 × 240、320 × 240）と VGA の 800 × 600、1280 × 720、1920 × 1080 の描画例も収録した。同じ解像度の画像を重ねて、画素の差や描画範囲を確認できる。

- [作業領域と可変分割](workspace.md)に Web、GPUI、egui の起動方法と分割規則を収録した。
- [組み込み向け描画](crates/embedded/README.md)では、波形の集約、embedded-graphics による描画、QEMU による命令数と余裕率の推定を扱う。
- [RP2350 用ファームウェア](firmware/rp2350/README.md)では、VGA の連続走査と [SPI LCD の部分転送](firmware/rp2350/lcd.md)を選択できる。ST7789 と ILI9341 の接続例、ビルド手順、実機での計測方法を示した。
- [数値入力](prototype.md)には整数スライダーの使用例、共通の状態更新に対する検証、配信量比較を収録した。

各パッケージは未公開である。

## 設計書のビルドと配信

Git、mdBook 0.5.4、Python 3、Node.js 22 以上を使用する。追加の Python パッケージや npm パッケージは不要である。

```sh
node --test
python tools/build.py
python -m http.server 8000 --directory book
```

[ローカルの設計書](http://localhost:8000/)を開く。執筆時は `mdbook serve` で変更を逐次確認できる。

`main` へのプッシュ時に GitHub Actions がテストとビルドを実行し、GitHub Pages に配信する。`tools/build.py` はビルド時のコミットを各ページに埋め込む。各章と操作見本には、ページごとのタイトル、説明、公開 URL を含む Open Graph メタデータを付与する。作業ツリーに変更がある場合、ローカル版には「編集中」と表示する。

## ライセンス

- ソースコード（HTML、CSS、JavaScript、ビルドスクリプト、テスト、設定を含む）には [MIT License](LICENSE-MIT) を適用する。
- 文書、図、その他の非コード部分には [CC BY 4.0](LICENSE-CC-BY-4.0) を適用する。著作者は bem130 である。
- 第三者の著作物には、それぞれの利用条件が適用される。組み込み向けの日本語字形は [k12x10](crates/embedded/fonts/README.md) に由来する。

標準書体 [Klee One](https://github.com/google/fonts/tree/main/ofl/kleeone) は Regular と SemiBold を WOFF2 形式で同梱する。書体には [SIL Open Font License 1.1](docs/lab/fonts/OFL.txt) が適用される。

設計思想を参考にして独自に GUI を実装する場合、Densebench Design System 独自のクレジット表記は不要である。
