const test = require('node:test');
const assert = require('node:assert/strict');
const { leaf, split, layout, resize, move } = require('../docs/lab/split.js');

const box = { x: 71, y: 31, w: 1060, h: 605 };
const tree = split('x', [leaf('A'), split('y', ['B','C'].map(leaf), [2,1]), leaf('D')], [1,4,2]);
const widths = node => Array.from(layout(node, box).panels.values(), p => p.w);

test('a nested split inherits its parent origin and spans the available area', () => {
  const {panels, bars} = layout(tree, box);
  assert.deepEqual(panels.get('B'), { x:226, y:31, w:600, h:400 });
  assert.deepEqual(panels.get('C'), { x:226, y:436, w:600, h:200 });
  assert.deepEqual(bars[1].rect, { x:226, y:431, w:600, h:5 });
  assert.deepEqual(widths(resize(tree,bars[0],50)), [200,550,550,300]);
  assert.deepEqual(widths(resize(tree,bars[0],-900)), [36,714,714,300]);
  assert.deepEqual(widths(resize(tree,bars[0],900)), [714,36,36,300]);
  const result = layout(resize(tree,bars[1],60),box);
  assert.equal(result.panels.get('C').y,496);
  assert.deepEqual(result.panels.get('A'),panels.get('A'));
  assert.deepEqual(widths(tree), [150,600,600,300]);
});

test('nested minimum sizes propagate before the remaining space is distributed', () => {
  const {panels,minimum} = layout(tree, box, { min:id => id === 'A' ? [450,30] : [100,70] });
  assert.deepEqual(minimum, [660,145]);
  assert.deepEqual([...panels.values()].map(p=>p.w),[450,400,400,200]);
});

test('dragging a different boundary does not turn a temporary minimum into a new weight', () => {
  const original = split('x', ['A','B','C'].map(leaf), [1,4,2]);
  const options = { min:id => [id === 'A' ? 150 : 100, 30] };
  const narrow = { ...box, w:710 };
  const before = layout(original,narrow,options);
  const edited = resize(original,before.bars[1],40);
  const after = layout(edited,narrow,options);
  assert.equal(after.panels.get('B').w,before.panels.get('B').w+40);
  assert.equal(after.panels.get('A').w,150);
  assert.equal(layout(edited,box,options).panels.get('A').w,150);
  assert.equal(edited.weights[0],original.weights[0]);
  const enlarged = resize(original,before.bars[0],30);
  const expanded = layout(enlarged,narrow,options);
  assert.equal(expanded.panels.get('A').w,180);
  assert.deepEqual(expanded.panels.get('C'),before.panels.get('C'));
});

test('fractional boundaries tile the parent exactly, including narrow and empty boxes', () => {
  for (const axis of ['x','y']) for (const scale of [1,1.25,1.5,2,3]) {
    const node = split(axis, [leaf('L'), tree, leaf('R'), leaf('P'), leaf('Q')], [1,5,1,2,3]);
    for (const w of [0, .4, 42.1, 312, 1301.2]) {
      const bounds = {x:17.3,y:23.7,w,h:w*.7};
      const {panels,bars} = layout(node,bounds,{scale,gap:3.6});
      const parts = [...panels.values(),...bars.map(b=>b.rect)];
      assert.equal(parts.length,15);
      let area = 0;
      for (const r of parts) {
        assert.ok(r.w>=0 && r.h>=0 && r.x>=bounds.x && r.y>=bounds.y);
        assert.ok(r.x+r.w<=bounds.x+w+1e-8 && r.y+r.h<=bounds.y+bounds.h+1e-8);
        area += r.w*r.h;
        for (const s of parts) if (s!==r) {
          const dx = Math.min(r.x+r.w,s.x+s.w)-Math.max(r.x,s.x);
          const dy = Math.min(r.y+r.h,s.y+s.h)-Math.max(r.y,s.y);
          assert.ok(dx<1e-8 || dy<1e-8);
        }
      }
      assert.ok(Math.abs(area-w*bounds.h)<1e-7);
    }
  }
});

test('swap and insert preserve panel identity, remove unary splits and leave the original intact', () => {
  const ids = node => [...layout(node,box).panels.keys()];
  const swapped = move(tree,'A','C','center');
  assert.deepEqual(ids(swapped),['C','B','A','D']);
  const beside = move(tree,'C','D','right');
  assert.deepEqual(beside.children.map(p=>p.id),['A','B','D','C']);
  assert.deepEqual(beside.weights,[1,4,1,1]);
  const below = move(tree,'C','D','bottom');
  assert.deepEqual(below.children[2].children.map(p=>p.id),['D','C']);
  for (const side of ['left','top','right','bottom','center']) {
    for (const a of ids(tree)) for (const b of ids(tree))
      assert.deepEqual(ids(move(tree,a,b,side)).sort(),['A','B','C','D']);
  }
  assert.equal(move(tree,'A','A','left'),tree);
  assert.deepEqual(ids(tree),['A','B','C','D']);
});

test('reject invalid identities and geometry', () => {
  assert.throws(()=>layout(split('x',[leaf('A'),leaf('A')]),box));
  assert.throws(()=>layout(tree,box,{scale:0}));
  assert.throws(()=>layout(tree,box,{gap:-1}));
  assert.throws(()=>layout(tree,{...box,w:NaN}));
});
