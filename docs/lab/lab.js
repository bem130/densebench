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
  'プログラム/構文木/乗算': 'product'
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
const sample = (i,offset) => Math.sin(i * .10 + offset) * .7 + Math.sin(i * .23) * .12;
function draw(path, view) {
  const type = files[path];
  if (type === 'table') {
    let text = ' t    入力    出力\n';
    for (let i=0;i<100;i++) text += [String(i).padStart(2),...([0,.8].map(o=>sample(i,o).toFixed(3).padStart(7)))].join(' ')+'\n';
    view.append(make('pre','',text));
  } else if (['code','sum','product'].includes(type)) {
    const pre = make('pre');
    const code = 'y = a + b × c';
    const [start,end] = type === 'sum' ? [4,13] : type === 'product' ? [8,13] : [0,0];
    pre.append(code.slice(0,start), make('mark','',code.slice(start,end)), code.slice(end),
      '\n\n加算\n├ a\n└ 乗算\n  ├ b\n  └ c');
    view.append(pre);
  } else {
    const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
    svg.setAttribute('viewBox','0 0 100 100');
    svg.setAttribute('preserveAspectRatio','none');
    svg.setAttribute('role','img');
    svg.setAttribute('aria-label','模擬信号の波形 '+title(path));
    function line(points,color) {
      const el = document.createElementNS(svg.namespaceURI,'polyline');
      el.setAttribute('fill','none');
      el.setAttribute('stroke',color);
      if (color === '#fab946') el.setAttribute('stroke-dasharray','7 3');
      el.setAttribute('vector-effect','non-scaling-stroke');
      el.setAttribute('stroke-width',color === '#293640' ? '1' : '2');
      el.setAttribute('points',points);
      svg.append(el);
    }
    for (let i=0;i<=100;i+=10) {
      line(i+',0 '+i+',100','#293640');
      line('0,'+i+' 100,'+i,'#293640');
    }
    for (const [key,offset,color] of [['input',0,'#3cbee6'],['output',.8,'#fab946']])
      if (type === key || type === 'both')
        line(Array.from({length:101},(_,i)=>i+','+(50-sample(i,offset)*48)).join(' '),color);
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
  const options = {gap:Math.max(6,unit*.44),min:()=>[unit*10.4,unit*6],scale:devicePixelRatio};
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
  stage.replaceChildren();
  for (const [id,r] of spec.panels) {
    const panel = make('section','pane'), head = make('div','head');
    panel.id = id;
    panel.dataset.key = id + '/' + content[id];
    const grip = make('button','grip',id+'　'+title(content[id]));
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
    panel.onfocusin = () => updateFocus(id);
    bounds(panel,r);
    stage.append(panel);
    view.scrollTo(...(offsets.get(panel.dataset.key) || [0,0]));
  }
  spec.bars.forEach((bar,index)=>{
    const el = make('div','bar '+bar.axis);
    el.id = 'bar-'+index;
    el.tabIndex = 0;
    el.setAttribute('role','separator');
    el.setAttribute('aria-label','境界 '+(index+1));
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
      const tree = models.get(focusAxis);
      const next = resize(tree,bar,e.key===keys[0]?-8:8);
      if (tree!==next) { remember(); models.set(focusAxis,next); render(); }
    };
    stage.append(el);
  });
  $('apply').disabled = Boolean(maximized);
  $('undo').disabled = !stack.length || Boolean(maximized);
  updateFocus(active);
  stage.scrollTo(...position);
  if (last && stage.contains($(last))) $(last).focus({preventScroll:true});
}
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
    const opts={gap:Math.max(6,unit*.44),min:()=>[unit*10.4,unit*6],scale:devicePixelRatio};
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
$('full').onclick=async()=>{
  try{if(document.fullscreenElement)await document.exitFullscreen();else await document.documentElement.requestFullscreen();}
  catch{say('この環境では全画面を利用できない。');}
};
document.onfullscreenchange=()=>{$('full').textContent=document.fullscreenElement?'全画面解除':'全画面';};
narrow.onchange=()=>{showExplorer=null;render();};
buildTree();
render();
new ResizeObserver(()=>{if(drag)finish(false);render();}).observe(stage);
say('境界はドラッグまたは矢印キーで調整できる。');
