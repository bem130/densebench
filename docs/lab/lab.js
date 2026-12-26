'use strict';
const $ = id => document.getElementById(id);
const { leaf, split, layout, resize, move } = DensebenchSplit;
const stage = $('stage');
const panelIds = ['A', 'B', 'C', 'D'];
const models = new Map();
const stack = [];
const offsets = new Map();
const narrow = matchMedia('(max-width: 48rem)');
let direction = 'auto', active = 'A', maximized = null, drag = null, showExplorer = null;
let focusAxis, spec, beforeZoom;
const files = {
  '観測/信号/重ね表示': 'both',
  '観測/信号/入力': 'input',
  '観測/信号/出力': 'output',
  '観測/記録/数値表': 'table',
  'プログラム/式': 'code',
  'プログラム/構文木/加算': 'sum',
  'プログラム/構文木/乗算': 'product',
  '資料/Markdown 表示': 'preview',
  '資料/Markdown 原文': 'source'
};
const labels = Object.keys(files);
const content = { A: labels[0], B: labels[1], C: labels[2], D: labels[3] };
const say = msg => { $('status').textContent = msg; };
const title = path => path.split('/').at(-1);

function make(tag, className, text) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text) el.textContent = text;
  return el;
}
function initial(axis) {
  const [a,b,c,d] = panelIds.map(leaf);
  return split(axis,[split(axis === 'x' ? 'y' : 'x',[a,d],[3,2]),b,c],[5,3,3]);
}
function remember() {
  stack.push({ axis: focusAxis, tree: models.get(focusAxis) });
  if (stack.length > 50) stack.shift();
  $('undo').disabled = false;
}
function updateFocus(id) {
  active = id;
  $('source').value = id;
  if ($('target').value === id) $('target').value = panelIds.find(x => x !== id);
  for (const el of stage.querySelectorAll('.pane')) el.classList.toggle('active',el.id === id);
  for (const el of $('tree').querySelectorAll('button'))
    el.setAttribute('aria-current',String(content[id] === el.dataset.path));
}
function buildTree() {
  const dirs = new Map([['',$('tree')]]);
  for (const path of labels) {
    let key = '';
    for (const dir of path.split('/').slice(0,-1)) {
      const parent = dirs.get(key);
      key += '/' + dir;
      if (dirs.has(key)) continue;
      const section = make('details');
      section.open = true;
      section.append(make('summary','',dir));
      parent.append(section);
      dirs.set(key,section);
    }
    const button = make('button','',title(path));
    button.dataset.path = path;
    button.onclick = () => {
      content[active] = path;
      if (narrow.matches) showExplorer = false;
      render();
      say(active + ' に「' + title(path) + '」を表示');
    };
    dirs.get(key).append(button);
  }
}
// Reuse the two representations built by mdBook from the same sample.
let record;
async function drawRecord(type, view) {
  try {
    record ??= fetch('../examples.html').then(async response => {
      if (!response.ok) throw Error('Missing example');
      return new DOMParser().parseFromString(await response.text(),'text/html');
    });
    const page = await record;
    const node = page.getElementById('record-'+type).cloneNode(true);
    if (type==='source') node.replaceChildren(node.querySelector('pre'));
    node.removeAttribute('id');
    node.querySelectorAll('[id]').forEach(el=>el.removeAttribute('id'));
    node.querySelectorAll('a.header').forEach(el=>el.replaceWith(...el.childNodes));
    node.className=type;
    view.append(node);
    const pane=view.parentElement;
    if (pane) view.scrollTo(...(offsets.get(pane.dataset.key) || [0,0]));
  } catch {
    record = undefined;
    view.dataset.failed = 'true';
    view.textContent='資料を読み込めない。接続を確認し、項目を再選択する。';
  }
}
function draw(path, view) {
  const type = files[path];
  if (type==='preview' || type==='source') {
    drawRecord(type,view);
  } else if (type === 'table') {
    view.classList.add('records');
    const table = make('table','samples');
    const head = table.createTHead().insertRow();
    for (const label of ['時間 (s)','入力 (mm)','出力 (mm)']) head.append(make('th','',label));
    const tbody=table.createTBody();
    for (const {time,input,output} of DensebenchPlot.samples) {
      const row=tbody.insertRow();
      for (const value of [time.toFixed(1),input.toFixed(3),output.toFixed(3)]) row.insertCell().textContent=value;
    }
    view.append(table);
  } else if (['code','sum','product'].includes(type)) {
    const pre = make('pre');
    const code = 'y = a + b × c';
    const [start,end] = type === 'sum' ? [4,13] : type === 'product' ? [8,13] : [0,0];
    pre.append(code.slice(0,start), make('mark','',code.slice(start,end)), code.slice(end),
      '\n\n加算\n├ a\n└ 乗算\n  ├ b\n  └ c');
    view.append(pre);
  } else {
    const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
    view.classList.add('plot');
    svg.dataset.series=type;
    svg.setAttribute('role','img');
    view.append(svg);
  }
}

function bounds(el,r) {
  Object.assign(el.style,{ left:r.x+'px',top:r.y+'px',width:r.w+'px',height:r.h+'px' });
}
function point(e,axis) {
  const r = stage.getBoundingClientRect();
  return axis === 'x' ? e.clientX-r.left+stage.scrollLeft : e.clientY-r.top+stage.scrollTop;
}
function render() {
  const visible = showExplorer ?? !narrow.matches;
  $('explorer').hidden = !visible;
  $('files').setAttribute('aria-expanded',String(visible));
  const unit = parseFloat(getComputedStyle(document.documentElement).fontSize);
  const w = stage.clientWidth, h = stage.clientHeight;
  const options = layoutOptions(unit);
  for (const axis of ['x','y']) if (!models.has(axis)) models.set(axis,initial(axis));
  if (direction === 'auto') {
    const fits = axis => {
      const [mw,mh] = layout(models.get(axis),{x:0,y:0,w,h},options).minimum;
      return w >= mw && h >= mh;
    };
    const horizontal = fits('x'), vertical = fits('y');
    const margin = focusAxis === 'y' ? unit : 0;
    const preferHorizontal = w >= 39*unit+margin && w > h+margin;
    focusAxis = (horizontal === vertical ? preferHorizontal : horizontal) ? 'x' : 'y';
  } else focusAxis = direction;
  const tree = maximized ? leaf(maximized) : models.get(focusAxis);
  const [minW,minH] = layout(tree,{x:0,y:0,w,h},options).minimum;
  spec = layout(tree,{x:0,y:0,w:Math.max(w,minW),h:Math.max(h,minH)},options);
  for (const el of stage.querySelectorAll('.pane')) {
    const view = el.lastChild;
    offsets.set(el.dataset.key, [view.scrollLeft,view.scrollTop]);
  }
  const last = document.activeElement.id;
  const position = [stage.scrollLeft, stage.scrollTop];
  // Keep the document and its scroll position when only the geometry changes.
  // Rebuild on changes to the panel order so keyboard order follows the layout.
  const old = [...stage.querySelectorAll('.pane')];
  const ids = [...spec.panels.keys()];
  const sameOrder = old.length === ids.length && old.every((panel,i) => panel.id === ids[i]);
  if (!sameOrder) stage.replaceChildren();
  else for (const bar of stage.querySelectorAll('.bar')) bar.remove();
  for (const [id,r] of spec.panels) {
    const previous = sameOrder && $(id);
    if (previous && previous.dataset.key === id + '/' + content[id] && !previous.lastChild.dataset.failed) {
      bounds(previous,r);
      continue;
    }
    const panel = make('section','pane'), head = make('div','head');
    panel.id = id;
    panel.dataset.key = id + '/' + content[id];
    const grip = make('button','grip',id+'　'+title(content[id]));
    grip.dataset.series = files[content[id]];
    grip.id = 'grip-'+id;
    grip.title = content[id]+' · 選択またはドラッグで配置換え';
    grip.onclick = () => updateFocus(id);
    grip.onpointerdown = e => begin(e,{source:id});
    const zoom = make('button','',maximized?'戻す':'最大化');
    zoom.id = 'zoom-'+id;
    zoom.onclick = () => {
      active = id;
      if (!maximized) beforeZoom = [stage.scrollLeft, stage.scrollTop];
      maximized = maximized ? null:id;
      render();
      stage.scrollTo(...(maximized ? [0,0] : beforeZoom));
      say(maximized ? '単独表示 · 戻すと分割表示を復元' : '分割表示');
    };
    const view = make('div','view');
    draw(content[id],view);
    head.append(grip,zoom);
    panel.append(head,view);
    panel.onpointerdown = () => updateFocus(id);
    bounds(panel,r);
    if (previous) previous.replaceWith(panel);
    else stage.append(panel);
    view.scrollTo(...(offsets.get(panel.dataset.key) || [0,0]));
  }
  const extent = Number($('extent').value);
  for (const svg of stage.querySelectorAll('.plot svg')) {
    const name = title(content[svg.closest('.pane').id]);
    svg.setAttribute('aria-label',name+'　時間 0～10 秒、変位 ±'+extent+' mm。測定値は数値表を参照。');
    DensebenchPlot.draw(svg,extent);
  }
  const boundary = $('boundary');
  const lastBoundary = boundary.value;
  boundary.replaceChildren();
  spec.bars.forEach((bar,index)=>{
    const parent = bar.path.reduce((n,j)=>n.children[j],tree);
    const ids = n=>n.children?n.children.map(ids).join(''):n.id;
    const name=ids(parent.children[bar.i])+' / '+ids(parent.children[bar.i+1]);
    boundary.add(new Option(name,String(index)));
    const el = make('div','bar '+bar.axis);
    el.id = 'bar-'+index;
    el.tabIndex = 0;
    el.setAttribute('role','separator');
    el.setAttribute('aria-label','境界 '+name);
    el.onfocus = () => { boundary.value=String(index); showDirections(); };
    el.setAttribute('aria-orientation',bar.axis==='x'?'vertical':'horizontal');
    const { widths, mins, i } = bar;
    el.setAttribute('aria-valuemin',Math.round(mins[i]));
    el.setAttribute('aria-valuemax',Math.round(widths[i]+widths[i+1]-mins[i+1]));
    el.setAttribute('aria-valuenow',Math.round(widths[i]));
    bounds(el,bar.rect);
    el.onpointerdown = e => begin(e,{bar});
    el.onkeydown = e => {
      const keys = bar.axis === 'x' ? ['ArrowLeft','ArrowRight']:['ArrowUp','ArrowDown'];
      if (!keys.includes(e.key)) return;
      e.preventDefault();
      adjust(bar,e.key===keys[0]?-8:8);
    };
    stage.append(el);
  });
  if (lastBoundary && spec.bars[lastBoundary]) boundary.value=lastBoundary;
  showDirections();
  $('apply').disabled = Boolean(maximized);
  $('undo').disabled = !stack.length || Boolean(maximized);
  updateFocus(active);
  stage.scrollTo(...position);
  if (last && stage.contains($(last))) $(last).focus({preventScroll:true});
}
function layoutOptions(unit) {
  const touch = matchMedia('(any-pointer: coarse)').matches;
  return {gap:Math.max(touch?12:6,unit*.44),min:()=>[unit*10.4,unit*(touch?7.5:6)],scale:devicePixelRatio};
}
function adjust(bar,delta) {
  const tree = models.get(focusAxis);
  const next = resize(tree,bar,delta);
  if (tree!==next) { remember(); models.set(focusAxis,next); render(); }
}
function showDirections() {
  const bar=spec.bars[$('boundary').value];
  $('edges').hidden=!bar;
  if (!bar) return;
  const labels=bar.axis==='x'?['←','→']:['↑','↓'];
  const names=bar.axis==='x'?['左','右']:['上','下'];
  ['decrease','increase'].forEach((id,i)=>{
    const button=$(id);
    button.textContent=labels[i];
    const shrinking=bar.i+i;
    button.disabled=bar.widths[shrinking]-bar.mins[shrinking]<1e-8;
    button.setAttribute('aria-label','境界を'+names[i]+'へ移動');
    button.onclick=()=>adjust(bar,i?8:-8);
  });
}
$('boundary').onchange=showDirections;
$('extent').onchange=()=>{render();say('変位の表示範囲を変更。記録値は維持。');};
function change(from,to,side) {
  if (from === to || maximized) return say('異なるパネルを指定する');
  remember();
  models.set(focusAxis,move(models.get(focusAxis),from,to,side));
  active = from;
  render();
  say('配置を変更 · '+from+' → '+to);
}
function begin(e,info) {
  if (maximized || drag || e.button !== 0) return;
  const id = e.pointerId;
  drag = { ...info,id,origin:models.get(focusAxis),axis:focusAxis,
    startX:point(e,'x'),startY:point(e,'y') };
  stage.setPointerCapture(id);
  document.body.classList.add('moving');
}
stage.onpointermove = e => {
  if (!drag || drag.id!==e.pointerId) return;
  const x = point(e,'x'), y = point(e,'y');
  const {bar,startX,startY,origin,axis,source} = drag;
  if (bar) {
    models.set(axis,resize(origin,bar,bar.axis==='x'?x-startX:y-startY));
    render();
    return;
  }
  $('hint')?.remove();
  drag.drop = null;
  for (const [id,r] of spec.panels) {
    const u=(x-r.x)/r.w,v=(y-r.y)/r.h;
    if (id===source || u<0 || u>1 || v<0 || v>1) continue;
    const edges=[u,1-u,v,1-v], near=Math.min(...edges);
    const side=near>.24?'center':['left','right','top','bottom'][edges.indexOf(near)];
    drag.drop = [source,id,side];
    const hint=make('div');
    hint.id='hint';
    const next=move(origin,source,id,side);
    const unit=parseFloat(getComputedStyle(document.documentElement).fontSize);
    const opts=layoutOptions(unit);
    const box={x:0,y:0,w:stage.clientWidth,h:stage.clientHeight};
    const [mw,mh]=layout(next,box,opts).minimum;
    bounds(hint,layout(next,{...box,w:Math.max(mw,box.w),h:Math.max(mh,box.h)},opts).panels.get(source));
    stage.append(hint);
    say(id+' · '+[...$('side').options].find(o=>o.value===side).text);
    break;
  }
};
function finish(commit) {
  if (!drag) return;
  const {bar,origin,axis,id,drop}=drag;
  drag=null;
  if(stage.hasPointerCapture(id))stage.releasePointerCapture(id);
  document.body.classList.remove('moving');
  $('hint')?.remove();
  if(bar) {
    const next=models.get(axis);
    models.set(axis,origin);
    if(commit && next!==origin){remember();models.set(axis,next);}
    render();
  } else if(commit && drop) change(...drop);
  else say('見出しを選択して表示対象を変更');
}
stage.onpointerup=e=>{if(e.pointerId===drag?.id) finish(true);};
stage.onpointercancel=stage.onlostpointercapture=e=>{if(e.pointerId===drag?.id)finish(false);};
document.addEventListener('keydown',e=>{if(e.key==='Escape')finish(false);});
for(const id of panelIds)for(const name of ['source','target']) $(name).add(new Option(id,id));
$('apply').onclick=()=>{change($('source').value,$('target').value,$('side').value);if(narrow.matches){showExplorer=false;render();}};
$('files').onclick=()=>{showExplorer=$('explorer').hidden;render();};
$('direction').onchange=()=>{direction=$('direction').value;render();say('配置 · '+$('direction').selectedOptions[0].text);};
$('undo').onclick=()=>{
  const prev=stack.pop();
  if(!prev)return;
  models.set(prev.axis,prev.tree);
  render();
  say((prev.axis==='x'?'左右':'上下')+'の直前の配置を復元');
};
$('reset').onclick=()=>{models.clear();stack.length=0;direction=$('direction').value='auto';maximized=showExplorer=null;render();say('配置を初期化');};
function setScale(n){
  $('size').value=$('range').value=n;
  document.documentElement.style.fontSize=n+'%';
  render();
}
$('range').oninput=e=>setScale(e.target.valueAsNumber);
$('size').onchange=e=>{
  const valid=e.target.validity.valid && e.target.value;
  setScale(valid ? e.target.valueAsNumber : $('range').valueAsNumber);
  if(!valid) say('UI 倍率は 80～150% の整数で指定する。直前の倍率を維持した。');
};
$('size').onkeydown=e=>{if(e.key==='Escape')e.target.value=$('range').value;if(['Enter','Escape'].includes(e.key))e.target.blur();};
$('normal').onclick=()=>setScale(100);
function syncPalette() {
  let mode;
  try { mode = localStorage.getItem('mdbook-theme'); } catch {}
  $('mode').value = ['light', 'rust'].includes(mode) ? 'light' : 'navy';
  applyPalette();
}
function applyPalette() {
  const light = $('mode').value === 'light';
  document.documentElement.classList.toggle('light', light);
  document.querySelector('meta[name="theme-color"]').content = light ? '#fff' : '#000';
}
$('mode').onchange = () => {
  applyPalette();
  try { localStorage.setItem('mdbook-theme', $('mode').value); } catch {
    say('この環境では配色を保存できない。');
  }
};
window.addEventListener('storage', e => {
  if (e.key === 'mdbook-theme' || e.key === null) syncPalette();
});
window.addEventListener('pageshow', e => { if (e.persisted) syncPalette(); });
syncPalette();

// F11 can change the browser window without changing fullscreenElement.
const fullscreenDisplay = matchMedia('(display-mode: fullscreen)');
const browserHelp = 'ブラウザー側で全画面を解除する。F11 に対応する環境では F11 を押す。';
function fullscreenMode() {
  if (document.fullscreenElement) return 'page';
  return fullscreenDisplay.matches ? 'browser' : 'window';
}
function syncFullscreen() {
  const mode = fullscreenMode();
  const button = $('full');
  button.textContent = { window: '全画面', page: '全画面解除', browser: '全画面中（ブラウザーで解除）' }[mode];
  button.title = mode === 'browser' ? browserHelp : '';
  if (mode !== 'browser' && $('status').textContent === browserHelp) say('');
}
$('full').onclick = async () => {
  const mode = fullscreenMode();
  if (mode === 'browser') return say(browserHelp);
  try {
    if (mode === 'page') await document.exitFullscreen();
    else await document.documentElement.requestFullscreen();
  } catch {
    say('この環境では全画面を切り替えられない。');
  } finally {
    syncFullscreen();
  }
};
document.addEventListener('fullscreenchange', syncFullscreen);
fullscreenDisplay.addEventListener('change', syncFullscreen);
window.addEventListener('pageshow', syncFullscreen);
syncFullscreen();
narrow.onchange=()=>{showExplorer=null;render();};
buildTree();
render();
new ResizeObserver(()=>{if(drag)finish(false);render();}).observe(stage);
say('境界はドラッグまたは矢印キーで調整できる。');
