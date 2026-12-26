const test = require('node:test');
const assert = require('node:assert/strict');
const { axes, samples } = require('../docs/lab/plot.js');

test('the normal displacement scale uses fine lines, bold lines and labels in a 1:5:10 ratio', () => {
  for (const extent of [10,100,1000]) {
    const {y} = axes(extent,400,300,16);
    assert.equal(y.length,21);
    assert.equal(y[1].value-y[0].value,extent/10);
    assert.deepEqual(y.filter(t=>t.major).map(t=>t.value),[-extent,-extent/2,0,extent/2,extent]);
    assert.deepEqual(y.filter(t=>t.label).map(t=>t.value),[-extent,0,extent]);
  }
});

test('compact and wide axes use decimal 1, 2, 5 steps and share the same zero', () => {
  for (const extent of [10,20,50,100,200,500,1000]) {
    for (const size of [48,220,480,800]) {
      const {x,y}=axes(extent,size,size,16);
      for (const ticks of [x,y]) {
        const step=ticks[1].value-ticks[0].value;
        assert.ok([1,2,5].includes(step/10**Math.floor(Math.log10(step))));
        assert.ok(ticks.some(t=>t.value===0 && t.label && t.major));
        assert.ok(ticks[0].label && ticks.at(-1).label);
      }
      assert.deepEqual([x[0].value,x.at(-1).value],[0,10]);
      assert.deepEqual([y[0].value,y.at(-1).value],[-extent,extent]);
    }
  }
});

test('the graph and numeric table use the time interval and values in the observation record', () => {
  assert.equal(samples.length,101);
  assert.equal(samples[0].input,0);
  assert.equal(samples[0].output.toFixed(2),'5.02');
  samples.forEach((row,i)=>{
    assert.equal(row.time,i/10);
    assert.ok(Math.abs(row.input)<10 && Math.abs(row.output)<10);
  });
});
