import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile, readdir, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { createCompiler } from '../src/compiler.js';
import { guestImports } from '../src/guest.js';
import { ASSETS } from '../../.github/scripts/package-playground.mjs';

const root = new URL('../', import.meta.url);
const read = path => readFile(new URL(path, root), 'utf8');
const labs = JSON.parse(await read('tests/lab-cases.json'));
const catalog = JSON.parse(await read('pattern-catalog.json'));
const patterns = new Map(catalog.groups.flatMap(group => group.patterns.map(p => ['patterns/' + p.id, p])));
const repairs = catalog.browser_repairs.map(id => 'patterns/' + id);
const compiler = await createCompiler(await readFile(new URL('public/atto_compiler.wasm', root)));

test('picker, deployment and browser cases agree', async () => {
  const app = await read('src/app.js');
  const html = await read('index.html');
  assert.deepEqual((await readdir(new URL('examples/labs/', root))).sort(),
    Object.keys(labs).map(key => key.slice(5) + '.atto').sort());
  assert.equal(new Set(repairs).size, 20);
  assert.equal(Object.keys(labs).length, 31);
  for (const key of catalog.browser_repairs) assert.ok(catalog.requalification.structured_rejections.includes(key));
  assert.deepEqual(JSON.parse(app.match(/const LABS = new Set\((.*)\);/)[1]), Object.keys(labs));
  assert.ok(app.includes('LABS.has(selector.value) || PATTERN_EXAMPLES.has(selector.value)'));
  for (const key of [...Object.keys(labs), ...patterns.keys()]) {
    assert.equal(html.split('value="' + key + '"').length, 2, key);
    assert.ok(ASSETS.includes('examples/' + key + '.atto'), key);
  }
});

async function execute(bytes, expected, stdout = '') {
  const module = await WebAssembly.compile(bytes);
  const output = { text: '', truncated: false };
  const { imports, bind } = guestImports(module, output);
  const instance = await WebAssembly.instantiate(module, imports);
  bind(instance);
  assert.equal(instance.exports.main(), BigInt(expected));
  assert.equal(output.text, stdout);
  assert.equal(output.truncated, false);
}

for (const key of [...Object.keys(labs), ...patterns.keys()]) {
  test(key + ' executes as a file and a project', async t => {
    const path = 'examples/' + key + '.atto';
    const source = await read(path);
    const expected = labs[key] ?? patterns.get(key).expected;
    const stdout = patterns.get(key)?.stdout ?? '';
    // Execute the input change shown to the learner. Never edit a comment
    // or replace a second occurrence silently.
    const hint = source.match(/^\/\/ Expect (-?\d+)\. Try replacing `([^`]+)` with `([^`]+)` to get (-?\d+)\.$/m);
    assert.ok(hint, key);
    const [, initial, from, to, alternative] = hint;
    assert.equal(Number(initial), expected);
    assert.notEqual(Number(alternative), expected);
    if (patterns.has(key)) {
      assert.deepEqual(patterns.get(key).exercise, {from, to, expected: Number(alternative)});
    }
    const code = source.replace(/\/\/[^\n]*/g, '');
    assert.equal(code.split(from).length, 2, key + ' needs a unique edit');
    const changed = source.split('\n').map(line => {
      const comment = line.indexOf('//');
      if (comment < 0) return line.replace(from, () => to);
      return line.slice(0, comment).replace(from, () => to) + line.slice(comment);
    }).join('\n');
    for (const compile of [s => compiler.compile(s), s => compiler.compileProject([['main.atto', s]], 0)]) {
      const invalid = compile(source.replace('fnc main()', 'fnc main(???'));
      assert.equal(invalid.ok, false);
      assert.equal(Object.hasOwn(invalid, 'wasm'), false);
      const result = compile(source);
      assert.ok(result.ok, JSON.stringify(result.diagnostics));
      await execute(result.wasm, expected, stdout);
      const edited = compile(changed);
      assert.ok(edited.ok, JSON.stringify(edited.diagnostics));
      assert.notDeepEqual(edited.wasm, result.wasm);
      await execute(edited.wasm, Number(alternative), stdout);
    }
    // Optional parity check with attoc built from the public receipt's source_head.
    if (process.env.ATTO_LAB_ATTOC) {
      const dir = await mkdtemp(join(tmpdir(), 'atto-lab-'));
      t.after(() => rm(dir, { recursive: true, force: true }));
      const output = join(dir, 'guest.wasm');
      execFileSync(process.env.ATTO_LAB_ATTOC, [fileURLToPath(new URL(path, root)), '-o', output]);
      await execute(await readFile(output), expected, stdout);
    }
  });
}

// Verbatim vectors from atto-platform-conformance@62cd73798,
// contracts/atto-core-borrow-ranges-v1.json. Only the pure decisions are tested.
test('borrow lab evaluates all 64 platform range and loan-slot vectors', async () => {
  const cases = JSON.parse(await read('tests/borrow-range-cases.json'));
  assert.equal(cases.length, 64);
  const source = await read('examples/labs/borrow-ranges.atto');
  const prefix = source.slice(0, source.indexOf('pub fnc main()'));
  for (const [i, {id, fn, args, expected}] of cases.entries()) {
    assert.equal(id, 'CBR-' + String(i + 1).padStart(3, '0'));
    assert.ok(args.every(v => typeof v === 'boolean' || Number.isSafeInteger(v)));
    const program = prefix + 'pub fnc main(): int { return ' + fn + '(' +
      args.join(', ') + ') ? 1 : 0; }';
    for (const guest of [compiler.compile(program), compiler.compileProject([['main.atto', program]])]) {
      assert.ok(guest.ok, id + JSON.stringify(guest.diagnostics));
      await execute(guest.wasm, Number(expected));
    }
  }
});
