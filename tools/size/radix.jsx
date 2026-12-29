import React, {useState} from 'react';
import {createRoot} from 'react-dom/client';
import * as Slider from '@radix-ui/react-slider';
import './row.css';
import './radix.css';

function App() {
  const [n,set]=useState(50);
  const [draft,edit]=useState('50');
  function choose(v) {
    const value = Number.isInteger(v) && v>=1 && v<=100 ? v : n;
    set(value);
    edit(String(value));
  }
  return <>幅<input aria-label="幅" type="number" min="1" max="100" required value={draft}
    onChange={e=>edit(e.target.value)} onBlur={()=>choose(+draft)}
    onKeyDown={e=>{if(e.key==='Enter') choose(+draft); if(e.key==='Escape') choose(n)}}/>
    <button aria-label="幅を減らす" disabled={n===1} onClick={()=>choose(n-1)}>◀</button>
    <Slider.Root className="rail" min={1} max={100} step={1} value={[n]} onValueChange={([v])=>choose(v)}>
      <Slider.Track className="track"/><Slider.Thumb className="thumb" aria-label="幅"/>
    </Slider.Root>
    <button aria-label="幅を増やす" disabled={n===100} onClick={()=>choose(n+1)}>▶</button></>;
}
createRoot(document.querySelector('main')).render(<App/>);
