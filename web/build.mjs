import { copyFileSync, writeFileSync } from 'node:fs';
import { optimize, loader } from './optimize.mjs';

const wasm = optimize(true);
copyFileSync('src/kernel.d.ts', 'dist/kernel.d.ts');
writeFileSync('dist/kernel.js', loader(wasm, true, true));
writeFileSync('dist/geometry.js', loader(optimize(false, true), false, true, true));
