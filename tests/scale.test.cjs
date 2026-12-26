const test = require('node:test');
const assert = require('node:assert/strict');
const { mode, interval, slide } = require('../theme/scale.js');
const { axis } = require('../theme/motion.js');

test('visible decades expand and collapse during a single drag in both directions', () => {
  const values = [0, -1, -2.3, -1.5, -.9, 1.1, 2.7, .8];
  assert.deepEqual(values.map(x => interval(x, 'expand')), [
    [-1,1], [-2,1], [-3,1], [-2,1], [-1,1], [-1,2], [-1,3], [-1,1],
  ]);
});

test('narrow slider pans at either end, tracks the pointer and returns to the original interval', () => {
  for (const side of [-1,1]) {
    let state = { x: 0, pos: 0 };
    for (let i = 0; i < 60; i++) state = slide(state, side, .05);
    assert.equal(state.x, 3*side);
    for (const p of [.94,.81,.74,.57,.44,.12,0]) {
      state = slide(state, p*side, .016);
      const { x, pos } = state;
      const [start,end] = interval(x, 'pan', x-pos);
      assert.ok(Math.abs(start + 1 + pos - x) < 1e-10);
      assert.ok(Math.abs(end - start - 2) < 1e-10);
      assert.ok(start >= -3 && end <= 3);
    }
    assert.equal(Math.abs(state.x),0);
    assert.deepEqual(interval(state.x, 'pan'),[-1,1]);
  }
});

test('automatic sizing is reversible and manual previews are independent of width', () => {
  const x = Math.log10(.5/100);
  const sizes = [60, 20, 60];
  const modes = sizes.map(em => mode('auto', em));
  assert.deepEqual(modes, ['expand','pan','expand']);
  const views = modes.map(m => interval(x,m));
  assert.deepEqual(views[0], views[2]);
  assert.ok(views.every(([lo,hi]) => lo <= x && x <= hi));
  assert.equal(mode('pan',60),'pan');
  assert.equal(mode('expand',20),'expand');
});

test('motion axes include zero and cover both traces, including a stationary pointer', () => {
  for (const [min,max] of [[0,0],[-32,0],[0,.014],[-14,57]]) {
    const {low,high,ticks} = axis(min,max,3);
    assert.ok(high > low && low <= min && high >= max);
    assert.ok(ticks.includes(0));
  }
});
