# 日本語ビットマップフォント

## 出典と利用条件

`k12x10.bin` は、ぞろよし氏の [k12x10 フォント](https://z.apps.atjp.jp/k12x10/) のうち、[BDF 版](https://z.apps.atjp.jp/k12x10/k12x10bdf.tar.gz)の `k12x10.bdf` と `k6x10.bdf` から変換した日本語字形表である。配布元は再配布、形式変換、販売する製品への組み込みを認めている。字形には配布元の利用条件が適用される。ASCII の描画には embedded-graphics の `FONT_6X10` を使用する。

## 収録範囲と容量

全角は 12 × 10、半角は 6 × 10 ドットである。全角の和文、記号、半角カナなど 7,016 字を収録した。1 字につき Unicode 符号位置に 2 B、字形に 15 B を使用する。全体は 119,272 B、[計測画面と可変分割の共通字形表](../examples/wvga/labels.bin)は 68 字で 1,156 B である。

字形はフラッシュから直接参照する。収録外の文字は同じ幅の枠で表示する。縦書き、結合文字の合成、複数行の組版は対象外とする。

## 字形の選択

リポジトリ直下で実行する。通常のビルドでは同梱の字形表を用いる。サンプルの表示文言を変更した場合は、最初のコマンドで字形表を再生成する。

```sh
python -X utf8 tools/k12x10.py
python -X utf8 tools/k12x10.py --check
python -X utf8 tools/k12x10.py --text labels.txt --output labels.bin
python -X utf8 tools/k12x10.py --bdf k12x10bdf.tar.gz --check
```

`--text` には表示対象の文字を含む UTF-8 ファイルを指定する。収録外の文字がある場合は生成時に報告する。`--bdf` は配布元のアーカイブからの再現用であり、変換前に SHA-256 を照合する。

## 描画

生成した `labels.bin` を次のコードと同じディレクトリに配置する。全文字を使用する場合は `LABELS` を `densebench_embedded::font::JAPANESE` に置き換える。

```rust
use densebench_embedded::font::BitmapFont10;
use embedded_graphics::prelude::*;

const LABELS: BitmapFont10<'static> =
    BitmapFont10::from_bytes(include_bytes!("labels.bin")).unwrap();

fn title<D: DrawTarget>(screen: &mut D, ink: D::Color) -> Result<i32, D::Error> {
    LABELS.draw(screen, Point::new(4, 2), 160, "気圧 1012 hPa", ink)
}
```

戻り値は次の文字の左端の座標である。右端の指定値を超える文字は省略する。RGB111 と RGB332 の `text` は ASCII の字形キャッシュを再利用し、帯に含まれる行だけを描画する。
