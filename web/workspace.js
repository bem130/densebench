import {mountSplit} from './dist/split.js';

const get = selector => document.querySelector(selector);
const files = get('#files'), editor = get('textarea');
const items = [
  ['notes.md', '# Densebench Design System\n\n境界をドラッグして分割比率を調整する。\n見出しのドラッグで配置を変更する。'],
  ['data.csv', 'x,y\n1,4\n2,8\n3,16'],
  ['settings.json', '{"direction":"auto","theme":"dark"}'],
];
let current = 0;
function reflect() {
  const value = editor.value;
  items[current][1] = value;
  const md = items[current][0].endsWith('.md');
  get('#preview').replaceChildren(...value.split('\n').map(line=>{
    const heading=md && /^(#{1,2}) (.+)$/.exec(line);
    const el=document.createElement(heading?'h'+heading[1].length:'div');
    el.textContent=heading?heading[2]:(line || '\u00a0');
    return el;
  }));
  get('#stats').textContent = items[current][0] + '\n' + value.split('\n').length + ' 行\n'
    + new TextEncoder().encode(value).length + ' B';
}
function open(i) {
  current = i;
  Array.from(files.children).forEach((el,n)=>el.setAttribute('aria-current',String(n===i)));
  editor.value = items[i][1];
  reflect();
}
items.forEach(([name],i)=>{
  const b = document.createElement('button');
  b.textContent = name;
  b.onclick = ()=>open(i);
  files.append(b);
});
editor.oninput = reflect;
const main = mountSplit(get('main'),[
  {title:'ファイル',content:files,weight:2,rowWeight:1,minimumWidth:132,minimumHeight:100},
  {title:'編集',content:editor,weight:5,rowWeight:3,minimumWidth:230,minimumHeight:110},
  {title:'詳細',content:get('#inspection'),weight:3,rowWeight:2,minimumWidth:170,minimumHeight:140},
]);
const detail = mountSplit(get('#inspection'),[
  {title:'内容',content:get('#preview'),weight:3,minimumWidth:138,minimumHeight:78},
  {title:'情報',content:get('#stats'),minimumWidth:112,minimumHeight:86},
]);
open(0);
const direction = get('nav select');
direction.onchange = ()=>main.setDirection(direction.value);
get('#reset').onclick = ()=>{main.reset();detail.reset();direction.value='auto';};
get('#theme').onclick = ()=>{
  const d=document.documentElement.dataset;
  d.theme=d.theme==='light'?'dark':'light';
  get('#theme').textContent=d.theme==='light'?'ダーク':'ライト';
};
get('#scale').onchange=e=>{document.documentElement.style.fontSize=e.target.value;};
const mode=matchMedia('(display-mode: fullscreen)'), full=get('#full');
function syncFull(){
  full.textContent=document.fullscreenElement?'復元':mode.matches?'F11 で解除':'全画面';
  full.disabled=!document.fullscreenElement && (mode.matches || !document.fullscreenEnabled);
}
full.onclick=async()=>{
  try {
    if(document.fullscreenElement) await document.exitFullscreen();
    else if(!mode.matches) await document.documentElement.requestFullscreen();
    full.title='';
  } catch {
    full.title='ブラウザーが全画面への切り替えを許可しなかった。';
  } finally {syncFull();}
};
document.addEventListener('fullscreenchange',syncFull);
mode.addEventListener('change',syncFull);
syncFull();
