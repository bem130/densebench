import { create, mountSlider } from '../../web/dist/index.js';
import '../../web/slider.css';

const result = create({min: 1, max: 100, value: 50, scale:'linear'});
if (result.ok) mountSlider(document.querySelector('main'), result.state, '幅');
