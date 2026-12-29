import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import binaryen from 'binaryen';

const out = '../target/size';
export function optimize(host, layout = false) {
  mkdirSync(out, { recursive:true });
  const args = ['build','--locked','--manifest-path','../crates/wasm/Cargo.toml',
    '--target-dir','../target/size','--target','wasm32-unknown-unknown','--release'];
  if (host) args.push('--features','host-math');
  if (layout) args.push('--features','layout');
  execFileSync('cargo', args, {stdio:'inherit'});
  const input = readFileSync('../target/size/wasm32-unknown-unknown/release/densebench_wasm.wasm');
  const module = binaryen.readBinary(input);
  for (const name of ['memory','__data_end','__heap_base']) {
    if (module.getExport(name)) module.removeExport(name);
  }
  const path = out + (layout ? '/layout.wasm' : host ? '/shared.wasm' : '/standalone.wasm');
  writeFileSync(path, module.emitBinary());
  module.dispose();
  execFileSync(process.execPath, ['node_modules/binaryen/bin/wasm-opt',path,
    '-Oz','--converge','--enable-nontrapping-float-to-int','--enable-sign-ext','--enable-bulk-memory','--strip-debug','--strip-producers',
    '--strip-target-features','--remove-unused-module-elements','-o',path], {stdio:'inherit'});
  const wasm = readFileSync(path);
  console.log(path, input.length, '->', wasm.length);
  return wasm;
}

export function loader(wasm, host, inline, layout = false) {
  const imports = host ? ',{m:Math}' : '';
  const prefix = 'export const {u:change,b:buttons,p:position,a:at}=';
  if (inline) {
    const bytes = `Uint8Array.from(atob('${wasm.toString('base64')}'),c=>c.charCodeAt(0))`;
    if (layout) {
      // All panels use a single module. The host transfers two packed numbers per slot.
      return `let input,output;
export const {r:ratio,c:columns,a:arrange}=new WebAssembly.Instance(new WebAssembly.Module(${bytes}),
  {g:{read:i=>input[i],write:(i,v)=>{output[i]=v}}}).exports;
export function solve(src,dst,length,gap,slot,delta) {
  input=src; output=dst;
  try {return arrange(length,src.length,gap,slot,delta)}
  finally {input=output=null}
}\n`;
    }
    return prefix + `new WebAssembly.Instance(new WebAssembly.Module(${bytes})${imports}).exports;\n`;
  }
  return prefix + `(await WebAssembly.instantiateStreaming(fetch(new URL('core.wasm',import.meta.url))${imports})).instance.exports;\n`;
}
