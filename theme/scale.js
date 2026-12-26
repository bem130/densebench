'use strict';

// Coordinates are decimal exponents relative to 100%. The resting range is ±1.
const DensebenchScale = (() => {
  const clamp = (x, min, max) => Math.max(min, Math.min(max, x));
  const percent = x => Number((100 * 10 ** x).toPrecision(5));
  const mode = (choice, em) => choice === 'auto' ? (em >= 40 ? 'expand' : 'pan') : choice;

  function interval(x, method, shift = 0) {
    if (method === 'expand') {
      return [clamp(Math.ceil(x) - 1, -3, -1), clamp(Math.floor(x) + 1, 1, 3)];
    }
    // While dragging, preserve the grab point. At rest, choose the smallest
    // shift that contains x. This also restores the ordinary interval.
    const middle = clamp(shift, Math.max(-2, x-1), Math.min(2, x+1));
    return [middle-1, middle+1];
  }

  // The ends of a narrow track scroll only while pressed. Returning towards
  // the middle consumes the extra travel without changing the value in a jump.
  function slide({ x, pos }, next, seconds) {
    const p = clamp(next, -1, 1);
    const extra = x - pos;
    const side = Math.sign(extra);
    // Unwind the pan over the outer half of the rail. Crossing the centre
    // cannot carry a shift from one end to the other, even in a single move.
    const inward = side * (p-pos) < 0 && side*pos > .5;
    const carry = inward ? extra * Math.max(0, (side*p-.5)/(side*pos-.5)) : extra;
    const travel = Math.abs(p) === 1 ? p * seconds : 0;
    return { x: clamp(p + carry + travel, -3, 3), pos: p };
  }
  return { clamp, percent, mode, interval, slide };
})();

if (typeof module !== 'undefined') module.exports = DensebenchScale;
if (typeof document !== 'undefined') document.querySelectorAll('.db-scale').forEach(mountScale);

function mountScale(figure) {
  const { clamp, percent, mode, interval, slide } = DensebenchScale;
  const input = figure.querySelector('input');
  const choice = figure.querySelector('select');
  const status = figure.querySelector('output');
  const rail = figure.querySelector('.db-rail');
  const track = rail.querySelector('.db-track');
  const thumb = rail.querySelector('.db-thumb');
  const ticks = Array.from({length: 7}, () => rail.appendChild(document.createElement('span')));
  let method, exact = 100, x = 0, drag, frame;
  figure.hidden = false;

  function paint() {
    const wide = method === 'expand';
    const [low, high] = interval(x, method, drag ? x - drag.pos : 0);
    const place = n => (50 + (wide ? n/3 : n-low-1)*50) + '%';
    track.style.left = place(low);
    track.style.width = (wide ? (high-low)*100/6 : 100) + '%';
    thumb.style.left = place(x);
    const count = wide ? high-low : 2;
    ticks.forEach((tick, i) => {
      tick.hidden = i > count;
      if (tick.hidden) return;
      const n = low + i;
      tick.style.left = place(n);
      tick.toggleAttribute('data-end', i === 0 || i === count);
      const text = percent(n) + '%';
      if (tick.textContent !== text) tick.textContent = text;
    });
    const label = (wide ? '拡張' : '移動') + '　' + percent(low) + '～' + percent(high) + '%';
    if (status.textContent !== label) status.textContent = label;
    rail.setAttribute('aria-valuenow',exact);
    rail.setAttribute('aria-valuetext',exact + '%');
    if (document.activeElement !== input) input.value = exact;
  }

  function set(number) {
    exact = clamp(number, .1, 100000);
    x = Math.log10(exact/100);
    paint();
  }
  function stop(cancel = false) {
    if (!drag) return;
    const { id, original } = drag;
    drag = null;
    cancelAnimationFrame(frame);
    if (rail.hasPointerCapture(id)) rail.releasePointerCapture(id);
    set(cancel ? original : exact);
  }
  function layout() {
    // Measure the available parent, never the constrained preview itself.
    const em = parseFloat(getComputedStyle(figure).fontSize);
    const next = mode(choice.value, figure.clientWidth/em);
    if (drag && (method !== next || drag.width !== rail.clientWidth)) stop();
    method = next;
    figure.dataset.method = method;
    paint();
  }
  function advance(clientX, seconds) {
    const rect = rail.getBoundingClientRect();
    if (!rect.width) return;
    const distance = clientX - drag.grab - rect.left - rect.width/2;
    const pos = Math.abs(distance) <= .5 ? 0 : distance * 2 / rect.width;
    if (method === 'expand') x = clamp(pos*3, -3, 3);
    else {
      const next = slide({ x, pos: drag.pos }, Math.abs(pos) > .98 ? Math.sign(pos) : pos, seconds);
      x = next.x;
      drag.pos = next.pos;
    }
    exact = percent(x);
    paint();
  }
  function scroll(now) {
    if (!drag) return;
    if (Math.abs(drag.pos) === 1 && Math.abs(x) < 3) {
      advance(drag.clientX, clamp(now-drag.time, 0, 50)/1000);
    }
    drag.time = now;
    frame = requestAnimationFrame(scroll);
  }
  rail.onpointerdown = e => {
    if (e.button || drag) return;
    rail.focus({preventScroll:true});
    const [low] = interval(x, method);
    const knob = thumb.getBoundingClientRect();
    const grab = e.target === thumb ? e.clientX - knob.left - knob.width/2 : 0;
    drag = { id:e.pointerId, original:exact, pos:x-low-1, clientX:e.clientX, time:performance.now(),
      grab, width:rail.clientWidth };
    rail.setPointerCapture(e.pointerId);
    if (e.target !== thumb) {
      // A click selects the graduation that was under the pointer.
      if (method === 'pan') {
        const rect = rail.getBoundingClientRect();
        drag.pos = clamp(2*(e.clientX-rect.left)/rect.width-1, -1, 1);
        x = low + 1 + drag.pos;
      }
      advance(e.clientX, 0);
    }
    if (method === 'pan') frame = requestAnimationFrame(scroll);
  };
  rail.onpointermove = e => {
    if (e.pointerId !== drag?.id || drag.clientX === e.clientX) return;
    drag.clientX = e.clientX;
    advance(e.clientX, 0);
  };
  rail.onpointerup = e => {
    if (e.pointerId !== drag?.id) return;
    if (drag.clientX !== e.clientX) advance(e.clientX, 0);
    stop();
  };
  rail.onpointercancel = rail.onlostpointercapture = e => { if (drag?.id === e.pointerId) stop(true); };
  rail.onkeydown = e => {
    if (e.key === 'Escape' && drag) { e.preventDefault(); return stop(true); }
    const next = {ArrowLeft:x-.01, ArrowDown:x-.01, ArrowRight:x+.01, ArrowUp:x+.01, Home:-3, End:3};
    if (Object.hasOwn(next, e.key) && !drag) {
      e.preventDefault();
      set(percent(next[e.key]));
    }
  };
  input.onkeydown = e => {
    if (e.isComposing) return;
    if (e.key === 'Escape' && input.value !== String(exact)) {
      e.preventDefault();
      input.value = exact;
    }
    if (e.key === 'Enter') { input.blur(); rail.focus({preventScroll:true}); }
  };
  input.onchange = () => {
    if (input.value && input.reportValidity()) set(input.valueAsNumber);
    input.value = exact;
  };
  figure.querySelector('button').onclick = () => set(100);
  choice.onchange = layout;
  layout();
  new ResizeObserver(layout).observe(figure);
}
