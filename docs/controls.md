# 操作部品の見本

[数値の指定方法](numeric.md)を、[固定範囲](#fixed)、[常用範囲からの拡張](#wide)、[相対移動](#relative)の順に比較する。各見本ではキーボードからも値を指定できる。

見本の操作中は、章移動や検索のショートカットを停止する。Esc で[本文の操作](input.md#scope)に戻る。ドラッグ中や入力途中の場合は、最初の Esc で変更を取り消す。Tab と Shift+Tab でも見本の外へ移動できる。

<a id="fixed"></a>

## 固定範囲と離散値

図形の一覧では、列数を 1～6 の整数で指定し、名称の表示と非表示を切り替える。頻用する組合せは一度の選択で適用できる。

<figure class="db-figure db-controls" data-playground aria-label="一覧の表示設定" hidden>
<div class="db-options">
<label>構成 <select data-preset><option value="normal">標準</option><option value="compact">コンパクト</option><option value="custom" disabled>カスタム</option></select></label>
<label><input type="checkbox" checked> 名称を表示</label>
<button type="button">初期化</button>
</div>
<div class="db-columns">
<label>列数 <input type="number" min="1" max="6" step="1" value="3" required></label>
<button type="button" data-delta="-1" aria-label="列数を減らす">◀</button>
<div class="db-steps">
<input type="range" min="1" max="6" step="1" value="3" aria-label="一覧の列数">
<div class="db-ticks" aria-hidden="true"></div>
</div>
<button type="button" data-delta="1" aria-label="列数を増やす">▶</button>
</div>
<div class="db-items" role="group" aria-label="図形の選択">
<button type="button" aria-label="円" aria-pressed="true">●<span>円</span></button>
<button type="button" aria-label="三角" aria-pressed="false">▲<span>三角</span></button>
<button type="button" aria-label="四角" aria-pressed="false">■<span>四角</span></button>
<button type="button" aria-label="星" aria-pressed="false">★<span>星</span></button>
<button type="button" aria-label="菱形" aria-pressed="false">◆<span>菱形</span></button>
<button type="button" aria-label="十字" aria-pressed="false">✚<span>十字</span></button>
</div>
<figcaption aria-live="polite"></figcaption>
</figure>

1. 「星」を選び、右ボタンで列数を 3 から 4 に変更する。星の位置が変わっても選択は維持される。
2. 「コンパクト」を選ぶ。列数は 6 になり、名称は非表示になる。上限に達したため、右ボタンは無効になる。
3. 「名称を表示」を有効にする。列数は 6 のまま、構成名が「カスタム」に変わる。
4. 数値欄に 3 を入力して確定する。設定が「標準」と一致し、構成名も「標準」に戻る。

「初期化」は表示設定だけを初期状態に戻す。図形の選択には影響しない。

### 操作部品の選定理由

| 対象 | 操作部品 | 対応する規則 |
| --- | --- | --- |
| 列数 | スライダー | [離散値の指定](numeric.md#steps)。短い縦線がつまみの停止位置を示す |
| 列数 | 数値入力欄 | [双方向の操作](numeric.md)。既知の値を直接指定できる |
| 列数 | 左右のボタン | [操作の等価性](input.md)。ドラッグを使わず一段階ずつ調整できる |
| 名称の表示 | チェックボックス | [操作部品の選定](decisions.md#controls)。独立した設定の有効・無効を示す |
| 表示設定の組合せ | 選択欄 | [既定の構成と個別調整](decisions.md#presets)。現在の組合せから構成名を求める |
| 図形 | 図形を表示したボタン | [選択の維持](selection.md)。再配置後も同じ図形を選択する |

列数に中間値は存在しない。連続量を調整する場合の挙動は、[倍率の操作例](numeric.md#range)で確認できる。

### 操作経路と表示の整合性

列数の確定値を一つだけ保持する。スライダーと数値欄は値を指定し、左右のボタンは増減量を指定する。スライダーにフォーカスがあるときは左右の矢印キーでも変更できる。

たとえば 5 列から 6 列への変更は、どの操作経路でも同じ結果を生む。[状態の更新](state.md#semantics)で列数を 6 に確定すると、`view(state)` は数値欄の「6」、右端のつまみ、右ボタンの無効化、一覧の 6 列配置を同時に定める。左ボタンで 5 列に戻すと、右ボタンが再び有効になる。

数値欄の入力途中の文字列は確定値と区別する。空欄の間も一覧は直前の列数を保つ。Enter またはフォーカスの移動で有効な整数を確定し、Esc で入力を取り消す。

<a id="wide"></a>

## 常用範囲からの拡張と移動

初期状態では常用範囲の 10～1,000% を表示する。「自動」では操作欄の幅に応じて表示方式が切り替わる。同じ画面で両方式を比較するには「表示方式」を指定する。

{{#include lab/scale.md}}

1. 「拡張」でつまみを 10% の左へ動かす。既存の目盛りの位置を保ったまま左側に区間が加わる。つまみを離さずに中央へ戻すと、追加した区間が畳まれる。
2. 「移動」でつまみを左端に保つ。操作欄の長さが一定のまま表示区間が移動する。中央へ戻すと常用範囲に復帰する。
3. 数値欄で 0.5% を指定し、「自動」に戻して画面の幅を変更する。表示方式が切り替わっても 0.5% は維持される。

狭い画面で「拡張」を選ぶと目盛りの間隔が縮まり、重なる注記が省略される。「移動」では操作欄の幅に上限を設け、広い画面でも狭い領域での挙動を再現する。[広い値域の扱い](numeric.md#range)に選定条件を示す。

<a id="relative"></a>

## 相対移動と感度の調整

平面上の水平位置を調整する。左右の端は値の限界を表さない。ドラッグを終えてから別の位置で操作を開始すると、直前の値から調整を続けられる。

<figure class="db-figure db-controls db-relative" data-playground aria-label="相対移動" hidden>
<div class="db-options">
<label>水平位置 <input type="number" step="any" value="0" required></label>
<button type="button" data-reset>0 に戻す</button>
<label><input type="checkbox" checked> 速度に応じて感度を調整</label>
</div>
<div class="db-adjust">
<button type="button" data-delta="-1" aria-label="水平位置を 1 減らす">◀</button>
<div class="db-drag" tabindex="0" role="spinbutton" aria-label="水平位置" aria-valuenow="0"><div class="db-thumb"></div></div>
<button type="button" data-delta="1" aria-label="水平位置を 1 増やす">▶</button>
</div>
<div class="db-motion">
<div><span class="current">━ 今回</span><span class="previous">┅ 前回</span><button type="button" data-clear>記録を消去</button></div>
<svg role="img" aria-label="ドラッグの位置、速度、設定値の変化量と経過時間"></svg>
</div>
<figcaption>つまみを離すと中央に戻り、設定値は維持される。左右のボタンと矢印キーでは 1 ずつ増減する。ドラッグ中に Esc を押すと開始時の値に戻る。</figcaption>
</figure>

同じ距離を低速と高速でドラッグし、今回と前回の曲線を比較する。横軸は操作開始からの経過時間である。位置は開始点からの水平変位、速度はその時間当たりの変化、設定値は開始時の値との差を示す。距離の単位には操作欄の文字サイズ（em）を用いる。

感度の自動調整を解除し、同じ操作を繰り返す。感度を固定すると、移動速度によらず同じ変位に対して同じ変化量が得られる。
