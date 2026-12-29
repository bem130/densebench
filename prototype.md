# 整数スライダーの試作

Web、GPUI、egui の各実装は、値の確定、増減、目盛りと値の相互変換に同じ [Rust のコア](crates/core/src/lib.rs)を用いる。対象は両端を含む `i32` の区間であり、刻みは 1 である。パッケージは未公開である。

## 操作と状態

既定の構成は数値欄、減少ボタン、スライダー、増加ボタンである。使用頻度の低い設定には数値欄だけを配置できる。独自の操作部品を設計する場合は、状態更新と表示の導出だけを利用できる。

| 操作 | 確定値の規則 |
| --- | --- |
| 初期化 | 下限 ≤ 初期値 ≤ 上限を満たす。上下限が等しい区間も有効とする |
| 直接入力 | 区間内の整数を確定する。無効な入力では直前の確定値を保持する |
| 増減 | 上下限まで 1 ずつ移動する。端点から外側への操作では値を保持する |
| 位置の指定 | 位置を両端で制限し、逆変換後の最近接整数を選ぶ。中間値は大きい側を選ぶ |
| 目盛りの切替 | 確定値を維持し、つまみの位置を再計算する。対数目盛りは下限が正の場合に限る |

### Web

`web` でビルドした [操作例](web/example.html)は目盛りと配色を切り替えられる。次の例は数値欄とスライダーだけを配置する。第 5 引数を省略すると既定の構成となる。

```ts
import { create, mountSlider } from './dist/index.js';
import './slider.css';

const result = create({ min: 1, max: 100, value: 10, scale: 'log' });
if (result.ok) {
  const control = mountSlider(document.body, result.state, '倍率',
    state => console.log(state.value), ['value', 'rail']);
  control.dispatch({ type: 'step', delta: 1 });
}
```

`create` は値域、初期値、目盛りのエラーを区別する。`update` は確定状態と操作から次の状態を返し、`view` は段数、増減の可否、つまみの位置を導出する。DOM 更新と変更通知は `mountSlider` が担当する。動的に取り外す場合は `control.dispose()` を呼ぶ。

### Rust

```rust
use densebench_core::{Action, Control, Slider};

let slider = Slider::new(1, 100, 10).unwrap();
let control = Control::logarithmic(slider).unwrap();
let (next, patch) = slider.transition(Action::Increase);
assert_eq!(patch.apply(slider.view()), next.view());
assert_eq!(control.update(Action::Increase).slider(), next);
```

| 環境 | 既定の配置 | 個別の配置と状態管理 |
| --- | --- | --- |
| [egui](crates/egui/src/lib.rs) | `slider(ui, "倍率", &mut control)` | 親が状態を所有し、`part(ui, Part::Value, &mut control)` などで部品を配置する |
| [GPUI](crates/gpui/src/lib.rs) | `cx.new(\|cx\| SliderView::new(control, cx))` | `with_parts` で部品と順序を指定する。確定値の変更を `Changed` で通知する |

## 保証の範囲

共通処理は `no_std` で動作し、ヒープを使用しない。現在の単一操作に必要な時間と追加領域は値域の幅に対して一定である。Rust の型検査と所有権検査を適用し、共通処理では `unsafe` を禁止する。`Slider` のフィールドを非公開とし、構築時に `min ≤ value ≤ max` を検査する。

[離散値の操作](crates/core/src/discrete.rs)に対して Verus で次の性質を証明する。検証時と通常のビルド時で同じ実行関数を用いる。

- 有効な状態からの更新は上下限を保存し、確定値を区間内に保つ。
- 任意の許容整数に対し、直接指定 1 回、または現在値と目標値の差の絶対値に等しい回数の増減操作で到達できる。
- `transition` が返す差分を更新前の論理表示に適用した結果は、更新後の状態から全項目を再計算した結果に一致する。差分には変化した項目だけを含める。

論理表示は確定値、最小値からの段数、増減の可否から成る。到達性は操作列の存在に関する保証である。画素数が値の個数を下回る場合、ポインターだけで全値を指定することはできない。独自の配置で全値への到達を要する場合は、直接入力または単位刻みの増減手段を維持する。

Web では、位置を指定したときに `Scale::at_with` で整数に変換する。すべての整数の確定には `Slider::update` を、ボタンの有効状態の導出には `Slider::view` を用いる。DOM の更新は TypeScript が担当し、Rust の `Patch` を直接適用する対象には含めない。

浮動小数点演算、WebAssembly への変換、言語間の引数変換、イベント配送、描画結果は証明の対象外である。これらは境界値、目盛りの往復、ブラウザー操作、egui の描画テスト、GPUI のテスト用ウィンドウで別途検査する。

## Web の実装選択

試作には Rust から生成した WebAssembly を JavaScript に同梱する。TypeScript 単独版との差は画面全体で Brotli 圧縮後 348 B（20.1%）である。別ファイルで配信すると差は 261 B に縮小する。同梱により 87 B 増える一方、追加リクエストと配信先のパス設定を省略できる。

TypeScript で再実装する場合、増減、範囲判定、目盛りの相互変換、ボタン状態を別途保守する。Rust 側の証明をその実装に適用するには、両実装の等価性を示す必要がある。共有の利点は、仕様変更のたびに同じ規則を移植し、検証し直す作業を省ける点にある。代わりに WebAssembly のビルド、引数の型と範囲の検査、ブラウザー側の動作検証が必要となる。[比較用コード](tools/size/reference.ts)は配布物から除外する。

### 画面全体の配信量

比較対象は、幅を 1～100 の整数から選択する画面である。初期値は 50 とし、線形スライダー、数値欄、増減ボタン、キーボード操作、範囲外入力の拒否を含めた。各実装の[アプリケーションコード](tools/size/)をライブラリと一緒にバンドルした。

| 構成 | アプリ原稿 | 配信合計 | gzip | Brotli |
| --- | ---: | ---: | ---: | ---: |
| HTML 標準部品と専用処理 | 1,803 | 1,432 | 917 | 671 |
| DBDS・TypeScript 比較用 | 491 | 4,148 | 2,040 | 1,729 |
| DBDS・WASM 別配信 | 491 | 4,462 | 2,333 | 1,990 |
| **DBDS・WASM 同梱** | **491** | **4,634** | **2,445** | **2,077** |
| DBDS・数学関数を含む WASM 別配信 | 491 | 5,609 | 3,112 | 2,743 |
| DBDS・数学関数を含む WASM 同梱 | 491 | 6,167 | 3,375 | 2,937 |
| noUiSlider 15.8.1 | 1,852 | 33,658 | 11,697 | 10,369 |
| Radix Slider 1.7.2 と React・React DOM 19.3.1 | 1,987 | 260,961 | 82,662 | 71,406 |

単位は B。アプリ原稿は利用者が記述する HTML、JS または JSX、CSS の合計で、UTF-8、LF、圧縮前の値である。記述量の参考値であり、工数を表す指標にはならない。配信合計にはアプリの処理を含むため、原稿のサイズを再加算しない。

配信合計は HTML、最小化した JS と CSS、別配信時の WASM の合計である。各ファイルを個別に圧縮した。通信ヘッダーとキャッシュは含めていない。React を使用中のページへの追加量やライブラリ全体の機能差は評価していない。単一の固定用途では HTML 標準部品による専用実装が最小となった。

### WASM の最適化

Rust 1.99.0 のリリースビルドで LTO、単一のコード生成単位、シンボル除去を使用した。数学関数を含むモジュールは Binaryen 134 の最適化後で 1,672 B となった。ブラウザーの `Math.log`、`Math.exp`、`Math.floor` を使用し、数値だけを受け渡す構成では 648 B となる。未使用のエクスポートを除去し、`wasm-opt -Oz --converge` を適用すると 516 B となり、線形メモリも不要となった。Rust の最適化水準 `z`、`s`、`2`、`3` では最終サイズが一致した。

## 再現手順

検証時の環境は Windows、Rust 1.99.0、Verus 0.2026.11.02.8bf68ee、Node.js 24.14.1、esbuild 0.25.12 である。Verus には対応する Rust ツールチェーンを別途使用する。

```sh
rustup target add thumbv8m.main-none-eabihf wasm32-unknown-unknown
cargo check --locked -p densebench-core --target thumbv8m.main-none-eabihf
cargo test --locked --workspace
verus --crate-type=lib --edition=2024 crates/core/src/discrete.rs
npm ci --prefix web
npm test --prefix web
npm ci --prefix tools/size
npm run measure --prefix web
node tools/size/node_modules/playwright/cli.js install chromium
node tools/size/browser.mjs
```

計測結果は `tools/size/out/sizes.json` に出力する。Web の操作例は `python -m http.server 8000 --directory web` で配信し、[ローカルの見本](http://localhost:8000/example.html)で確認できる。
