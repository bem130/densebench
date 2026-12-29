import { ratio, columns as preferColumns, solve } from './geometry.js';

export type Direction = 'auto' | 'columns' | 'rows';
export type Panel = Readonly<{
  title: string; content: HTMLElement; weight?: number; rowWeight?: number;
  minimumWidth?: number; minimumHeight?: number;
}>;
export type Options = Readonly<{
  direction?: Direction; minimum?: number; gap?: number; headers?: boolean;
  resize?: boolean; reorder?: boolean; maximize?: boolean;
}>;
const bounded = (n: number, min = 0) => Number.isInteger(n) && n >= min && n <= 65535;
const button = (text: string, title: string, action: () => void) => {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = text;
  b.title = title;
  b.setAttribute('aria-label', title);
  b.onclick = action;
  return b;
};

/** 親の内容領域を分割する。子の内容は DOM を作り直さずに入れ替える。 */
export function mountSplit(host: HTMLElement, panels: readonly Panel[], options: Options = {}) {
  const n = panels.length, gap = options.gap ?? 6, min = options.minimum ?? 24;
  const initial = panels.map(p => p.weight ?? 1);
  const initialRows = panels.map(p => p.rowWeight ?? p.weight ?? 1);
  const widths = panels.map(p => Math.max(min,p.minimumWidth ?? 0));
  const heights = panels.map(p => Math.max(min,p.minimumHeight ?? 0));
  if (!bounded(n,1) || !bounded(gap) || !bounded(min) || initial.some(w => !bounded(w,1))
      || initialRows.some(w => !bounded(w,1)) || panels.some(p =>
        !bounded(p.minimumWidth ?? 0) || !bounded(p.minimumHeight ?? 0))
      || new Set(panels.map(p => p.content)).size !== n) throw new RangeError('Invalid split');
  const sum = (a:number[])=>a.reduce((x,y)=>x+y,0);
  const required = (sizes:number[])=>Math.min(65536,sum(sizes)+gap*(n-1));
  const cw=required(widths), ch=heights.reduce((a,b)=>Math.max(a,b));
  const rw=widths.reduce((a,b)=>Math.max(a,b)), rh=required(heights);
  const horizontal = initial.slice(), vertical = initialRows.slice();
  const input = new Uint32Array(n), output = new Uint32Array(n);
  const order = panels.map((_, i) => i);
  const root = document.createElement('div');
  root.className = 'dbds-split';
  let direction = options.direction ?? 'auto';
  let columns = true, length = 0, full = -1;
  const weights = () => columns ? horizontal : vertical;
  let cancel = () => {};
  const headers = options.headers ?? true;
  const movable = options.reorder !== false && n > 1;
  const resizable = options.resize !== false && gap > 0;
  const valid = (id: number) => Number.isInteger(id) && id >= 0 && id < n;

  function swap(a: number, b: number) {
    if (valid(a) && valid(b) && a !== b) {
      cancel();
      [order[a], order[b]] = [order[b]!, order[a]!];
      render();
    }
  }
  function maximize(id = -1) {
    if (id === -1 || valid(id)) { cancel(); full = id; render(); }
  }
  function setDirection(value: Direction) {
    cancel();
    direction = value;
    layout(root.clientWidth,root.clientHeight);
  }
  function reset() {
    cancel();
    initial.forEach((v,i) => { horizontal[i]=v; vertical[i]=initialRows[i]!; order[i]=i; });
    full = -1;
    setDirection(options.direction ?? 'auto');
  }
  function resize(i: number, delta: number, origin = weights()) {
    if (!resizable || !valid(i) || i === n-1 || full !== -1 || !Number.isFinite(delta)) return;
    tracks(i,Math.round(Math.max(-length,Math.min(delta,length))),origin);
  }
  function capture(el: HTMLElement, event: PointerEvent, move: (e:PointerEvent)=>void,
                   finish: (e:PointerEvent)=>void, undo:()=>void) {
    if (event.button !== 0 || !event.isPrimary) return;
    cancel();
    const id = event.pointerId;
    el.focus({preventScroll:true});
    el.setPointerCapture(id);
    const done = () => {
      cancel = () => {};
      el.onpointermove = el.onpointerup = el.onlostpointercapture = el.onpointercancel = null;
      if (el.hasPointerCapture(id)) el.releasePointerCapture(id);
      root.removeEventListener('keydown',escape,true);
      root.removeAttribute('data-drag');
    };
    cancel = () => { done(); undo(); };
    const escape = (e:KeyboardEvent) => {
      if (e.key==='Escape') {e.stopPropagation(); cancel();}
    };
    root.setAttribute('data-drag','');
    root.addEventListener('keydown',escape,true);
    el.onpointermove = e => { if(e.pointerId===id) move(e); };
    el.onpointerup = e => { if(e.pointerId===id) { done(); finish(e); } };
    el.onlostpointercapture = el.onpointercancel = e => { if(e.pointerId===id) cancel(); };
  }
  const panes = panels.map(({content,title},id) => {
    const pane = document.createElement('section');
    pane.className = 'dbds-pane';
    pane.setAttribute('aria-label',title);
    const head = document.createElement('header');
    const grip = document.createElement('span');
    grip.textContent = title;
    head.append(grip);
    if (movable) {
      grip.tabIndex = -1;
      grip.className = 'dbds-grip';
      grip.onpointerdown = e => {
        if (full !== -1) return;
        const target = (p:PointerEvent) => {
          const hit = document.elementFromPoint(p.clientX,p.clientY);
          return panes.findIndex(v => v.pane.contains(hit));
        };
        const mark = (dest: number) => panes.forEach(({pane},i) =>
          pane.toggleAttribute('data-drop', i===dest && dest!==id));
        capture(grip,e,p => mark(target(p)),p => {
          mark(-1);
          swap(order.indexOf(id),order.indexOf(target(p)));
        },() => mark(-1));
      };
      const select = document.createElement('select');
      select.setAttribute('aria-label',title+'の配置先');
      for (let i=0;i<n;i++) select.add(new Option(String(i+1), String(i)));
      select.onchange = () => swap(order.indexOf(id),select.selectedIndex);
      head.append(select);
    }
    const max = button('□',title+'の最大化',()=>maximize(full===id ? -1 : id));
    if (options.maximize !== false && n>1) head.append(max);
    if (headers) pane.append(head);
    const body = document.createElement('div');
    body.className = 'dbds-body';
    body.append(content);
    pane.append(body);
    root.append(pane);
    return {pane,head,max,title};
  });
  const bars = order.slice(1).map((_, i) => {
    const bar = document.createElement('div');
    bar.className = 'dbds-divider';
    bar.setAttribute('role','separator');
    bar.setAttribute('aria-label','境界 '+(i+1));
    if (resizable) {
      bar.tabIndex = 0;
      bar.onpointerdown = e => {
        const start = columns ? e.clientX : e.clientY, origin=weights().slice();
        const move = (p:PointerEvent) => resize(i,(columns?p.clientX:p.clientY)-start,origin);
        capture(bar,e,move,move,()=>tracks(n,0,origin));
      };
      bar.onkeydown = e => {
        const step = e.shiftKey ? 1 : 8;
        const [less,more] = columns ? ['ArrowLeft','ArrowRight'] : ['ArrowUp','ArrowDown'];
        const delta = e.key===less ? -step : e.key===more ? step
          : e.key==='Home' ? -length : e.key==='End' ? length : 0;
        if (delta) { e.preventDefault();e.stopPropagation();resize(i,delta); }
      };
    }
    root.append(bar);
    return bar;
  });
  function tracks(drag=n,delta=0,origin=weights()) {
    const minima=columns ? widths : heights;
    for (let i=0;i<n;i++) input[i]=origin[i]! | (minima[order[i]!]!<<16);
    const width=solve(input,output,length,gap,drag,delta);
    const values=weights();
    let stop = 0, css = '';
    for (let i=0;i<n && full===-1;i++) {
      const packed=output[i]!, size=packed&65535;
      values[i]=packed>>>16;
      stop+=size;
      css += size+'px ';
      if (i<n-1) {
        css += width+'px ';
        if (resizable) bars[i]!.setAttribute('aria-valuenow',String(Math.round(stop*100/Math.max(length,1))));
        stop+=width;
      }
    }
    root.style.gridTemplateColumns = columns && full===-1 ? css : 'minmax(0,1fr)';
    root.style.gridTemplateRows = !columns && full===-1 ? css : 'minmax(0,1fr)';
  }
  function render() {
    root.dataset.axis = columns ? 'columns':'rows';
    order.forEach((id,slot) => {
      const {pane,max,head,title} = panes[id]!;
      pane.hidden = full!==-1 && full!==id;
      pane.style.order = String(2*slot);
      const select = head.querySelector('select');
      if(select) {select.selectedIndex=slot;select.hidden=full!==-1;}
      max.textContent = full===id ? '↙' : '□';
      max.title = title+(full===id?'の復元':'の最大化');
      max.setAttribute('aria-label',max.title);
    });
    bars.forEach((bar,i) => {
      bar.hidden=full!==-1;
      bar.style.order=String(2*i+1);
      bar.setAttribute('aria-orientation',columns?'vertical':'horizontal');
    });
    tracks();
  }
  function layout(width:number,height:number) {
    const w=Math.min(65535,Math.round(width)), h=Math.min(65535,Math.round(height));
    const axis = direction==='auto' ? !!preferColumns(w,h,cw,ch,rw,rh) : direction==='columns';
    const extent = axis?w:h;
    if(axis!==columns || length!==extent) cancel();
    columns=axis;
    length=extent;
    render();
  }
  root.toggleAttribute('data-resize',resizable);
  host.append(root);
  layout(root.clientWidth,root.clientHeight);
  const observer = new ResizeObserver(([entry])=>{
    if(entry) layout(entry.contentRect.width,entry.contentRect.height);
  });
  observer.observe(root);
  return {root,swap,resize,maximize,setDirection,reset,
    state:()=>{
      let prefix=0;
      const total=sum(weights());
      return {direction,columns,order:order.slice(),cuts:weights().map(w=>ratio(prefix+=w,total)),
        columnWeights:horizontal.slice(),rowWeights:vertical.slice(),maximized:full};
    },
    dispose:()=>{cancel();observer.disconnect();root.remove();}};
}
