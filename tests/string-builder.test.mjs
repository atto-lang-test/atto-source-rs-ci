// Host algorithm tests only. Project the candidate bodies into JS with a
// checked buffer double. No guest parser, ownership or ABI claims.
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import test from 'node:test';
import assert from 'node:assert/strict';

const source = name => readFileSync(new URL('../stdlib/' + name + '.atto', import.meta.url), 'utf8');
function project(body) {
  return body.replace(/\/\/.*$/gm, '')
    .replace('val points', 'const points')
    .replace(/pub constructor\(int initial_capacity\) throws Error \{[^}]+\}/, '')
    .replace('pub constructor(int initial_capacity, int maximum) throws Error',
             'constructor(initial_capacity, maximum = Number.MAX_SAFE_INTEGER)')
    .replace(/pub fnc (\w+)\((.*?)\) -> \w+/g, 'function $1($2)')
    .replace(/(?:pub|private) (\w+)(?:\(mut self\))?\((.*?)\): \w+(?: throws Error)?/g, '$1($2)')
    .replace(/(?:private )?(?:let mut|val) (?:int|byte_region\.ByteRegion) /g, 'let ')
    .replace(/(?:borrow! (?:mut )?|mut (?=[a-z_]+(?:\.[A-Z]|[,)]))|take! |\b(?:bool|int|Utf8Source|Utf8Decoder|String|byte_region\.ByteRegion) (?=\w))/g, '')
    .replace(/\b(?:unicode|byte_bounds|string_growth|byte_region)\./g, '')
    .replace(/\bset (\w+) <- /g, '$1 = ')
    .replace(/\bself\b/g, 'this')
    .replace(/\b(if|while) (.*?) (?:then|do)\b/g, '$1 ($2) {')
    .replace(/\b(fi|done)\b/g, '}')
    .replace('return value / 64;', 'return Math.trunc(value / 64);')
    .replace(/throw Buffer\w+Error/g, 'throw new Error');
}
class ByteRegion {
  static allocate_zeroed(n) { return new ByteRegion(n); }
  constructor(n) { this.data = new Uint8Array(n); }
  length() { return this.data.length; }
  read_byte(i) { assert.ok(i >= 0 && i < this.length()); return this.data[i]; }
  write_byte(i, v) {
    assert.ok(Number.isInteger(v) && v >= 0 && v <= 255);
    assert.ok(i >= 0 && i < this.length());
    this.data[i] = v;
  }
}
const body = source('alloc/string_builder').split('implements Utf8Source as')[1]
  .replace('private let mut int used = 0;', 'used = 0;').replace(/^  private let .*$/gm, '').replace(/\nend\s*$/, '}');
const Builder = runInNewContext(project(source('core/string_growth') + source('core/byte_bounds') +
  source('core/unicode').split('pub fnc utf8_scalar_decode')[0] +
  'class Builder {\n' + body + '\nBuilder'), { ByteRegion });
function text(s) {
  const a = Array.from(s, c => c.codePointAt(0));
  return {codepoints: () => ({size: a.length, get: i => a[i]})};
}
const bytes = a => Object.assign(new ByteRegion(0), {data: Uint8Array.from(a)});
const codec = {decode: b => new TextDecoder('utf-8', {fatal:true, ignoreBOM:true})
  .decode(Uint8Array.from({length:b.byte_len()}, (_, i) => b.read_u8(i)))};

test('strings, scalar boundaries, embedded zero, buffer slices and output offsets', () => {
  const b = new Builder(0);
  b.append(text(''));
  b.append(text('A\0é中'));
  const points = [127,128,2047,2048,55295,57344,65535,65536,1114111];
  for (const p of points) b.append_scalar(p);
  b.append_utf8(bytes([255,240,159,152,128,255]), 1, 4);
  const expected = 'A\0é中' + String.fromCodePoint(...points) + '😀';
  assert.equal(b.to_string(codec), expected);
  const dest = new ByteRegion(b.byte_len()+2);
  dest.data.fill(42);
  assert.throws(() => b.write_to(dest, 3));
  assert.ok(dest.data.every(x => x === 42));
  assert.equal(b.write_to(dest, 1), Buffer.byteLength(expected));
  assert.deepEqual([...dest.data], [42, ...Buffer.from(expected), 42]);
});

test('rejection leaves the prefix intact and spare bytes inaccessible', () => {
  const b = new Builder(2);
  b.append(text('ok'));
  for (const a of [[128],[192,128],[237,160,128],[244,144,128,128],[97,226,130]]) {
    assert.throws(() => b.append_utf8(bytes(a), 0, a.length));
  }
  for (const p of [-1,55296,57343,1114112]) assert.throws(() => b.append_scalar(p));
  for (const [i,n] of [[-1,1],[0,-1],[1,1],[2,0]]) {
    assert.throws(() => b.append_utf8(bytes([65]),i,n));
  }
  assert.throws(() => b.reserve(-1));
  const allocate_zeroed = ByteRegion.allocate_zeroed;
  try {
    ByteRegion.allocate_zeroed = () => { throw Error('quota'); };
    assert.throws(() => b.append(text('!')), /quota/);
  } finally { ByteRegion.allocate_zeroed = allocate_zeroed; }
  assert.equal(b.capacity(), 2);
  assert.equal(b.to_string(codec), 'ok');
  b.clear();
  assert.throws(() => b.read_u8(0));
  assert.equal(b.to_string(codec), '');
});

test('growth cost and reuse for 4096 single-byte fragments', () => {
  for (const initial of [0,4096]) {
    const b = new Builder(initial);
    let copies = 0, growths = 0;
    for (let i = 0; i < 4096; i++) {
      const old = b.storage;
      b.append(text('x'));
      if (b.storage !== old) { copies += i; growths++; }
    }
    assert.equal(b.to_string(codec), 'x'.repeat(4096));
    assert.deepEqual([growths,copies], initial ? [0,0] : [13,4095]);
    const saved = b.storage;
    b.clear();
    b.append(text('new'));
    assert.equal(b.storage, saved);
    assert.equal(b.to_string(codec), 'new');
    assert.throws(() => b.read_u8(3));
  }
});

test('a failed tail write never publishes partial UTF-8', () => {
  const b = new Builder(1);
  b.append_scalar(65);
  b.reserve(4);
  const write = b.storage.write_byte;
  b.storage.write_byte = function(i, v) {
    if (i === 2) throw Error('interrupted');
    write.call(this, i, v);
  };
  assert.throws(() => b.append(text('😀')), /interrupted/);
  assert.equal(b.to_string(codec), 'A');
  assert.throws(() => b.read_u8(1));
  b.storage.write_byte = write;
  b.append(text('B'));
  assert.equal(b.to_string(codec), 'AB');
});

test('bounded and exact growth, shrink and direct decimal formatting', () => {
  assert.throws(() => new Builder(4, 3));
  const b = new Builder(4, 7);
  b.append(text('abcd'));
  b.reserve_exact(1);
  assert.equal(b.capacity(), 5);
  b.append_int(-10);
  assert.equal(b.capacity(), 7);
  assert.throws(() => b.append_scalar(65));
  assert.equal(b.to_string(codec), 'abcd-10');
  b.clear();
  b.shrink_to_fit();
  assert.equal(b.capacity(), 0);
  const n = new Builder(16);
  for (const value of [0,1,-1,9,-9,10,99,-100,10001,Number.MIN_SAFE_INTEGER,Number.MAX_SAFE_INTEGER]) {
    n.clear();
    n.append_int(value);
    assert.equal(n.to_string(codec), String(value));
  }
});

test('hosted adapter checks capacity before staging and exports only committed bytes', () => {
  const adapter = source('std/string_builder').replace(/^import .*$/gm, '')
    .replaceAll('buffer.ByteBuffer', 'byte_region.ByteRegion')
    .replaceAll('string_builder.', '').replaceAll('StringBuilder ', '').replaceAll(' throws Error', '');
  const api = runInNewContext(project(source('core/byte_bounds') + adapter +
    '\n({write_buffer,append_buffer})'), {ByteRegion});
  const b = new Builder(0, 2);
  const src = {length:()=>4,read_u8:i=>[0,195,169,255][i]};
  api.append_buffer(b, src, 1, 2);
  assert.equal(b.to_string(codec), 'é');
  assert.throws(() => api.append_buffer(b, src, 0, 1), /limit/);
  const a = [42,42,42,42];
  const dest = {length:()=>4,write_u8:(i,v)=>{a[i]=v;}};
  assert.throws(() => api.write_buffer(b,dest,3));
  assert.deepEqual(a,[42,42,42,42]);
  assert.equal(api.write_buffer(b,dest,1),2);
  assert.deepEqual(a,[42,195,169,42]);
  b.clear();
  assert.throws(() => api.append_buffer(b,src,3,1), /malformed/);
  assert.equal(b.byte_len(),0);
});

test('borrowed source is read once and untrusted bytes cannot corrupt the prefix', () => {
  const b = new Builder(0, 12);
  const src = new Builder(4);
  src.append(text('😀'));
  b.append_source(src);
  src.clear();
  for (const data of [[65,255],[97,240],[256],[-1]]) {
    const seen = new Set();
    assert.throws(() => b.append_source({byte_len:()=>data.length,read_u8:i=>{
      assert.ok(!seen.has(i));
      seen.add(i);
      return data[i];
    }}), /UTF-8/);
    assert.equal(b.to_string(codec), '😀');
  }
  b.append_source({byte_len:()=>1,read_u8:()=>33});
  assert.equal(b.to_string(codec), '😀!');
});

test('pair reserves once, publishes once and rejects split or failed scalars', () => {
  const b = new Builder(1, 12);
  b.append(text('!'));
  const view = data => ({byte_len: () => data.length, read_u8: i => data[i]});
  const left = view([195, 169]);
  const right = view([240, 159, 152, 128]);
  const allocate = ByteRegion.allocate_zeroed;
  const sizes = [];
  try {
    ByteRegion.allocate_zeroed = n => { sizes.push(n); return allocate(n); };
    b.append_pair(left, right);
    assert.deepEqual(sizes, [7]);
    assert.equal(b.to_string(codec), '!é😀');
    b.append_pair(view([]), view([]));
    assert.deepEqual(sizes, [7]);
    assert.throws(() => b.append_pair(view([195]), view([169])), /incomplete/);
    assert.throws(() => b.append_pair(left, view([255])), /malformed/);
    assert.throws(() => b.append_pair(left, {
      byte_len: () => 1, read_u8: () => { throw new Error('read failed'); }
    }), /read failed/);
    assert.equal(b.to_string(codec), '!é😀');
    assert.throws(() => b.read_u8(7));
    b.append_pair(left, left);
    assert.equal(b.to_string(codec), '!é😀éé');
  } finally {
    ByteRegion.allocate_zeroed = allocate;
  }
});

test('pair checks both sizes before reading or allocating', () => {
  const b = new Builder(0, 5);
  const src = n => ({byte_len: () => n, read_u8: () => assert.fail('premature read')});
  for (const [a, c] of [[-1, 1], [1, -1], [6, 0], [3, 3], [1, Number.MAX_SAFE_INTEGER]]) {
    assert.throws(() => b.append_pair(src(a), src(c)), /limit|negative/);
    assert.equal(b.byte_len(), 0);
    assert.equal(b.capacity(), 0);
  }
});
