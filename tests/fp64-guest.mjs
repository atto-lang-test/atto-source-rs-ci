import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,readFileSync,rmSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
export const backend=process.env.ATTO_LLVM?'LLVM':'WASM';
const native=backend==='LLVM';
const compiler=resolve(process.env.ATTO_LLVM||process.env.ATTOC||'target/debug/attoc');
export function runGuest(dir,source,expected,diagnostic){
 const input=join(dir,'guest.atto'),out=join(dir,native?'guest.ll':'guest.wasm');
 writeFileSync(input,source);rmSync(out,{force:true});
 const p=spawnSync(compiler,[input,'-o',out,...(native?['--emit-llvm']:[])],{encoding:'utf8',timeout:30000});
 assert.ifError(p.error);assert.equal(p.signal,null);
 if(diagnostic){
   assert.notEqual(p.status,0,p.stderr);assert.ok(p.stderr.includes(diagnostic),p.stderr);
   assert.ok(!existsSync(out));return;
 }
 assert.equal(p.status,0,p.stderr);
 if(native){
   const ir=readFileSync(out,'utf8');
   assert.match(ir,/alloca \[\d+ x double\]/);
   assert.doesNotMatch(ir,/\bfast\b/);
   for(const opt of ['-O0','-O2']){
     const exe=join(dir,'native');
     rmSync(exe,{force:true});
     const cc=spawnSync('clang',[opt,'-Wno-override-module',out,'-o',exe],{encoding:'utf8',timeout:30000});
     assert.ifError(cc.error);assert.equal(cc.status,0,cc.stderr);
     const result=spawnSync(exe,[],{encoding:'utf8',timeout:5000});
     assert.ifError(result.error);assert.equal(result.signal,null);
     assert.equal(result.status,expected,result.stderr);
   }
   return;
 }
 const bytes=readFileSync(out);assert.ok(WebAssembly.validate(bytes));
 const mod=new WebAssembly.Module(bytes);assert.deepEqual(WebAssembly.Module.imports(mod),[]);
 const guest=new WebAssembly.Instance(mod,{});assert.equal(guest.exports.main(),BigInt(expected));
 if(guest.exports.panic_code)assert.equal(guest.exports.panic_code.value,0);
}
