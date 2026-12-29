# Reusable UTF-8 StringBuilder

Candidate shared unit in `stdlib/std/string_builder.atto`. It uses the public
`std.buffer` API, so it belongs above alloc. Existing `alloc_string.Utf8String`
and its staged append semantics stay unchanged.

```atto
pub fnc write_label(borrow String name, borrow mut buffer.ByteBuffer packet): int throws Error {
  let mut StringBuilder label = new StringBuilder(64);
  label.append("name=");
  label.append(borrow! name);
  label.append_scalar(10);
  return label.write_to(borrow! mut packet, 0);
}
```

Use an estimated initial byte capacity or zero. For a known additional
length, call `reserve(n)` before the loop. With unknown lengths, growth
chooses the larger of twice the capacity and the required length when
doubling fits signed int. Growth temporarily needs both allocations under
the same quota. Release the builder to reclaim retained storage.
`clear()` reuses capacity without erasing previous data.

- `append` snapshots one input with `String.codepoints()`, sizes it, then
  encodes into the tail. Large fragments can make that snapshot expensive.
  Prefer `append_utf8(src, offset, count)` for existing valid byte sequences.
  Each range must contain complete UTF-8, including at its endpoints.
- Invalid ranges, invalid scalars, malformed UTF-8 and allocation failures
  leave the committed text intact. A failed tail write can leave spare
  capacity or unpublished bytes. Reads check the logical length.
- `write_to` checks the destination range before copying. It does not roll
  back destination writes if the runtime interrupts a valid copy.
- The class implements `Utf8Source`. A backend-supplied `Utf8Decoder` must
  validate its input and construct independent owned text for
  `builder.to_string(borrow! codec)`. No borrowed storage may escape.
  No native decoder ships here. Output to a buffer needs no decoder.

Run `node --test tests/string-builder.test.mjs`. The host test projects the
algorithm bodies into JavaScript with a checked buffer double. For 4096
single-byte appends from zero capacity the expected prefix bytes copied
are 4095 compared with 8386560 for copying every prefix. This excludes
input snapshots, allocator costs, zeroing and final output.

Before backend adoption, pin the unit and dependencies, qualify the codec,
compile and run the example, reject mutation through shared loans, and
verify signed 64-bit overflow, quota failure, cleanup and allocation counts
on guest targets. Host tests use JS numbers and cannot establish these.
