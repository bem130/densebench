// Frozen comparison point for the benchmark only. Never bundled for production.
export function buttons(lo: number, hi: number, v: number) {
  return Number(lo < v) | (Number(v < hi) << 1);
}

/** Signed 32-bit unit steps. Called only with validated states. */
export function change(lo: number, hi: number, v: number, direction: number, target: number) {
  const next = direction === 0 ? target : v + direction;
  return next >= lo && next <= hi ? next : v;
}

export function position(lo: number, hi: number, v: number, log: boolean) {
  if (lo === hi) return 0;
  return log ? Math.log(v / lo) / Math.log(hi / lo) : (v - lo) / (hi - lo);
}

export function at(lo: number, hi: number, p: number, log: boolean) {
  if (p <= 0 || lo === hi) return lo;
  if (p >= 1) return hi;
  const n = log ? lo * Math.exp(p * Math.log(hi / lo)) : lo + p * (hi - lo);
  return Math.max(lo, Math.min(hi, Math.floor(n + 0.5)));
}
