# 作業領域と可変分割

親領域を任意の数のパネルに分割する。既定では各パネルの最小寸法を満たす方向に並べる。左右と上下の両方が成立する場合、または両方とも収まらない場合は長辺に沿って分割する。正方形では左右を優先する。分割を入れ子にすると、親領域ごとに方向と比率を指定できる。各環境の表示は[描画比較](tools/gallery/README.md)で確認できる。

## 使用例

| 環境 | 起動方法 | 構成 |
| --- | --- | --- |
| [Web](web/workspace.js) | 下記のローカル配信 | ファイル一覧、テキスト編集、内容と情報の二分割 |
| [egui](crates/egui/examples/workbench.rs) | `cargo run -p densebench-egui --example workbench` | テキスト編集、プレビュー、文書情報 |
| [GPUI](crates/gpui/examples/desk.rs) | `cargo run -p densebench-gpui --example desk` | ファイル選択、内容と情報の表示、入れ子の配置と方向変更 |
| [embedded-graphics](crates/embedded/README.md) | `cargo run -p densebench-embedded --example wvga` | 800 × 480 のメモリ内描画と計測 |
| [高解像度の分割描画](crates/embedded/examples/resolution.rs) | `cargo run -p densebench-embedded --example resolution` | 800 × 600、1280 × 720、1920 × 1080 の走査バッファ生成 |

```sh
rustup target add wasm32-unknown-unknown
npm ci --prefix web
npm run build --prefix web
python -m http.server 8000 --directory web
```

[Web の作業画面](http://localhost:8000/workspace.html)は編集内容をメモリ内に保持する。再読み込みで初期状態に戻る。見出しを別のパネルへドラッグすると配置を交換する。見出しの番号からも交換先を選択できる。境界をドラッグするか、境界にフォーカスを移して矢印キーで調整する。Shift 併用時は 1 単位ずつ移動する。ドラッグ中の Escape は操作を取り消す。最大化と復元では分割比率と編集内容を保持する。

## 組み込み方法

Web では親に幅と高さを与え、必要な内容を渡す。最小構成では各パネルに同じ比率を割り当てる。分割用のエントリーポイントは数値入力用のモジュールに依存しない。

```ts
import { mountSplit } from '@bem130/densebench/split';
import '@bem130/densebench/split.css';

const desk = mountSplit(host, [
  {title: '一覧', content: list, minimumWidth: 120},
  {title: '編集', content: editor, weight: 4, rowWeight: 3, minimumWidth: 300},
  {title: '詳細', content: inspector, weight: 2, minimumWidth: 160},
]);
desk.setDirection('rows');
desk.maximize(1);
desk.maximize();
```

`weight` は左右の分割に用いる重みである。上下の分割には `rowWeight` を用い、省略時は `weight` の初期値を引き継ぐ。`minimumWidth` と `minimumHeight` は内容ごとの最小寸法である。方向を変更しても境界の調整結果は方向ごとに保持する。

第 3 引数で `direction`、`gap`、`minimum` を指定できる。`headers`、`resize`、`reorder`、`maximize` で標準の操作部品を選択する。たとえば固定配置には `{ resize: false, reorder: false, maximize: false }` を用いる。独自の操作列からは `swap`、`resize`、`maximize`、`reset` を呼び出せる。動的に取り外す際は `dispose()` で監視を終了する。

Rust では [Split](crates/core/src/layout.rs) が比率、順序、最大化した内容の識別子を保持する。既定は `Split::<3>::default()`、比率指定は `Split::weighted([2, 5, 3])` である。方向別に指定する場合は `Split::by_axis([1, 4, 2], [1, 3, 2])` を用いる。`minima` には内容ごとに最小幅と最小高さを設定する。`required(true)` は左右、`required(false)` は上下に配置する場合の所要寸法を返す。

各パネルの内容を識別する `id` と現在の配置位置 `slot` を区別する。`swap` は位置を、`maximize` は内容の識別子を引数に取る。

- [egui](crates/egui/src/workspace.rs) の `split` は呼び出し側が状態を所有し、各領域に `Ui` を提供する。
- [GPUI](crates/gpui/src/workspace.rs) の `SplitView` は内容を生成するクロージャを受け取る。状態を保持する子は同じ `Entity` を再利用する。
- 両者とも標準見出しのボタンで最大化、復元、隣のパネルとの交換ができる。空の見出しを指定すると独自の操作部品を配置できる。見出しを同じ分割内の別のパネルへドラッグすると位置を交換する。領域外と境界上へのドロップは無効とする。
- 組み込み環境では `panels` が各パネルの原点と描画範囲を設定する。入力機器からの移動量は `Split::resize` に渡す。

### GPUI と egui の操作設定

既定では境界の移動、配置の交換、最大化を有効とする。GPUI は `SplitView::with_options`、egui は `split_with` の第 4 引数に `SplitOptions` を指定する。固定配置には `SplitOptions::FIXED` を使用する。これらの設定は標準部品で受け付ける操作に適用し、アプリケーションからの配置指定は維持する。

```rust
let options = SplitOptions {
    resize: true,
    reorder: false,
    maximize: true,
};
```

| フォーカス | キー | 操作 |
| --- | --- | --- |
| 見出し | 分割方向の矢印 | 隣のパネルと交換 |
| 見出し | Home、End | 先頭、末尾のパネルと交換 |
| 見出し | Enter、Escape | 最大化の切替、復元 |
| 境界 | 分割方向の矢印 | 8 単位移動。Shift 併用時は 1 単位移動 |
| 境界 | Home、End | 移動可能な範囲の両端へ移動 |
| ドラッグ中 | Escape | 操作の取消 |

見本では Tab と Shift+Tab でフォーカスを移動する。GPUI のアプリケーションでは [Desk](crates/gpui/examples/desk.rs) のようにウィンドウの `focus_next` と `focus_prev` を呼び出す。GPUI の配色は `SplitTheme::DARK` と `SplitTheme::LIGHT` を基準に、見出し、文字、境界、強調色を指定できる。egui は親の `Visuals` に従う。

### 表示言語とフォント

区画の見出しにはアプリケーションが指定した文字列を表示する。分割方向や最大化の操作名は、GPUI では `.with_labels(SplitLabels::JAPANESE)`、egui では `split_with_labels` の引数で指定する。独自の訳語を使用する場合は [SplitLabels](crates/core/src/layout.rs) の各項目に文字列を指定する。

Web と GPUI の見本は実行環境のフォントを使用する。egui の見本は eframe の `system_fonts` を有効にし、OS に導入した日本語フォントを利用する。OS を使用しない環境では、[ビットマップフォント](crates/embedded/fonts/README.md)から表示に必要な字形を選択して組み込める。

## 座標計算

各軸の長さは 0～65,535 単位である。原点と終端は符号付き 32 bit 整数に収まる範囲で指定する。境界幅を差し引いた長さを重みに比例して配分する。最小寸法を下回るパネルはその寸法に固定し、残りの長さをほかのパネルに再配分する。位置は親の原点を基準に累積比率から求める。隣接する位置の差を寸法とするため、個々の幅の丸めによる余りが生じない。

例えば、幅 1,060、境界幅 5、比率 1 ∶ 4 ∶ 2 の 3 分割では、幅は順に 150、600、300 となる。最初の境界を右へ 50 移動すると 200、550、300 となる。ドラッグ中は開始時の配置と開始点からの総移動量を使い、隣接する 2 領域だけを変更する。

最小寸法の合計が収まらない場合は、各パネルに 1 単位を確保できる範囲で境界幅を制限し、残りを最小寸法に比例して配分する。この間は境界を移動できない。パネル数より短い軸には寸法 0 の領域が生じる。

## 検証と性能の測定

[境界位置の計算](crates/core/src/projection.rs)に対し、両端の一致、範囲の保存、丸め後の順序の保存を Verus で検証する。入れ子の座標、分割幅の合計、隣接領域以外の位置の保存は [Rust のテスト](crates/core/tests/layout.rs)で検査する。

```sh
cargo run --release --example layout_cost -p densebench-core
cargo test --locked -p densebench-gpui --example desk
cargo test --locked -p densebench-gpui -p densebench-egui --lib --test workspace profile_split -- --nocapture --test-threads=1
verus --crate-type=lib --edition=2024 crates/core/src/projection.rs
npm ci --prefix tools/size
node tools/size/node_modules/playwright/cli.js install chromium
node tools/size/workspace.mjs
```

計測スクリプトはサーバーを使用せずに開ける見本を `tools/size/out/workspace.html` にも出力する。

Windows x86-64 のリリースビルドで、境界を 1 本移動し全領域を列挙した。10 万回の平均を 11 回測定した中央値は 2 分割で 258 ns、4 分割で 328 ns、16 分割で 1,323 ns、64 分割で 5,419 ns であった。描画とイベント配送は含めていない。

GPUI と egui では 3 分割の境界を 20 回移動した後、120 回の入力を計測した。Windows x86-64 のテストビルドにおける一例を示す。GPUI はテストウィンドウへのマウス移動イベントの配送、egui は入力を含む `Context::run_ui` を計測区間とした。固定配置では同じ位置列に入力を与える。GPUI は再描画を省略できる。いずれも GPU による画面提示を含まない。

| 計測区間 | 設定 | 中央値 | 95 パーセンタイル |
| --- | --- | ---: | ---: |
| GPUI | 可変 | 4.335 ms | 8.909 ms |
| GPUI | 固定 | 0.0139 ms | 0.0144 ms |
| egui | 可変 | 2.222 ms | 3.186 ms |
| egui | 固定 | 0.406 ms | 0.731 ms |

Web の見本では HTML、アプリとライブラリをまとめた JS、CSS の合計が 14,145 B、個別に Brotli 圧縮した合計が 5,912 B となった。分割用 Wasm は 1,857 B で JS に同梱する。Chromium で境界を 120 回移動した試行ではレイアウト計算が 120 回発生した。計測スクリプトはレイアウト、スタイル再計算、スクリプトの所要時間を出力し、CPU プロファイルを `tools/size/out/workspace.cpuprofile` に保存する。
