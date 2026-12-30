import { startup } from './frontend.mjs';

// Closed spawn sites specialize to distinct Wasm type indices. The runtime
// still invokes actor_init and actor_receive in a private instance for each.
export function emit(p) {
  const actors = [],
    main = [],
    prints = p.instances.map(() => []);
  let next = 0;
  for (const w of p.writes) {
    if (typeof w === 'string') {
      if (!next) throw Error('E_OUTPUT_ORDER: leading string');
      prints[next - 1].push('stdio.stdout.write(' + JSON.stringify(w) + ');');
    } else {
      if (w !== next++) throw Error('E_OUTPUT_ORDER: expected replies in spawn order');
      prints[w].push('stdio.print(self.total);');
    }
  }
  if (!p.counter && next !== p.instances.length) throw Error('E_OUTPUT_ORDER: missing reply');
  for (const [i, { args }] of p.instances.entries()) {
    const values = [];
    for (const a of args) {
      values[a.slot] = a.value;
      if (a.trace) main.push('stdio.print(' + a.value + ');');
    }
    if (p.guard && values[p.guard.slot] === p.guard.excluded)
      throw Error('E_INIT_FAILURE: statically uninitialized state');
    const expr = startup(
      p,
      (k) => '(' + values[k] + ')',
      (op, a, b) => a + ' ' + op + ' ' + b,
    );
    actors.push(
      'define ' + (p.isolated ? 'isoactor' : 'actor') + ' Child' + i + ' as',
      '  let int total = ' + expr + ';',
      '  receive(ActorMail<int> mail): void {',
      p.counter
        ? '    self.total = self.total + mail.value; stdio.println(self.total);'
        : '    ' + prints[i].join(' '),
      '    return;',
      '  }',
      'end',
    );
    main.push('val ref' + i + ' = spawn Child' + i + '();');
  }
  if (!p.counter) for (const i of p.instances.keys()) main.push('ref' + i + '.send(0);');
  return [...actors, 'pub fnc main(): int {', ...main, 'return 0;', '}'].join('\n');
}
