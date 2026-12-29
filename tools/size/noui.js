import noUiSlider from 'nouislider';
import 'nouislider/dist/nouislider.css';
import {row} from './row.js';
const {slot,show,connect}=row();
const rail=noUiSlider.create(slot,{start:[50],step:1,range:{min:1,max:100},handleAttributes:[{'aria-label':'幅'}]});
rail.on('update',(_,i,values)=>show(values[i]));
connect(n=>rail.set(n));
