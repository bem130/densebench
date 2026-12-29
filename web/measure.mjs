// One complete page per variant. Sum separately compressed responses.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { gzipSync, brotliCompressSync } from 'node:zlib';
import { build } from 'esbuild';
import assert from 'node:assert/strict';
import * as ts from '../tools/size/reference.ts';
import { optimize, loader } from './optimize.mjs';

const root = '../tools/size/';
const out = root + 'out/';
const html = Buffer.from('<!doctype html><html lang="ja"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>DBDS</title><link rel="stylesheet" href="./app.css"><main></main><script type="module" src="./app.js"></script></html>');
const report = {};

function sizes(assets) {
  const total = encode => assets.reduce((sum, a) => sum + encode(a).length, 0);
  return {
    raw: total(a => a),
    gzip: total(a => gzipSync(a, {level: 9})),
    brotli: total(a => brotliCompressSync(a)),
  };
}

async function page(name, entry, replacement, wasm) {
  const dir = out + name + '/';
  mkdirSync(dir, {recursive: true});
  const bundle = await build({
    entryPoints: [root + entry], format: 'esm', target: 'es2022', bundle: true, minify: true,
    outfile: dir + 'app.js', metafile: true, legalComments: 'none',
    define: {'process.env.NODE_ENV': '"production"'},
    plugins: replacement ? [{name: 'kernel', setup(b) {
      b.onLoad({filter: /kernel\.js$/}, () => ({contents: replacement, loader: 'ts'}));
    }}] : [],
  });
  const js = readFileSync(dir + 'app.js'), css = readFileSync(dir + 'app.css');
  writeFileSync(dir + 'index.html', html);
  if (wasm) writeFileSync(dir + 'core.wasm', wasm);

  // Exclude the library from authoring effort. Count application HTML, JS/JSX and CSS once.
  const own = Object.keys(bundle.metafile.inputs).filter(path =>
    path.startsWith(root) && !path.includes('node_modules/'));
  assert(own.includes(root + entry));
  const app = html.length + own.reduce((sum, path) =>
    sum + Buffer.byteLength(readFileSync(path, 'utf8').replaceAll('\r\n', '\n')), 0);
  report[name] = {
    app, html: html.length, js: js.length, css: css.length, wasm: wasm?.length ?? 0,
    ...sizes([html, js, css, ...(wasm ? [wasm] : [])]),
  };
}

function verify(wasm) {
  const {exports: rs} = new WebAssembly.Instance(new WebAssembly.Module(wasm), {m: Math});
  for (const [lo, hi, log] of [[1,1,true],[1,1000,true],[-512,512,false],[1,1000,false],
    [-2147483648,-2147483640,false],[2147483640,2147483647,true]]) {
    for (let v = lo; v <= hi; v++) {
      const p = ts.position(lo, hi, v, log);
      assert(Math.abs(rs.p(lo, hi, v, log) - p) < 1e-12);
      assert.equal(rs.a(lo, hi, p, log), v);
      assert.equal(ts.at(lo, hi, p, log), v);
      assert.equal(rs.b(lo, hi, v), ts.buttons(lo, hi, v));
      for (const d of [-1,0,1]) assert.equal(rs.u(lo,hi,v,d,hi), ts.change(lo,hi,v,d,hi));
    }
  }
}

await page('native', 'native.js');
await page('typescript', 'dbds.js', readFileSync(root + 'reference.ts', 'utf8'));
for (const host of [false, true]) {
  const wasm = host ? readFileSync('../target/size/shared.wasm') : optimize(false);
  verify(wasm);
  const label = host ? 'shared' : 'standalone';
  await page(label, 'dbds.js', loader(wasm, host, false), wasm);
  if (host) await page('shared-inline', 'dbds.js');
  else await page('standalone-inline', 'dbds.js', loader(wasm, host, true));
}
await page('noui', 'noui.js');
await page('radix', 'radix.jsx');
console.table(report);
writeFileSync(out + 'sizes.json', JSON.stringify(report, null, 2) + '\n');
