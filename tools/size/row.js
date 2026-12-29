import './row.css';
export function row() {
  const main = document.querySelector('main');
  main.innerHTML = '幅<input aria-label="幅" type="number" min="1" max="100" required><button aria-label="幅を減らす">◀</button><div class="rail"></div><button aria-label="幅を増やす">▶</button>';
  const [field,left,slot,right] = main.children;
  let value = 50;
  function show(n) {
    if (Number.isInteger(n) && 1 <= n && n <= 100) value=n;
    field.value=value;
    left.disabled=value===1;
    right.disabled=value===100;
    return value;
  }
  function connect(send) {
    left.onclick=()=>send(show(value-1));
    right.onclick=()=>send(show(value+1));
    field.onchange=()=>send(show(field.valueAsNumber));
    field.onkeydown=e=>{
      if(e.key==='Enter') field.onchange();
      if(e.key==='Escape') show(value);
    };
    send(show(value));
  }
  return {slot,show,connect};
}
