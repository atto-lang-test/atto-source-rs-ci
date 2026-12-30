// Local CLI smoke host for the compiler's own trusted test artifact.
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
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
        exports.actor_init(type, ...values);
        actors.push(exports);
        return actors.length - 1;
      },
      actor_send(ref, n) {
        if (child || !actors[ref] || pending.length >= 2) throw Error('send');
        pending.push([ref, n]);
      },
    },
  }).exports;
}
create(false).main();
for (const [ref, n] of pending) actors[ref].actor_receive(0, n, 0n);
