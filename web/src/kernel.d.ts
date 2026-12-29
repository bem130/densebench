/** 内部 ABI。引数の範囲と整数性は呼び出し側で検査する。 */
export function change(lo: number, hi: number, v: number, direction: -1 | 0 | 1, target: number): number;
export function buttons(lo: number, hi: number, v: number): number;
export function position(lo: number, hi: number, v: number, log: boolean): number;
export function at(lo: number, hi: number, p: number, log: boolean): number;
