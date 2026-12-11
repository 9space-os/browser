// SPDX-License-Identifier: MIT
// tests/wasm.rc (servoshot, pages/wasm.html) and tests/jswasm.rc (jsrun: SpiderMonkey alone, on
// every machine): WebAssembly on 9space (mozjs: traps through APE's notes, memories as segments
// without access past their length: faults there are the out-of-bounds traps)
var nfail = 0;
function t(n, f, want){ var v; try { v = String(f()); } catch(e) { v = 'throws ' + e.constructor.name; }
  if(v == want) console.log('wasm ok ' + n); else { nfail++; console.log('wasm FAIL ' + n + ': ' + v + ', want ' + want); } }
var bytes = new Uint8Array([0,97,115,109,1,0,0,0,1,20,4,96,2,127,127,1,127,96,0,0,96,1,127,1,127,96,2,127,127,0,3,9,8,0,1,2,2,3,2,0,2,5,4,1,1,1,4,7,64,9,3,109,101,109,2,0,3,97,100,100,0,0,4,116,114,97,112,0,1,4,108,111,97,100,0,2,7,108,111,97,100,111,102,102,0,3,5,115,116,111,114,101,0,4,4,103,114,111,119,0,5,3,100,105,118,0,6,3,114,101,99,0,7,10,64,8,7,0,32,0,32,1,106,11,3,0,0,11,7,0,32,0,40,2,0,11,7,0,32,0,40,2,100,11,9,0,32,0,32,1,54,2,0,11,6,0,32,0,64,0,11,7,0,32,0,32,1,109,11,9,0,32,0,65,1,106,16,7,11,0,13,4,110,97,109,101,1,6,1,7,3,114,101,99]);
var i;
t('typeof', () => typeof WebAssembly, 'object');
t('instantiate', () => { i = new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports; return 'ok'; }, 'ok');
t('add 2 40', () => i.add(2, 40), '42');
t('unreachable traps', () => i.trap(), 'throws RuntimeError');
t('store/load 8', () => { i.store(8, 1234); return i.load(8); }, '1234');
t('load the last word', () => i.load(65532), '0');
t('load at the length traps', () => i.load(65536), 'throws RuntimeError');
t('load with offset past the end traps', () => i.loadoff(65500), 'throws RuntimeError');
t('load reaching past the end traps', () => i.load(65533), 'throws RuntimeError');
t('load at -1 traps', () => i.load(-1), 'throws RuntimeError');
t('div by 0 traps', () => i.div(7, 0), 'throws RuntimeError');
t('grow 1', () => i.grow(1), '1');
t('load at the old length after grow', () => i.load(65536), '0');
t('store/load the new last word', () => { i.store(131068, 99); return i.load(131068); }, '99');
t('load at the new length traps', () => i.load(131072), 'throws RuntimeError');
t('load reaching past the new end traps', () => i.load(131069), 'throws RuntimeError');
t('grow past the maximum fails', () => i.grow(10), '-1');
t('deep recursion', () => i.rec(0), 'throws InternalError');
t('add after the traps', () => i.add(1, 1), '2');
console.log('wasm done ' + nfail + ' failed');
if (typeof document !== 'undefined') document.title = 'done';
