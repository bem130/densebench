'use strict';

// Both recordings share one time scale and one vertical scale per quantity.
const MotionPlot = (() => {
  function step(target) {
    const base = 10 ** Math.floor(Math.log10(target));
    return [1, 2, 5, 10].find(n => n * base >= target) * base;
  }

  function axis(min, max, count) {
    const gap = step((max - min || 1) / count);
    const first = Math.floor(min/gap), last = Math.ceil((max === min ? max+1 : max)/gap);
    return { low: first*gap, high: last*gap, gap,
      ticks: Array.from({length: last-first+1}, (_, i) => (first+i)*gap) };
  }

  const fmt = n => String(Number(n.toPrecision(4)));
  const plots = [['position','位置 (em)'], ['speed','速度 (em/s)'], ['delta','設定値の変化量']];
  function draw(svg, traces) {
    const { width, height } = svg.getBoundingClientRect();
    if (!width || !height) return;
    const em = parseFloat(getComputedStyle(svg).fontSize);
    const left = 4.2*em, right = width-1.6*em;
    const row = (height-2*em)/plots.length;
    const duration = Math.max(.1, ...traces.map(trace => trace.samples.at(-1).t));
    const time = axis(0, traces.length ? duration : 1, Math.max(2,Math.floor((right-left)/(4*em))));
    const x = t => left + (right-left)*t/time.high;
    const parts = [];
    function label(px, py, text, anchor = 'end', cls = '') {
      parts.push('<text class="'+cls+'" x="'+px+'" y="'+py+'" text-anchor="'+anchor+'">'+text+'</text>');
    }
    plots.forEach(([field, title], i) => {
      let min = 0, max = 0;
      for (const trace of traces) for (const point of trace.samples) {
        min = Math.min(min, point[field]);
        max = Math.max(max, point[field]);
      }
      const scale = axis(min, max, 3);
      const top = i*row + 2*em, bottom = (i+1)*row - .6*em;
      const y = v => bottom - (v-scale.low)*(bottom-top)/(scale.high-scale.low);
      label(0, top-em, title, 'start');
      for (const tick of time.ticks) {
        parts.push('<path class="grid" d="M'+x(tick)+' '+top+'V'+bottom+'"/>');
        if (i === plots.length-1) label(x(tick),bottom+1.25*em,fmt(tick),'middle');
      }
      for (const tick of scale.ticks) {
        parts.push('<path class="'+(tick ? 'grid' : 'zero')+'" d="M'+left+' '+y(tick)+'H'+right+'"/>');
        label(left-.45*em, y(tick)+.28*em, fmt(tick));
      }
      traces.forEach(({samples}, j) => {
        const cls = j ? 'previous' : 'current';
        const points = samples.map(s => x(s.t).toFixed(2)+','+y(s[field]).toFixed(2));
        parts.push('<polyline class="trace '+cls+'" points="'+points.join(' ')+'"/>');
        const last = samples.at(-1);
        parts.push('<circle class="'+cls+'" cx="'+x(last.t)+'" cy="'+y(last[field])+'" r="2.6" fill="currentColor"/>');
      });
    });
    label(right,height-.15*em,'経過時間 (s)');
    // Elements contain only fixed labels and numeric coordinates.
    svg.innerHTML = parts.join('');
  }
  return { axis, draw, fmt };
})();

if (typeof module !== 'undefined') module.exports = MotionPlot;
if (typeof document !== 'undefined') document.querySelectorAll('.db-relative').forEach(figure => {
  const pad = figure.querySelector('.db-drag');
  const svg = figure.querySelector('.db-motion svg');
  const labels = figure.querySelectorAll('.db-motion span');
  let saved = [], active, frame;
  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = null;
      const traces = active ? [active, ...saved.slice(0, 1)] : saved;
      MotionPlot.draw(svg, traces);
      labels.forEach((label, i) => {
        const trace = traces[i];
        let text = i ? '┅ 前回' : '━ 今回';
        if (trace) {
          const last = trace.samples.at(-1);
          text += (trace.adaptive ? '（自動）' : '（固定）') +
            MotionPlot.fmt(last.t)+' s　Δ '+MotionPlot.fmt(last.delta);
        }
        label.textContent = text;
      });
    });
  }
  pad.addEventListener('motionstart', e => {
    active = { adaptive: e.detail, samples: [{t:0,position:0,speed:0,delta:0}] };
    schedule();
  });
  pad.addEventListener('motionsample', e => {
    active.samples.push(e.detail);
    schedule();
  });
  pad.addEventListener('motionend', e => {
    if (!e.detail && active.samples.some(p => p.position !== 0)) saved = [active, ...saved.slice(0,1)];
    active = null;
    schedule();
  });
  figure.querySelector('[data-clear]').onclick = () => { saved = []; schedule(); };
  new ResizeObserver(schedule).observe(svg);
});
