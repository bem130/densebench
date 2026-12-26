const test = require('node:test');
const assert = require('node:assert/strict');
const { min, max, initial, update, view, movement } = require('../theme/controls.js');

test('slider, numeric entry and step buttons converge on the same display', () => {
  for (let n = min; n <= max; n++) {
    const direct = update(initial, { type: 'set', value: n });
    const typed = update(initial, { type: 'edit', value: String(n) });
    assert.deepEqual(update(typed, { type: 'commit' }), direct);
    let state = initial;
    while (state.columns !== n) {
      state = update(state, { type: 'step', delta: Math.sign(n - state.columns) });
    }
    assert.deepEqual(state, direct);
    const display = view(state);
    assert.equal(display.input, String(n));
    assert.equal(display.canDecrease, n > min);
    assert.equal(display.canIncrease, n < max);
  }
});

test('drafts and rejected changes leave the committed columns intact', () => {
  for (const value of ['', '0', '3.5', '7']) {
    const draft = update(initial, { type: 'edit', value });
    assert.equal(view(draft).invalid, true);
    assert.equal(view(draft).columns, initial.columns);
    assert.deepEqual(update(draft, { type: 'commit' }), initial);
    assert.deepEqual(update(draft, { type: 'cancel' }), initial);
  }
});

test('preset name is derived from current values and preserves selection', () => {
  const star = update(initial, { type: 'select', index: 3 });
  const compact = update(star, { type: 'preset', name: 'compact' });
  const custom = update(compact, { type: 'names', value: true });
  assert.equal(view(compact).preset, 'compact');
  assert.equal(view(custom).preset, 'custom');
  assert.equal(view(custom).columns, 6);
  assert.deepEqual(update(custom, { type: 'set', value: 3 }), star);
});

test('relative sensitivity depends on speed only when requested', () => {
  assert.equal(movement(4, 1000, false), movement(4, 50, false));
  assert.ok(movement(4, 1000, true) < movement(4, 50, true));
  assert.equal(movement(-4, 1000, true), -movement(4, 1000, true));
  assert.equal(movement(2, 500, true) * 2, movement(4, 1000, true));
  assert.ok(Number.isFinite(movement(1, 0, true)));
});
