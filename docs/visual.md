# 視覚表現

内容の階層、操作の対象、現在の状態を識別できるように、文字や背景の明度、色相、書体を使い分ける。

## タイトルと見出しの強調

タイトル、見出し、本文中の重要な語句を周囲の本文から区別する。強調の方法は、対象の色が担う役割に応じて選ぶ。

- **識別色のある見出し**　区分や系列に対応する色を強調に用いる。たとえば、波形と同じ色の系列名は、本文と区別でき、波形との対応も示せる。
- **無彩色の見出し**　本文より背景との明度差を大きくする。ダークモードでは本文の `#eee` に対して `#fff` を、ライトモードでは本文の `#151515` に対して `#000` を用いる。

識別色と背景の明度が近い場合は、色相を保ちながら明度を調整し、必要に応じて文字の太さを変える。

## 配色の適用範囲

ダークモードを既定とし、利用者がライトモードにも切り替えられるようにする。基本背景色はダークモードで黒（`#000`）、ライトモードで白（`#fff`）とする。選択したモードは次回の起動時にも適用する。

操作部品と補助領域を無彩色の明度差で区別する。色相の差は操作対象、状態、系列の識別に用いる。配色の切替時には文字、罫線、目盛り、選択範囲、フォーカスの色を背景に合わせて変更する。系列の対応と線種は維持する。

描画に用いた色や文書で指定した用紙の色は、作品の一部である。UI の配色を変更しても、作品の色、パレットの登録色、書き出す画像には影響を与えない。

## 標準配色

| 用途 | ダーク | ライト | 適用範囲 |
| --- | --- | --- | --- |
| 基本背景 | <span class="db-swatch" style="--sample:#000"></span>`#000` | <span class="db-swatch" style="--sample:#fff"></span>`#fff` | 作業領域、本文、グラフ、表の本体、入力欄 |
| 補助領域 | <span class="db-swatch" style="--sample:#0b0b0b"></span>`#0b0b0b` | <span class="db-swatch" style="--sample:#f5f5f5"></span>`#f5f5f5` | エクスプローラー、表の見出し |
| 操作部品 | <span class="db-swatch" style="--sample:#212121"></span>`#212121` | <span class="db-swatch" style="--sample:#e8e8e8"></span>`#e8e8e8` | ボタン、選択欄 |
| ポインター通過時 | <span class="db-swatch" style="--sample:#393939"></span>`#393939` | <span class="db-swatch" style="--sample:#d6d6d6"></span>`#d6d6d6` | 操作可能な部品の強調 |
| 本文 | <span class="db-swatch" style="--sample:#eee"></span>`#eee` | <span class="db-swatch" style="--sample:#151515"></span>`#151515` | 本文、測定値、操作名 |
| 無彩色の強調 | <span class="db-swatch" style="--sample:#fff"></span>`#fff` | <span class="db-swatch" style="--sample:#000"></span>`#000` | 識別色を用いないタイトル、見出し、重要語句 |
| 補助情報 | <span class="db-swatch" style="--sample:#bbb"></span>`#bbb` | <span class="db-swatch" style="--sample:#505050"></span>`#505050` | 単位、注記、補足説明 |
| 参照先 | <span class="db-swatch" style="--sample:#9cdbff"></span>`#9cdbff` | <span class="db-swatch" style="--sample:#005980"></span>`#005980` | リンク、列見出し |
| 選択範囲 | <span class="db-swatch" style="--sample:#123345"></span>`#123345` | <span class="db-swatch" style="--sample:#cdeaff"></span>`#cdeaff` | 選択行、操作対象のパネル見出し |
| 有効な設定 | <span class="db-swatch" style="--sample:#045908"></span>`#045908` | <span class="db-swatch" style="--sample:#b1e8b5"></span>`#b1e8b5` | 設定がオンのときの切替ボタンの背景 |
| フォーカス | <span class="db-swatch" style="--sample:#ffa500"></span>`#ffa500` | <span class="db-swatch" style="--sample:#a64a00"></span>`#a64a00` | 次のキー入力を受ける部品の輪郭 |
| 細線 | <span class="db-swatch" style="--sample:#292929"></span>`#292929` | <span class="db-swatch" style="--sample:#ddd"></span>`#ddd` | 表の区切り、補助目盛り |
| 境界線 | <span class="db-swatch" style="--sample:#444"></span>`#444` | <span class="db-swatch" style="--sample:#bbb"></span>`#bbb` | 領域の境界 |
| 輪郭線 | <span class="db-swatch" style="--sample:#777"></span>`#777` | <span class="db-swatch" style="--sample:#707070"></span>`#707070` | 操作部品の輪郭 |

隣接する領域は整列と近接によって区別し、境界の明示が必要な箇所に罫線を加える。

## 状態と系列の識別

[選択とフォーカス](selection.md)は同時に別の箇所に存在し得る。選択を背景色と対象名で示し、フォーカスには独立した輪郭を使う。ポインターが離れた後も両者を識別できるようにする。

完了には緑系、保留や注意には黄から橙系の色を用い、状態名や記号を併記する。系列色はデータの同一性を示す。異常区間を示すときは系列色を維持し、帯や記号を加える。[グラフの比較](charts.md)では線種も使って系列を区別する。

## 書体と数値

標準書体は **Klee One** とし、本文には Regular、見出しや操作名には SemiBold を用いる。代替書体には游明朝など、対象言語の文字を表示できる書体を指定する。

測定値、コード、コミットのハッシュには Consolas などの等幅書体を用いる。数値を比較する列では符号、小数点、単位を揃える。更新中に桁数が変わっても隣接する部品が移動しない幅を確保する。

## 設定可能な範囲

利用環境や作業に応じて、配色、書体、文字サイズ、系列の線幅・点径を個別に調整できるようにする。明色や高コントラストの配色に変更しても、状態の意味と系列の対応を維持する。

変更後の表示を実際の内容で確認できるようにする。書体や文字サイズが変わった場合は[最小寸法](adaptive.md)を再計算し、表示領域が狭くなっても既定値に戻せるようにする。
