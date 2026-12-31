// Host for the rs backend: runs an attoc Wasm module's `main` and prints the
// value it returns. Every import traps, because a guest program for a shared
// unit must not need the host.
import fs from 'node:fs';
const module = await WebAssembly.compile(fs.readFileSync(process.argv[2]));
const imports = {};
for (const { module: from, name, kind } of WebAssembly.Module.imports(module)) {
  if (kind !== 'function') throw new Error(`unsupported ${kind} import ${from}.${name}`);
  (imports[from] ??= {})[name] = () => { throw new Error(`guest called host import ${from}.${name}`); };
}
const { exports } = await WebAssembly.instantiate(module, imports);
console.log(String(exports.main()));
