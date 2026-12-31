# Reusable UTF-8 StringBuilder

Candidate shared source. Pin core/string_growth, core/unicode, core/byte_bounds,
alloc/byte_region and alloc/string_builder. The optional std/string_builder
adapter additionally needs std/buffer and its dependencies. The alloc unit
has no hosted imports. Existing alloc/string semantics are unchanged.

```atto
import class StringBuilder from "atto.alloc/string_builder";
import module byte_region from "atto.alloc/byte_region";

pub fnc write_label(borrow String name, int id, borrow mut byte_region.ByteRegion packet): int throws Error {
  let mut StringBuilder label = new StringBuilder(64, 4096);
  label.append(borrow! name);
  label.append_scalar(32);
  label.append_int(id);
  return label.write_to(borrow! mut packet, 0);
}
```

Sizes are UTF-8 bytes. The optional second constructor argument limits backing
capacity. Reserve takes an additional length. Geometric growth doubles capacity
when useful, capped by the limit. reserve_exact grows only to the required
length. Neither shrinks. shrink_to_fit requests the committed length. The
allocator still needs to charge both allocations during a resize. clear
retains capacity without erasing data. The limit does not bound temporary
input storage, codec allocations or total actor memory.

- append snapshots one input via String.codepoints(). For already encoded
  input prefer append_source with a stable borrowed Utf8Source, or append_utf8
  with a borrowed ByteRegion slice. A string view needs a backend adapter.
  append_source validates bytes as it writes them into unpublished storage.
  It accepts another builder under a shared loan, never the mutable receiver
  itself. Neither loan may escape. No suspension is permitted during a write.
- append_pair(borrow! left, borrow! right) checks both source lengths before
  reserving once. Each source must end on a UTF-8 boundary. The combined
  length becomes visible only after both reads and validations succeed.
- append_int writes decimal digits directly, including signed i64 minimum.
- Failed appends preserve committed text. Capacity may change and hidden
  tail bytes may remain. read_u8 checks committed length on every access.
- write_to and the hosted write_buffer preflight destination ranges.
  Interrupted output can leave a partially written destination. append_buffer
  stages just the requested slice because ByteBuffer keeps its region private.
- to_string needs a backend Utf8Decoder that returns independent owned text.
  Consuming storage requires compatible encoding, unique ownership, no live
  loans and correct allocator provenance. Only the Rust host reference
  exercises this optimization. There is no guest into_string intrinsic yet.

## Reproduction

```sh
node --test tests/string-builder.test.mjs
rustc --edition=2021 --test -D warnings verification/native/string_builder.rs -o /tmp/builder-test
/tmp/builder-test
```

The JS harness projects source bodies with checked host storage. It measures
4095 prefix bytes copied over 4096 one-byte appends from zero capacity versus
8386560 for copying every prefix. Preallocation avoids prefix copies. These
counts exclude snapshots, zeroing and output. JS numbers cannot establish
signed i64 safety. The Rust test checks pointer identity on consuming finish,
borrowed slice appends and failure behavior on the host.

Before compiler admission, run the platform-conformance string-builder-v1
fixtures and exercise native quotas, allocation failure, unwinding, actor
termination, cancellation and rejected overlapping loans on each target.

## Short ASCII fields

For at most seven ASCII bytes, the separate alloc/small_ascii_builder unit
stores the payload in one signed word plus an explicit byte count. Use it
for short tags or protocol fields with a known maximum. The class itself can
still require allocation. Appending needs no secondary buffer.

```atto
import class SmallAsciiBuilder from "atto.alloc/small_ascii_builder";

pub fnc main(): int {
  let mut SmallAsciiBuilder tag = new SmallAsciiBuilder();
  if !tag.append(42) then return 1; fi
  return tag.byte_at(0);
}
```

Check append's boolean result. A full builder or a byte outside 0 through 127
returns false and leaves all prior bytes intact. A zero byte is ordinary data.
byte_at returns -1 outside the committed prefix. clear resets both words.
This bounded type cannot substitute for the dynamic UTF-8 StringBuilder.
