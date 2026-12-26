'use strict';

// Samples are shared by the numeric table and all three plots.
const DensebenchPlot = (() => {
  const samples = Array.from({length:101}, (_,i) => {
    const displacement = phase => Math.sin(i*.10+phase)*7 + Math.sin(i*.23)*1.2;
    return { time:i/10, input:displacement(0), output:displacement(.8) };
  });

  function ticks(first, last, step) {
    return Array.from({length:last-first+1}, (_,i) => {
      const index=first+i;
      return {
        value:Number((index*step).toFixed(6)),
        major:index%5===0,
        label:index%10===0 || index===first || index===last
      };
    });
  }

  function axes(extent, width, height, em) {
    // Keep 10 subdivisions per labelled interval where space permits.
    const xIntervals = width >= 30*em ? 10 : width >= 15*em ? 5 : 2;
    const decade = 10**Math.floor(Math.log10(extent));
    const compact = extent/decade===2 ? 4 : 5;
    const divisions = height >= 5*em ? 10 : compact;
    return { x:ticks(0,10*xIntervals,1/xIntervals), y:ticks(-divisions,divisions,extent/divisions) };
  }

  // Data is constant in this example. Geometry depends on these five inputs.
  const rendered = new WeakMap();
  function draw(svg, extent) {
    const {width:w,height:h} = svg.getBoundingClientRect();
    if (!w || !h) return;
    const em = parseFloat(getComputedStyle(svg).fontSize);
    const series = svg.dataset.series;
    const key = [series, extent, w, h, em].join('/');
    if (rendered.get(svg) === key) return;
    svg.replaceChildren();
    const left = Math.ceil(em*Math.max(2.6,(String(extent).length+1)*.56+.6));
    const right = w-1.5*em;
    const top = em*.58, bottom = h-1.35*em;
    const px = t => left + (right-left)*t/10;
    const py = d => top + (bottom-top)*(extent-d)/(2*extent);
    const {x,y} = axes(extent,right-left,bottom-top,em);
    function add(tag,attributes,label) {
      const el = document.createElementNS(svg.namespaceURI,tag);
      for (const [key,val] of Object.entries(attributes)) el.setAttribute(key,val);
      if (label!==undefined) el.textContent = label;
      svg.append(el);
    }
    function label(x,y,text,anchor,kind) {
      add('text',{x,y,'text-anchor':anchor,'dominant-baseline':'central',class:kind},text);
    }
    const level = tick => tick.value===0?'axis':tick.major?'major':'minor';
    for (const tick of x) {
      const x = px(tick.value);
      add('line',{x1:x,x2:x,y1:top,y2:bottom,class:level(tick)});
      if (tick.label) label(x,h-.55*em,tick.value,'middle','tick-x');
    }
    for (const tick of y) {
      const y = py(tick.value);
      add('line',{x1:left,x2:right,y1:y,y2:y,class:level(tick)});
      if (tick.label) label(left-.32*em,y,tick.value,'end','tick-y');
    }
    label(.15*em,h-.55*em,'mm','start','unit');
    label(w-.15*em,h-.55*em,'s','end','unit');
    for (const key of ['input','output']) {
      if (series===key || series==='both') {
        const points=samples.map(row=>px(row.time)+','+py(row[key])).join(' ');
        add('polyline',{fill:'none',class:key,points});
      }
    }
    rendered.set(svg,key);
  }
  return { axes, samples, draw };
})();
if (typeof module!=='undefined') module.exports = DensebenchPlot;
