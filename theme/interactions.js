// Keep the desktop preference when the contents panel becomes an overlay.
(() => {
  const wide = matchMedia('(min-width: 1080px)');
  const toggle = document.getElementById('mdbook-sidebar-toggle-anchor');
  if (!toggle) return;
  let desktop = wide.matches ? toggle.checked : true;
  try {
    if (!wide.matches) desktop = localStorage.getItem('mdbook-sidebar') !== 'hidden';
  } catch {}
  wide.onchange = () => {
    if (!wide.matches) desktop = toggle.checked;
    if (toggle.checked !== (wide.matches && desktop))
      document.getElementById('mdbook-sidebar-toggle').click();
    try { localStorage.setItem('mdbook-sidebar', desktop ? 'visible' : 'hidden'); } catch {}
  };
})();

for (const figure of document.querySelectorAll('.db-scale')) {
  const input = figure.querySelector('input');
  const rail = figure.querySelector('.db-rail');
  const track = rail.querySelector('.db-track');
  const thumb = rail.querySelector('.db-thumb');
  const ticks = rail.querySelectorAll('span');
  const clamp = (x, lo, hi) => Math.max(lo,Math.min(hi,x));
  const percent = x => Number((100 * 10 ** x).toPrecision(5));
  // One unit is a factor of ten. The ordinary interval is [-1, 1].
  let value = 0, exact = 100, low = -1, high = 1, unit, offset, pointer, frame;
  figure.hidden = false;

  function paint() {
    const place = x => (offset + (x-low)*unit) + 'px';
    track.style.left = place(low);
    track.style.width = (high-low)*unit + 'px';
    thumb.style.left = place(value);
    ticks.forEach((tick,i) => {
      const x = low+(high-low)*i/2;
      tick.style.left = place(x);
      tick.textContent = percent(x)+'%';
    });
    rail.setAttribute('aria-valuenow',exact);
    if (document.activeElement !== input) input.value = exact;
  }
  function center(x, number = percent(clamp(x,-3,3))) {
    value = clamp(x,-3,3);
    exact = number;
    low = Math.abs(value)<=1 ? -1 : clamp(value-1,-3,1);
    high = low+2;
    unit = Math.min(rail.clientWidth/2,parseFloat(getComputedStyle(rail).fontSize)*9);
    offset = rail.clientWidth/2-unit;
    paint();
  }
  function stop(cancel=false) {
    if (!pointer) return;
    const {id,original,number} = pointer;
    pointer = null;
    cancelAnimationFrame(frame);
    if (rail.hasPointerCapture(id)) rail.releasePointerCapture(id);
    if (cancel) center(original,number);
    else if (Math.abs(value)<=1 || rail.clientWidth < offset+(high-low)*unit) center(value,exact);
  }
  function advance(time) {
    const dt = clamp(time-pointer.time,0,50)/1000;
    pointer.time = time;
    const x = (pointer.clientX - rail.getBoundingClientRect().left - offset)/unit + low;
    // Expanding at either end keeps every existing graduation in place.
    if (x<=low && low>=-2 && offset>=unit) {
      low--;
      offset-=unit;
    }
    if (x>=high && high<=2 && rail.clientWidth-offset>=(high-low+1)*unit) high++;
    value = clamp(x,low,high);
    const leftRoom = low>=-2 && offset>=unit;
    const rightRoom = high<=2 && rail.clientWidth-offset>=(high-low+1)*unit;
    const speed = (rightRoom ? 0 : clamp(1-(high-value)/.12,0,1))
                - (leftRoom ? 0 : clamp(1-(value-low)/.12,0,1));
    const delta = clamp(speed*dt,-3-low,3-high);
    low+=delta;
    high+=delta;
    value+=delta;
    exact = percent(value);
    paint();
    frame = requestAnimationFrame(advance);
  }
  rail.onpointerdown = e => {
    if (e.button || pointer) return;
    rail.focus();
    pointer = {id:e.pointerId,original:value,number:exact,clientX:e.clientX,time:performance.now()};
    rail.setPointerCapture(e.pointerId);
    advance(pointer.time);
  };
  rail.onpointermove = e => { if (pointer?.id===e.pointerId) pointer.clientX=e.clientX; };
  rail.onpointerup = e => { if (pointer?.id===e.pointerId) stop(); };
  rail.onpointercancel = rail.onlostpointercapture = e => { if (pointer?.id===e.pointerId) stop(true); };
  rail.onkeydown = e => {
    if (e.key==='Escape') return stop(true);
    const next = {ArrowLeft:value-.01,ArrowDown:value-.01,ArrowRight:value+.01,
      ArrowUp:value+.01,Home:-3,End:3};
    if (Object.hasOwn(next,e.key) && !pointer) {
      e.preventDefault();
      center(next[e.key]);
    }
  };
  input.onkeydown = e => {
    if (e.key==='Escape') input.value=exact;
    if (['Enter','Escape'].includes(e.key)) input.blur();
  };
  input.onchange = () => {
    if (input.value && input.reportValidity()) center(Math.log10(input.valueAsNumber/100),input.valueAsNumber);
    input.value = exact;
  };
  figure.querySelector('button').onclick = () => center(0);
  new ResizeObserver(() => { if (!pointer) center(value,exact); }).observe(rail);
  center(0);
}
