import assert from 'node:assert/strict';
import test from 'node:test';
import {columns,solve} from '../dist/geometry.js';

function plan(length, gap, weights, min, slot=weights.length, delta=0) {
  const src = Uint32Array.from(weights, (w,i)=>w | (min[i]<<16));
  const dst = new Uint32Array(weights.length);
  const used = solve(src,dst,length,gap,slot,delta);
  const sizes = Array.from(dst,n=>n&65535);
  const next = Array.from(dst,n=>n>>>16);
  const total = sizes.reduce((a,b)=>a+b,0)+used*(weights.length-1);
  assert.equal(total,length);
  return {sizes, weights:next};
}

test('documented proportional layouts and local dragging',()=>{
  assert.deepEqual(plan(1060,5,[1,4,2],[24,24,24]).sizes,[150,600,300]);
  const resized=plan(1060,5,[1,4,2],[24,24,24],0,50);
  assert.deepEqual(resized.sizes,[200,550,300]);
  assert.deepEqual(plan(1060,5,resized.weights,[24,24,24]).sizes,resized.sizes);
  assert.deepEqual(plan(600,0,[3,1],[200,200]).sizes,[400,200]);
  assert.deepEqual(plan(800,0,[3,1],[200,200]).sizes,[600,200]);
  assert(!columns(480,400,568,200,320,388));
  assert(columns(800,300,568,200,320,388));
});

test('unsigned weights, short containers and clamped neighbours',()=>{
  for(const length of [0,1,7,24,800,65535]) {
    for(const gap of [0,6,65535]) {
      for(const w of [[1,65535,65535,2],[65535,65534,65533,65532],[1,1,1,1]]) {
        for(const m of [[0,0,0,0],[500,22,78,150],[65535,65535,65535,65535]]) {
          const base=plan(length,gap,w,m);
          for(const dx of [-65535,-1,0,2,65535]) {
            const after=plan(length,gap,w,m,1,dx);
            assert.equal(after.sizes[0],base.sizes[0]);
            assert.equal(after.sizes[3],base.sizes[3]);
            assert.deepEqual(plan(length,gap,after.weights,m).sizes,after.sizes);
          }
        }
      }
    }
  }
});
