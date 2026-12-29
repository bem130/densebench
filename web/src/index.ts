import { at, change, position, buttons } from './kernel.js';

export type Scale = 'linear' | 'log';
export type Config = Readonly<{ min: number; max: number; value: number; scale: Scale }>;
declare const valid: unique symbol;
export type State = Config & { readonly [valid]: true };
export type Action =
  | { type: 'set'; value: number }
  | { type: 'step'; delta: -1 | 1 }
  | { type: 'point'; fraction: number }
  | { type: 'scale'; scale: Scale };
export type Result = { ok: true; state: State } |
  { ok: false; error: 'range' | 'value' | 'scale' };

const integer = (n: number) => Number.isInteger(n) && n >= -2147483648 && n <= 2147483647;

/** 両端を含む整数範囲を検査する。対数目盛りには正の下限を要する。 */
export function create({ min, max, value, scale }: Config): Result {
  if (!integer(min) || !integer(max) || min > max) return { ok: false, error: 'range' };
  if (!integer(value) || value < min || value > max) return { ok: false, error: 'value' };
  if (scale !== 'linear' && !(scale === 'log' && min > 0)) return { ok: false, error: 'scale' };
  return { ok: true, state: Object.freeze({ min, max, value, scale }) as State };
}

/** 無効な操作と端点から外への移動は状態を変更しない。 */
export function update(s: State, action: Action): State {
  const { min, max, value, scale } = s;
  let next: number;
  switch (action.type) {
    case 'scale': {
      const result = create({ ...s, scale: action.scale });
      return result.ok && scale !== action.scale ? result.state : s;
    }
    case 'step':
      if (action.delta !== -1 && action.delta !== 1) return s;
      next = change(min, max, value, action.delta, 0);
      break;
    case 'set':
      if (!integer(action.value)) return s;
      next = change(min, max, value, 0, action.value);
      break;
    case 'point':
      if (!Number.isFinite(action.fraction)) return s;
      next = change(min, max, value, 0, at(min, max, action.fraction, scale === 'log'));
      break;
    default:
      action satisfies never;
      return s;
  }
  return next === value ? s : Object.freeze({ ...s, value: next });
}

export function view(s: State) {
  const flags = buttons(s.min, s.max, s.value);
  return {
    value: s.value, rank: s.value - s.min,
    decrease: !!(flags & 1), increase: !!(flags & 2),
    fraction: position(s.min, s.max, s.value, s.scale === 'log'),
  };
}

export type Part = 'value' | 'decrease' | 'rail' | 'increase';
/** 指定した順に部品を追加する。dispose はこのコントロールだけを除去する。 */
export function mountSlider(host: HTMLElement, initial: State, label: string,
  onChange: (s: State) => void = () => {},
  parts: readonly Part[] = ['value','decrease','rail','increase']) {
  parts = [...new Set(parts)];
  const root = document.createElement('div');
  root.className = 'dbds-slider';
  const field = document.createElement('input');
  field.type = 'number';
  field.min = String(initial.min);
  field.max = String(initial.max);
  field.step = '1';
  field.required = true;
  field.setAttribute('aria-label', label);
  const rail = document.createElement('input');
  rail.type = 'range';
  rail.min = '0';
  rail.max = '1';
  rail.step = 'any';
  rail.disabled = initial.min === initial.max;
  rail.setAttribute('aria-label', label);
  const button = (delta: -1 | 1) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = delta < 0 ? '◀' : '▶';
    b.setAttribute('aria-label', label + (delta < 0 ? 'を減らす' : 'を増やす'));
    b.onclick = () => {
      dispatch({ type: 'step', delta });
      if (b.disabled) (rail.isConnected ? rail : field).focus();
    };
    return b;
  };
  const left = button(-1), right = button(1);
  let state = initial;
  function paint() {
    const v = view(state);
    if (field.value !== String(v.value)) field.value = String(v.value);
    if (rail.valueAsNumber !== v.fraction) rail.valueAsNumber = v.fraction;
    rail.setAttribute('aria-valuetext', String(v.value));
    left.disabled = !v.decrease;
    right.disabled = !v.increase;
  }
  function dispatch(action: Action) {
    const previous = state;
    state = update(state, action);
    paint();
    if (state !== previous) onChange(state);
    return state;
  }
  field.onchange = () => dispatch({ type: 'set', value: field.valueAsNumber });
  field.onkeydown = e => {
    if (e.isComposing) return;
    if (e.key === 'Enter' || e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Enter') dispatch({ type: 'set', value: field.valueAsNumber });
      else paint();
    }
  };
  rail.oninput = () => dispatch({ type: 'point', fraction: rail.valueAsNumber });
  rail.onkeydown = e => {
    const key = e.key;
    if (!['ArrowLeft','ArrowRight','ArrowDown','ArrowUp','Home','End'].includes(key)) return;
    e.preventDefault();
    e.stopPropagation();
    if (key === 'Home' || key === 'End') dispatch({ type: 'set', value: key === 'Home' ? state.min : state.max });
    else dispatch({ type: 'step', delta: key === 'ArrowLeft' || key === 'ArrowDown' ? -1 : 1 });
  };
  const elements = { value: field, decrease: left, rail, increase: right };
  root.append(label);
  root.style.gridTemplateColumns = ['auto', ...parts.map(p =>
    p === 'rail' ? '1fr' : p === 'value' ? 'minmax(5em,8em)' : 'auto')].join(' ');
  for (const part of parts) root.append(elements[part]);
  host.append(root);
  paint();
  return { dispatch, state: () => state, root, elements, dispose: () => root.remove() };
}
