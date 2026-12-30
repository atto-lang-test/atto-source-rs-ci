// Local CLI smoke host for the compiler's own trusted test artifact.
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
const limit = process.argv[3] === '--restart=16' ? 16 : 0;
const actors = [],
  pending = [];
function create(child) {
  return new WebAssembly.Instance(module, {
    atto: {
      print_i64(n) {
        process.stdout.write(String(n));
      },
      actor_spawn_init(type, ...values) {
        if (child || type !== 0 || values.length !== 2 || actors.length >= 2) throw Error('spawn');
        const exports = create(true);
        try { exports.actor_init(type, ...values); }
        catch (error) {
          if (error instanceof WebAssembly.RuntimeError && exports.panic_code.value === 1)
            throw Error('integer overflow');
          throw error;
        }
        actors.push({ exports, snapshot: limit ? values : null, seq: 0n, restarts: 0 });
        return actors.length - 1;
      },
      actor_send(ref, n) {
        if (child || !actors[ref] || pending.length >= 128) throw Error('send');
        pending.push([ref, n]);
      },
    },
  }).exports;
}
create(false).main();
for (const [ref, n] of pending) {
  const a = actors[ref];
  try {
    a.exports.actor_receive(0, n, a.seq++);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError) || a.exports.panic_code.value !== 1) throw error;
    if (a.restarts >= limit) throw Error('integer overflow');
    a.exports = create(true);
    a.exports.actor_init(0, ...a.snapshot);
    a.seq = 0n;
    if (++a.restarts === limit) a.snapshot = null;
  }
}
