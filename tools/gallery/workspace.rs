//! ネイティブの作業領域で比較する初期状態。
use densebench_core::layout::Split;

pub const FILES: [(&str, &str); 3] = [
    (
        "notes.md",
        "# Densebench Design System\n\n境界をドラッグして分割比率を調整する。\n見出しのドラッグで配置を変更する。",
    ),
    ("data.csv", "x,y\n1,4\n2,8\n3,16"),
    ("settings.json", r#"{"direction":"auto","theme":"dark"}"#),
];

pub fn initial() -> Split<3> {
    let mut s = Split::by_axis([2, 5, 3], [1, 3, 2]).unwrap();
    s.minima = [[132, 100], [230, 110], [170, 140]];
    s
}

pub fn details() -> Split<2> {
    let mut s = Split::weighted([3, 1]).unwrap();
    s.minima = [[138, 78], [112, 86]];
    s
}
