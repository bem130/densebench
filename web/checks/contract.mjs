import test from 'node:test';
import assert from 'node:assert/strict';
import {create, update, view} from '../dist/index.js';

test('every value is reachable and changing scale preserves it', () => {
  const {state:s} = create({min:1,max:1000,value:1,scale:'linear'});
  let stepped = s;
  for (let value = 1; value <= 1000; value++) {
    const linear = update(s,{type:'set',value});
    assert.deepEqual(stepped,linear);
    for (const current of [linear,update(linear,{type:'scale',scale:'log'})]) {
      assert.equal(view(current).value,value);
      assert.equal(update(current,{type:'point',fraction:view(current).fraction}).value,value);
    }
    stepped = update(stepped,{type:'step',delta:1});
  }
  assert.equal(view(stepped).increase,false);
});

test('invalid bounds, non-positive logarithms and invalid edits', () => {
  const config = {min:0,max:0,value:0,scale:'linear'};
  const {state:s} = create(config);
  assert.equal(create({...config,min:1}).error,'range');
  assert.equal(create({...config,scale:'log'}).error,'scale');
  for (const value of [NaN, Infinity, -1, 1, .5]) assert.equal(update(s,{type:'set',value}),s);
  assert.equal(view(s).fraction,0);
});

test('i32 bounds survive the WebAssembly interface without wrapping', () => {
  const min = -2147483648, max = 2147483647;
  const {state: low} = create({ min, max, value: min, scale: 'linear' });
  const high = update(low, { type: 'set', value: max });
  assert.equal(view(high).rank, 4294967295);
  assert.equal(view(high).fraction, 1);
  assert.equal(view(low).fraction, 0);
  assert.equal(update(low, { type: 'step', delta: -1 }), low);
  assert.equal(update(high, { type: 'step', delta: 1 }), high);
  assert.equal(update(low, { type: 'set', value: min - 1 }), low);
  assert.equal(update(high, { type: 'set', value: max + 1 }), high);
  assert.equal(update(high, { type: 'scale', scale: 'log' }), high);
  assert.equal(update(high, { type: 'point', fraction: NaN }), high);
  assert.equal(update(high, { type: 'unknown' }), high);
  assert.equal(update(high, { type: 'step', delta: 2 }), high);
  assert.equal(update(low, { type: 'point', fraction: .5 }).value, 0);
});
