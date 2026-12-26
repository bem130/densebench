'use strict';

// All input paths share one transition and one description of the display.
const DensebenchControls = (() => {
  const min = 1, max = 6;
  const presets = { normal: { columns: 3, names: true }, compact: { columns: 6, names: false } };
  const initial = { ...presets.normal, selected: 0, draft: null };
  const valid = n => Number.isInteger(n) && min <= n && n <= max;

  function update(state, msg) {
    switch (msg.type) {
      case 'edit': return { ...state, draft: msg.value };
      case 'cancel': return { ...state, draft: null };
      case 'commit': return update(state, { type: 'set', value: Number(state.draft) });
      case 'step': return update(state, { type: 'set', value: state.columns + msg.delta });
      case 'set':
        return { ...state, columns: valid(msg.value) ? msg.value : state.columns, draft: null };
      case 'preset': return { ...state, ...presets[msg.name], draft: null };
      case 'names': return { ...state, names: msg.value };
      case 'select': return { ...state, selected: msg.index };
      default: throw Error('Unknown operation');
    }
  }

  function view({ columns, names, selected, draft }) {
    const preset = Object.keys(presets).find(key =>
      presets[key].columns === columns && presets[key].names === names) || 'custom';
    return {
      columns, names, selected, preset, input: draft ?? String(columns),
      canDecrease: columns > min, canIncrease: columns < max,
      invalid: draft !== null && !valid(Number(draft)),
    };
  }
  // Measure travel in em and elapsed time in ms. Only relative input uses gain.
  function movement(distance, elapsed, adaptive) {
    const speed = Math.abs(distance) * 1000 / Math.max(1, elapsed);
    const gain = adaptive ? 0.1 + 3.9 * Math.min(1, speed / 40) : 1;
    return distance * gain;
  }
  return { min, max, initial, update, view, movement };
})();

if (typeof module !== 'undefined') module.exports = DensebenchControls;
if (typeof document !== 'undefined') {
  document.querySelectorAll('.db-controls:not(.db-relative)').forEach(mountControls);
  document.querySelectorAll('.db-relative').forEach(mountRelative);
}

function mountControls(figure) {
  const { min, max, initial, update, view } = DensebenchControls;
  const preset = figure.querySelector('select');
  const range = figure.querySelector('input[type=range]');
  const number = figure.querySelector('input[type=number]');
  const names = figure.querySelector('input[type=checkbox]');
  const [left, right] = figure.querySelectorAll('[data-delta]');
  const items = figure.querySelector('.db-items');
  const choices = [...items.children];
  const caption = figure.querySelector('figcaption');
  for (const input of [range, number]) {
    input.min = min;
    input.max = max;
  }
  for (let n = min; n <= max; n++) {
    const tick = document.createElement('span');
    tick.textContent = n;
    figure.querySelector('.db-ticks').append(tick);
  }
  let state = initial;
  function render(next, prev = {}) {
    if (next.preset !== prev.preset) preset.value = next.preset;
    if (number.value !== next.input) number.value = next.input;
    if (next.invalid !== prev.invalid) number.setAttribute('aria-invalid', String(next.invalid));
    if (next.columns !== prev.columns) {
      range.value = next.columns;
      left.disabled = !next.canDecrease;
      right.disabled = !next.canIncrease;
      items.style.gridTemplateColumns = 'repeat(' + next.columns + ', minmax(0, 1fr))';
    }
    if (next.names !== prev.names) {
      names.checked = next.names;
      for (const button of choices) button.querySelector('span').hidden = !next.names;
    }
    if (next.selected !== prev.selected) {
      choices.forEach((button, index) => button.setAttribute('aria-pressed', String(index === next.selected)));
    }
    if (next.selected !== prev.selected || next.columns !== prev.columns || next.invalid !== prev.invalid) {
      caption.textContent = next.invalid ? '列数には 1～6 の整数を指定する。' :
        next.columns + ' 列　選択中の図形　' + choices[next.selected].getAttribute('aria-label');
    }
  }
  function dispatch(msg) {
    const prev = view(state);
    state = update(state, msg);
    render(view(state), prev);
  }
  preset.onchange = () => dispatch({ type: 'preset', name: preset.value });
  range.oninput = () => dispatch({ type: 'set', value: range.valueAsNumber });
  names.onchange = () => dispatch({ type: 'names', value: names.checked });
  number.oninput = () => dispatch({ type: 'edit', value: number.value });
  number.onblur = () => dispatch({ type: 'commit' });
  number.onkeydown = e => {
    if (e.isComposing) return;
    if (e.key === 'Escape' && state.draft !== null) {
      e.preventDefault();
      dispatch({ type: 'cancel' });
    }
    if (e.key === 'Enter') dispatch({ type: 'commit' });
  };
  for (const button of [left, right]) {
    button.onclick = () => {
      dispatch({ type: 'step', delta: Number(button.dataset.delta) });
      if (button.disabled) range.focus({ preventScroll: true });
    };
  }
  choices.forEach((button, index) => { button.onclick = () => dispatch({ type: 'select', index }); });
  figure.querySelector('.db-options button').onclick = () => dispatch({ type: 'preset', name: 'normal' });
  render(view(state));
  figure.hidden = false;
}

function mountRelative(figure) {
  const field = figure.querySelector('input[type=number]');
  const adaptive = figure.querySelector('input[type=checkbox]');
  const pad = figure.querySelector('.db-drag');
  const thumb = pad.querySelector('.db-thumb');
  let value = 0, drag = null;
  function set(next) {
    if (Number.isFinite(next)) value = next;
    field.value = value;
    pad.setAttribute('aria-valuenow', value);
  }
  field.onchange = () => set(field.valueAsNumber);
  field.onkeydown = e => {
    if (e.isComposing) return;
    if (e.key === 'Escape' && field.value !== String(value)) {
      e.preventDefault();
      field.value = value;
    }
    if (e.key === 'Enter') set(field.valueAsNumber);
  };
  figure.querySelector('[data-reset]').onclick = () => set(0);
  for (const button of figure.querySelectorAll('[data-delta]')) {
    button.onclick = () => set(value + Number(button.dataset.delta));
  }
  pad.onpointerdown = e => {
    if (drag || e.button !== 0) return;
    pad.focus({preventScroll:true});
    pad.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, time: e.timeStamp, origin: value,
      startX: e.clientX, startTime: e.timeStamp, width: pad.getBoundingClientRect().width,
      em: parseFloat(getComputedStyle(pad).fontSize), adaptive: adaptive.checked, delta: 0 };
    pad.dispatchEvent(new CustomEvent('motionstart',{ detail: drag.adaptive }));
  };
  function move(e) {
    if (!drag || drag.id !== e.pointerId) return;
    const distance = (e.clientX - drag.x) / drag.em;
    const elapsed = Math.max(1, e.timeStamp - drag.time);
    drag.delta += DensebenchControls.movement(distance, elapsed, drag.adaptive);
    drag.x = e.clientX;
    drag.time = e.timeStamp;
    set(drag.origin + Math.round(drag.delta * 1000) / 1000);
    const px = e.clientX - drag.startX;
    thumb.style.left = Math.max(0, Math.min(100, 50 + px * 100 / drag.width)) + '%';
    pad.dispatchEvent(new CustomEvent('motionsample',{ detail: {
      t: (e.timeStamp - drag.startTime) / 1000, position: px / drag.em,
      speed: distance * 1000 / elapsed, delta: value - drag.origin,
    }}));
  }
  function finish(cancel) {
    if (!drag) return;
    const { id, origin } = drag;
    drag = null;
    if (cancel) set(origin);
    thumb.style.left = '50%';
    pad.dispatchEvent(new CustomEvent('motionend',{ detail: cancel }));
    if (pad.hasPointerCapture(id)) pad.releasePointerCapture(id);
  }
  pad.onpointermove = move;
  pad.onpointerup = e => {
    if (drag?.id === e.pointerId) { move(e); finish(false); }
  };
  pad.onlostpointercapture = pad.onpointercancel = e => {
    if (drag?.id === e.pointerId) finish(true);
  };
  pad.onkeydown = e => {
    if (e.key === 'Escape' && drag) { e.preventDefault(); finish(true); }
    if (drag) return;
    const delta = { ArrowLeft: -1, ArrowRight: 1, ArrowDown: -1, ArrowUp: 1 }[e.key];
    if (delta) { e.preventDefault(); set(value + delta); }
  };
  figure.hidden = false;
}
