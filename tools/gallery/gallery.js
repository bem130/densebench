const $=id=>document.getElementById(id);
const main=document.querySelector('main'), nav=document.querySelector('nav');
const sections=new Map(), views=[];
const timingTab='走査条件';
let filter='',solo=null;
async function pixels(file,[width,height]=[800,480]){
  const response=await fetch(file);
  if(!response.ok)throw Error(file);
  const bytes=new Uint8Array(await response.arrayBuffer());
  const rgb=file.endsWith('-332.bin');
  const wide=file.endsWith('-565.bin');
  const size=width*height;
  if(bytes.length!==(wide?size*2:rgb?size:size*4/10))throw Error(file);
  const c=document.createElement('canvas');
  c.width=width;c.height=height;
  const context=c.getContext('2d');
  const frame=context.createImageData(width,height),d=frame.data;
  const words=new DataView(bytes.buffer);
  for(let i=0;i<size;i++){
    if (wide) {
      const v=words.getUint16(2*i,false);
      d[4*i]=(v>>11)*255/31;
      d[4*i+1]=((v>>5)&63)*255/63;
      d[4*i+2]=(v&31)*255/31;
    } else {
      const v=rgb?bytes[i]:words.getUint32(Math.floor(i/10)*4,true) >>> (3*(i%10));
      d[4*i]=rgb?(v>>5)*255/7:(v&1)*255;
      d[4*i+1]=rgb?((v>>2)&7)*255/7:((v>>1)&1)*255;
      d[4*i+2]=rgb?(v&3)*85:((v>>2)&1)*255;
    }
    d[4*i+3]=255;
  }
  context.putImageData(frame,0,0);
  c.setAttribute('role','img');
  return c;
}
async function canvasFrame(file) {
  const { paint } = await import('/paint.js');
  const frame = document.createElement('canvas');
  frame.width = 800;
  frame.height = 480;
  paint(frame.getContext('2d'), [800,480], await (await fetch(file)).json());
  frame.setAttribute('role','img');
  return frame;
}
let profile, raster, lcd, overlay = null, difference = null;
function comparePixels(a, b) {
  const canvas = document.createElement('canvas');
  const width = canvas.width = a.width;
  const height = canvas.height = a.el.naturalHeight || a.el.height;
  const ctx = canvas.getContext('2d', {willReadFrequently:true});
  function frame(el) {
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, width, height);
    ctx.drawImage(el, 0, 0);
    return ctx.getImageData(0, 0, width, height);
  }
  const delta = frame(a.el), left = delta.data, right = frame(b.el).data;
  let count = 0;
  for (let i = 0; i < left.length; i += 4) {
    for (let j = i; j < i + 3; j++) left[j] = Math.abs(left[j] - right[j]);
    if (left[i] || left[i+1] || left[i+2]) count++;
  }
  ctx.putImageData(delta, 0, 0);
  canvas.setAttribute('role','img');
  canvas.setAttribute('aria-label', a.title + ' と ' + b.title + ' の RGB 成分ごとの絶対差');
  const ratio = (100 * count / (width * height)).toFixed(2);
  const label = '差分 ' + count.toLocaleString('ja') + ' 画素（' + ratio + '%）';
  return { canvas, label };
}
function headroom(instructions, cycles, cpi, digits=1) {
  return (100*(1-instructions*cpi/cycles)).toFixed(digits)+'%';
}
function rasterEstimate(v, period, cpi) {
  const mode = v.mode === 'hd' && period !== 1 ? 'hd30' : v.mode;
  const record = raster?.[[v.key,mode,v.fmt].join('_')];
  if (!record) return;
  const spare = n => headroom(n, record.cycles, cpi);
  const label = v.metrics.querySelector('b');
  const late = cpi > record.max_cpi;
  label.textContent = '推定余裕 ' + spare(record.instructions) + ' · 最小 ' + spare(record.peak) +
    (late ? ' · 転送期限超過' : '');
  label.classList.toggle('over', late);
  v.metrics.querySelector('span').textContent = record.scan_hz.toFixed(1) + ' Hz · ' +
    record.band_lines + ' 行 × ' + record.buffers + ' 帯 · ' + record.buffer_bytes.toLocaleString('ja') +
    ' B · 上限 ' + record.max_cpi.toFixed(2) + ' サイクル/命令';
  v.metrics.hidden = false;
}
function coreRows(cpi) {
  const body = $('coreRows');
  body.replaceChildren();
  const rate = $('rate').valueAsNumber, us = $('us').valueAsNumber;
  const valid = $('rate').validity.valid && $('us').validity.valid;
  const load = rate * us / 1e6;
  const perFrame = Math.ceil(rate / 30);
  $('extraLoad').textContent = valid
    ? '追加負荷 '+(100*load).toFixed(1)+'% · 最大 '+perFrame.toLocaleString('ja')+' 回/周期'
    : '頻度は 1 以上の整数、所要時間は 0 以上。上限は各 100 万。';
  for (const [scene,name] of [['scope','距離・気圧'],['imu','加速度 3 軸']]) {
    const base = raster?.[scene+'_hd30_332'];
    const pair = base?.dual;
    if (!pair) continue;
    const row = body.insertRow();
    const title = document.createElement('th');
    title.scope = 'row';
    title.textContent = name;
    row.append(title);
    const spare = n => headroom(n,base.cycles,cpi,2);
    const micros = n => (1e6*n*cpi/base.hz).toFixed(1)+' µs';
    const metric = (value,late,detail) => {
      const cell = row.insertCell();
      cell.textContent = value+(late?' ※':'');
      cell.classList.toggle('over',late);
      if (detail) {
        const note = document.createElement('small');
        note.textContent = detail;
        cell.append(note);
      }
    };
    metric(spare(base.instructions),cpi>base.max_cpi);
    metric(spare(pair.core0.instructions),cpi>pair.core0.max_cpi,'反映 '+micros(pair.apply));
    if (!valid) {
      metric('—', false);
      metric('—', false);
      continue;
    }
    // Average utilization and the maximum number of arrivals during a frame
    // are different quantities when the sample period does not divide 1/30 s.
    const free = 1 - pair.publish*cpi/base.cycles - load;
    const margin = base.cycles - pair.handoff_peak*cpi - perFrame*us*base.hz/1e6;
    metric((100*free).toFixed(2)+'%',free<0,'集計 '+micros(pair.publish));
    const late = cpi>pair.core0.max_cpi;
    metric(late ? '描画遅延' : (1e3*margin/base.hz).toFixed(2)+' ms',late || margin<0);
  }
  $('coreComparison').hidden = !body.rows.length;
}
function timingRows(cpi) {
  coreRows(cpi);
  const body = $('modeRows');
  body.replaceChildren();
  for (const mode of ['wvga','svga','hd','hd30','fhd']) {
    for (const fmt of ['111','332']) {
      const base = mode === 'wvga';
      const key = mode === 'hd30' ? 'hd' : mode;
      const scenes = ['scope','imu'].map(scene => {
        const id = base ? scene+'/'+fmt : key+'/'+(scene==='imu'?'imu':'')+fmt;
        const record = base ? profile?.[scene+'_30hz_'+fmt] : raster?.[scene+'_'+mode+'_'+fmt];
        return {id,record};
      });
      if (scenes.some(s=>!s.record || !views.some(v=>v.view===s.id))) continue;
      const row = body.insertRow();
      const r = scenes[1].record;
      const title = document.createElement('th');
      title.scope = 'row';
      title.textContent = base ? '800 × 480' : r.width+' × '+r.height;
      row.append(title);
      row.insertCell().textContent = (base ? 150000000/2480000 : r.scan_hz).toFixed(1)+' Hz';
      row.insertCell().textContent = fmt==='111' ? '8 色' : '256 色';
      const memory = base ? (fmt==='111' ? 307200 : 432000) : r.buffer_bytes;
      for (const {id,record} of scenes) {
        const spare = 100*(1-cpi*record.instructions/record.cycles);
        const a = document.createElement('a');
        const opts = new URLSearchParams();
        if (mode==='hd30') opts.set('period','2');
        if (mode==='hd') opts.set('period','1');
        if (cpi!==2) opts.set('cpi',cpi);
        a.href = '#'+id+(opts.size ? '?'+opts : '');
        const late = cpi>record.max_cpi;
        a.textContent = spare.toFixed(1)+'%'+(late?' ※':'');
        if (late) a.title = base ? '更新時間の超過' : '転送準備期限の超過';
        a.style.setProperty('--spare',Math.max(0,spare)+'%');
        a.classList.toggle('over',late);
        row.insertCell().append(a);
      }
      row.insertCell().textContent = memory.toLocaleString('ja')+' B';
      row.insertCell().textContent = base ? '—' : r.max_cpi.toFixed(2)+' サイクル/命令';
    }
  }
  $('warnings').hidden = !$('timings').querySelector('.over');
}
function lcdEstimate(v, cpi) {
  const samples = lcd?.samples[v.lcd];
  if (!samples) return;
  const times = samples.map(([instructions,bytes]) => instructions*cpi/150000 + bytes*8/(1000*lcd.spi_mhz));
  const peak = Math.max(...times);
  const bytes = Math.max(...samples.map(([,bytes]) => bytes));
  const label = v.metrics.querySelector('b');
  label.textContent = '推定最小余裕 ' + (100-peak*3).toFixed(1)+'%';
  label.classList.toggle('over',peak>1000/30);
  v.metrics.querySelector('span').textContent = '30 回/秒 · 最大 '+peak.toFixed(2)+' ms · 最大 '+bytes.toLocaleString('ja')+' B';
}
function estimates() {
  const period = Number($('period').value);
  const cpi = Number($('cpi').value);
  const full = $('rebuild').checked;
  if (raster) timingRows(cpi);
  const count = key => profile?.[key]?.instructions;
  for (const v of views) {
    if (v.lcd) lcdEstimate(v, cpi);
    if (!v.fmt) continue;
    if (v.mode) {
      rasterEstimate(v, period, cpi);
      continue;
    }
    const trace = v.key === 'trace';
    const draw = count(trace && v.fmt === '111' ? 'trace_center' : v.key + '_' + v.fmt);
    const aggregate = trace ? 0 : count(full ?
      (v.key === 'imu' ? 'data_6000' : 'data_436') : v.key + '_step');
    const total = draw + aggregate;
    if (!Number.isFinite(total)) continue;
    const interval = period || (trace ? 1 : 2);
    const budget = 2480000 * interval;
    const extra = 100 * (1 - total * cpi / budget);
    const peak = profile[v.key + '_' + (full ? 'total' : 'live') + '_' + v.fmt]?.peak;
    const min = 100 * (1 - peak * cpi / budget);
    v.metrics.hidden = false;
    const label = v.metrics.querySelector('b');
    label.textContent = '推定余裕 ' + extra.toFixed(1) + '%' +
      (peak ? ' · 最小 ' + min.toFixed(1) + '%' : '');
    label.classList.toggle('over', extra < 0 || min < 0);
    v.metrics.querySelector('span').textContent = (interval === 1 ? '約 60' : '約 30') + ' 回/秒 · ' +
      (trace ? '' : '集計 ' + aggregate.toLocaleString('ja') + ' ＋ ') +
      '描画 ' + draw.toLocaleString('ja') + ' 命令';
  }
}
function visible() {
  return views.filter(v => !filter || v.section === filter);
}
// Links use stable scene and renderer IDs. Only entries in this catalog can be selected.
function saveView() {
  let path = solo?.view ?? (filter ? visible()[0]?.view.split('/')[0] : '');
  if (filter === timingTab) path = 'timing';
  const options = new URLSearchParams();
  if (overlay) {
    path += '/' + overlay.view.split('/')[1];
    if (difference) options.set('diff', '1');
    if ($('divider').value !== '50') options.set('cut', $('divider').value);
  }
  if (solo && !filter) options.set('all', '1');
  if (filter === timingTab && !$('coreComparison').hidden) {
    for (const key of ['rate','us']) {
      const field = $(key);
      if (field.validity.valid && field.value !== field.defaultValue) options.set(key,field.value);
    }
  }
  for (const [key, initial] of [['zoom','0'],['period','0'],['cpi','2']]) {
    if ($(key).value !== initial) options.set(key, $(key).value);
  }
  if ($('rebuild').checked) options.set('rebuild','1');
  const hash = path + (options.size ? '?' + options : '');
  if (location.hash.slice(1) !== hash) {
    history.replaceState(null, '', location.pathname + location.search + (hash ? '#' + hash : ''));
  }
}
function restoreView() {
  const [path, params] = location.hash.slice(1).split('?');
  const [scene, left, right] = path.split('/');
  const options = new URLSearchParams(params);
  const group = views.filter(v => v.view.startsWith(scene + '/'));
  const find = id => group.find(v => v.view === scene + '/' + id);
  const a = find(left), b = find(right);
  filter = a && options.get('all') === '1' ? '' : (group[0]?.section ?? '');
  if (scene === 'timing' && raster) filter = timingTab;
  for (const key of ['zoom','period','cpi']) {
    const menu = $(key);
    const option = Array.from(menu.options).find(o => o.value === options.get(key));
    menu.value = (option ?? Array.from(menu.options).find(o => o.defaultSelected) ?? menu.options[0]).value;
  }
  for (const key of ['rate','us']) {
    const field = $(key);
    field.value = options.get(key) ?? field.defaultValue;
    if (!field.validity.valid) field.value = field.defaultValue;
  }
  $('rebuild').checked = options.get('rebuild') === '1';
  $('divider').value = options.get('cut') ?? '50';
  $('divider').oninput();
  estimates();
  select(a ?? null, a && b && a !== b && a.size === b.size ? b : null, options.get('diff')==='1');
}
function fit() {
  if (!solo && filter && !Number($('zoom').value)) {
    const section = sections.get(filter);
    if (section?.classList.contains('lcd')) {
      const cards = visible();
      const fixed = Math.max(...cards.map(v => Array.from(v.box.children)
        .reduce((h, node) => h + (node === v.port ? 0 : node.offsetHeight), 0)));
      const room = (main.clientHeight - section.firstChild.offsetHeight - 4) / Math.ceil(cards.length/2);
      for (const v of cards) {
        const width = Math.min(v.port.clientWidth, Math.floor(Math.max(240,room-fixed)*v.ratio));
        v.plane.style.width = matchMedia('(min-width:900px)').matches ? width+'px' : '';
      }
    }
  }
  if (overlay && !difference) {
    const scroll = !!Number($('zoom').value) && solo.port.scrollWidth > solo.port.clientWidth;
    solo.plane.classList.toggle('pan', scroll);
    solo.noteNode.textContent = (scroll
      ? 'タッチでは画像をスクロールし、スライダーで境界を移動する。'
      : '画像またはスライダーをドラッグして境界を移動。左右の選択欄で描画方式を変更できる。') +
      comparisonNote();
  }
  if (!solo || Number($('zoom').value) || matchMedia('(max-height:550px)').matches) return;
  const header = sections.get(solo.section).querySelector('h2');
  const fixed = header.offsetHeight + solo.box.offsetHeight - solo.port.offsetHeight;
  const height = Math.max(120, main.clientHeight - fixed - 2);
  solo.port.style.maxHeight = height + 'px';
  solo.plane.style.width = Math.min(solo.port.clientWidth, Math.floor(height * solo.ratio)) + 'px';
}
new ResizeObserver(fit).observe(main);
function comparisonNote() {
  if ([solo,overlay].some(v=>v.view === 'scope/sensor')) return ' Sensor 2027 は別の模擬信号の 15 秒分を表示する。';
  if ((solo.mode || solo.lcd) && solo.key !== overlay.key) return ' 左右の入力信号は異なる。';
  return '';
}
function render() {
  const zoom = Number($('zoom').value);
  const selected = visible();
  const timing = filter === timingTab;
  $('timings').hidden = !timing;
  $('zoom').closest('label').hidden = timing;
  for (const [name, el] of sections) {
    el.hidden = solo ? name !== solo.section : !!filter && name !== filter;
    const compare = el.querySelector('h2 button');
    if (compare) compare.hidden = !!overlay;
  }
  for (const v of views) {
    v.box.hidden = !!solo && v !== solo;
    v.port.style.maxHeight = '';
    v.plane.style.width = zoom ? v.width * zoom + 'px' : '';
    v.plane.style.imageRendering = zoom || v.lcd ? 'pixelated' : 'auto';
    v.toggle.textContent = solo ? '一覧へ' : '拡大';
    v.titleNode.textContent = overlay && solo === v ? solo.title + ' ↔ ' + overlay.title : v.title;
    v.metaNode.textContent = (overlay && solo === v ? difference?.label ?? '境界比較' : v.meta) + ' · ' + v.size;
    v.metrics.hidden = overlay !== null || !v.metrics.querySelector('b').textContent;
    v.noteNode.textContent = difference && solo === v
      ? 'RGB 各成分の差の絶対値を原寸で算出。同じ色の画素は黒で表示する。文字の縁や入力内容の違いも含む。' + comparisonNote()
      : v.note;
  }
  for (const b of nav.children) b.setAttribute('aria-pressed', String(b.value === filter));
  main.toggleAttribute('data-solo', !!solo);
  $('back').hidden = !solo;
  $('prev').hidden = $('swap').hidden = !solo || (overlay ? alternatives().length : selected.length) < 2;
  $('compare').hidden = !overlay;
  $('divider').hidden = !!difference;
  $('difference').setAttribute('aria-pressed', String(!!difference));
  const active = solo ? [solo] : selected;
  $('estimateLabel').textContent = active.length && active.every(v=>v.lcd) ? '更新時間の余裕率' : 'CPU 余裕率の推計';
  const normal = active.some(v => v.fmt && !v.mode && profile);
  $('estimate').hidden = !!overlay || (!timing && !active.some(v => v.lcd ? lcd : v.fmt && (v.mode ? raster : profile)));
  $('rebuild').closest('label').hidden = !normal || !active.some(v=>v.fmt && !v.mode && v.key!=='trace');
  $('rateLabel').textContent = normal ? '更新' : '映像出力';
  $('period').options[0].textContent = normal ? '標準' : '標準（30 Hz）';
  $('period').options[1].textContent = normal ? '約 30 回/秒' : '30 Hz';
  $('period').options[2].textContent = normal ? '約 60 回/秒' : '60 Hz';
  $('period').closest('label').hidden = !normal && !active.some(v => v.mode === 'hd');
  $('status').textContent = solo
    ? (overlay ? difference ? '画素差分' : '境界比較' : solo.title) + ' · Esc で一覧へ'
    : selected.length + ' 画面 · 画像を選択して拡大';
  if (!views.length) $('status').textContent = '描画結果が存在しない。frames を実行して再読み込み。';
  if (timing) $('status').textContent = 'QEMU による描画と集計の推定値 · 連続 60 回';
  fit();
  saveView();
}
function scrollTop() {
  main.scrollTop = 0;
  window.scrollTo(0, 0);
}
function select(v, pair = null, showDiff = !!difference) {
  const prev = solo;
  const left = prev?.port.scrollLeft ?? 0, top = prev?.port.scrollTop ?? 0;
  if (overlay) {
    difference?.canvas.remove();
    difference = null;
    overlay.plane.append(overlay.el);
    prev.plane.classList.remove('overlap','delta','pan');
  }
  solo = v;
  overlay = pair;
  if (pair) {
    v.plane.append(pair.el);
    v.plane.classList.add('overlap');
    if (showDiff) {
      difference = comparePixels(v, pair);
      v.plane.append(difference.canvas);
      v.plane.classList.add('delta');
    }
    for (const [id, choice] of [['left',v],['right',pair]]) {
      const menu = $(id);
      menu.replaceChildren();
      for (const item of views.filter(w => w.section === v.section && w.size === v.size)) {
        menu.add(new Option(item.title, item.file, false, item === choice));
      }
    }
  }
  render();
  if (v) {
    scrollTop();
    v.port.scrollTo(left, top);
    (difference ? $('difference') : pair ? $('divider') : v.toggle).focus({preventScroll:true});
  } else if (prev && !prev.box.closest('section').hidden) {
    prev.toggle.focus({preventScroll:true});
    prev.box.scrollIntoView({block:'nearest'});
  }
}
function alternatives() {
  return views.filter(v => v !== solo && v.section === solo.section && v.size === solo.size);
}
function step(delta) {
  const list = overlay ? alternatives() : visible();
  const next = list[(list.indexOf(overlay ?? solo) + delta + list.length) % list.length];
  if (overlay) select(solo, next);
  else select(next);
}
function tab(name) {
  const b = document.createElement('button');
  const label = name || 'すべて';
  const short = {'高頻度の 3 波形':'高頻度', '可変分割':'分割'}[name];
  b.textContent = label;
  if (short) {
    const regular = document.createElement('span');
    regular.textContent = label;
    const compact = document.createElement('span');
    compact.textContent = short;
    b.setAttribute('aria-label',label);
    b.replaceChildren(regular,compact);
  }
  b.value = name;
  b.onclick = () => { filter = name; select(null); scrollTop(); b.focus({preventScroll:true}); };
  nav.append(b);
}
function drag(plane) {
  const move = e => {
    if (!overlay || difference || !plane.hasPointerCapture(e.pointerId)) return;
    const {left, width} = plane.getBoundingClientRect();
    $('divider').value = String((e.clientX - left) / width * 100);
    $('divider').oninput();
  };
  plane.onpointerdown = e => {
    if (!overlay || difference || e.button !== 0 || !e.isPrimary) return;
    if (e.pointerType === 'touch' && plane.classList.contains('pan')) return;
    plane.setPointerCapture(e.pointerId);
    move(e);
  };
  plane.onpointermove = move;
  plane.onlostpointercapture = () => { if (overlay) saveView(); };
  plane.ondragstart = e => { if (overlay) e.preventDefault(); };
}
async function open() {
  const {items, rev, workspace} = await (await fetch('/catalog.json')).json();
  $('workspace').hidden = workspace === false;
  $('version').textContent = 'ローカル版 · 基準 ' + rev;
  tab('');
  for (const v of items) {
    if (v.file === 'paint.js') continue;
    if (v.file === 'lcd.json') {
      lcd = await (await fetch(v.file)).json();
      $('spiClock').textContent = lcd.spi_mhz;
      continue;
    }
    if (v.file === 'profile.json' || v.file === 'resolution.json') {
      const data = (await (await fetch(v.file)).json()).estimates;
      if (v.file === 'profile.json') profile = data;
      else raster = data;
      continue;
    }
    if (!sections.has(v.section)) {
      const s = document.createElement('section');
      s.innerHTML = '<h2></h2><div class="grid"></div>';
      s.firstChild.textContent = v.section;
      sections.set(v.section, s);
      main.append(s);
      tab(v.section);
    }
    const box = document.createElement('figure');
    box.innerHTML = '<figcaption><b></b><span></span><button>拡大</button></figcaption>' +
      '<div class="viewport"><div class="plane"></div></div>' +
      '<p class="metrics" hidden><b></b><span></span></p><p class="note"></p>';
    const binary = v.file.endsWith('.bin');
    const web = v.file.endsWith('-canvas.json');
    const el = binary ? await pixels(v.file,v.dimensions) : web ? await canvasFrame(v.file) : new Image();
    if (el instanceof Image) {
      el.src = v.file;
      await el.decode();
    } else if (binary) {
      const fields = v.file.slice(0,-4).split('-');
      v.key = fields[0];
      if (fields.at(-1) === '565') {
        v.lcd = fields.slice(0,2).join('_');
        sections.get(v.section).classList.add('lcd');
      } else {
        v.fmt = fields.at(-1);
        v.mode = fields.length===3 ? fields[1] : null;
      }
    }
    const width = el.naturalWidth || el.width, height = el.naturalHeight || el.height;
    const port = box.querySelector('.viewport'), toggle = box.querySelector('button');
    const plane = box.querySelector('.plane');
    const label = v.section + ' ' + v.title + (v.lcd ? ' '+v.dimensions.join(' × ') : '');
    if (binary || web) el.setAttribute('aria-label',label);
    else el.alt = label;
    toggle.setAttribute('aria-label', label + ' の拡大と復元');
    toggle.onclick = () => select(solo ? null : v);
    el.onclick = () => { if (!overlay) select(solo ? null : v); };
    drag(plane);
    plane.append(el);
    sections.get(v.section).lastChild.append(box);
    views.push(Object.assign(v, {
      box, port, plane, toggle, el, width, ratio:width/height, size:width+' × '+height,
      titleNode:box.querySelector('b'), metaNode:box.querySelector('span'),
      metrics:box.querySelector('.metrics'), noteNode:box.querySelector('.note'),
    }));
  }
  for (const [name, section] of sections) {
    const v = views.find(w => w.section === name);
    const pair = views.find(w => w.section === name && w !== v && w.size === v.size);
    if (!pair) continue;
    const b = document.createElement('button');
    b.textContent = '重ねて比較';
    b.onclick = () => {
      const left = solo || v;
      const right = views.find(w => w.section === name && w !== left && w.size === left.size);
      if (right) select(left, right);
    };
    section.firstChild.append(b);
  }
  if (raster) tab(timingTab);
  main.hidden=false;
  restoreView();
  window.addEventListener('hashchange',restoreView);
}
for (const id of ['period','cpi','rebuild']) $(id).onchange = () => { estimates(); fit(); saveView(); };
function updateWork() {
  coreRows(Number($('cpi').value));
  $('warnings').hidden = !$('timings').querySelector('.over');
  saveView();
}
for (const key of ['rate','us']) $(key).oninput = updateWork;
$('resetWork').onclick = () => {
  for (const key of ['rate','us']) $(key).value = $(key).defaultValue;
  updateWork();
};
$('divider').oninput = () => main.style.setProperty('--divider', $('divider').value + '%');
$('divider').onchange = saveView;
$('divider').oninput();
for (const id of ['left','right']) $(id).onchange = () => {
  const v = views.find(w => w.file === $(id).value);
  if (id === 'left') select(v, v === overlay ? solo : overlay);
  else select(v === solo ? overlay : solo, v);
  $(id).focus({preventScroll:true});
};
$('separate').onclick = () => select(solo);
$('difference').onclick = () => select(solo, overlay, !difference);
$('zoom').onchange = render;
$('back').onclick = () => select(null);
$('prev').onclick = () => step(-1);
$('swap').onclick = () => step(1);
$('theme').onclick = () => {
  const light = document.documentElement.classList.toggle('light');
  $('theme').textContent = light ? 'ダーク' : 'ライト';
};
document.addEventListener('keydown', e => {
  if (!solo || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === 'Escape') select(null);
  else if (e.target.matches('input,select')) return;
  else if (['ArrowLeft','ArrowRight'].includes(e.key)) step(e.key === 'ArrowRight' ? 1 : -1);
  else return;
  e.preventDefault();
});
const mode=matchMedia('(display-mode: fullscreen)');
function sync(){
  $('full').textContent=document.fullscreenElement?'全画面を解除':mode.matches?'F11 で解除':'全画面';
  $('full').disabled=mode.matches&&!document.fullscreenElement;
}
$('full').onclick=async()=>{
  try{
    if(document.fullscreenElement) await document.exitFullscreen();
    else if(!mode.matches) await document.documentElement.requestFullscreen();
  }catch{ $('status').textContent='全画面表示を開始できなかった。' }
};
document.addEventListener('fullscreenchange',sync);mode.addEventListener('change',sync);sync();
open().catch(e=>{$('status').textContent='読み込み失敗 '+e.message});
