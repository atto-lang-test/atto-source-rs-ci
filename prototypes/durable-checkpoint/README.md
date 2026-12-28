# Durable checkpoint prototype (host-only)

Standalone Rust crate. Run from this directory:

```sh
cargo test --manifest-path Cargo.toml
```

## Implemented prototype surfaces

- SHA-256 immutable chunks, atomic no-clobber publication, POSIX file and directory sync, integrity checks, and fixed-size incremental snapshots.
- Versioned ATCP manifest and ATST record envelope with deterministic encoding, size bounds, and malformed-input rejection. The envelope is not the complete typed Atto value ABI.
- Local SQLite WAL/FULL ledger with monotonically increasing local epochs, generation CAS, chunk verification before publication, and reopen/subprocess-exit recovery tests.
- Explicit asynchronous remote chunk contract, deterministic fault model, bounded immutable-upload reconciliation, and S3-compatible conditional chunk adapter logic.
- Remote manifest CAS contract with ambiguous-write reconciliation.

## Evidence and limitations

GitHub Actions run [52187478915](https://github.com/atto-lang/atto-common-source/actions/runs/52187478915) reported success for commit `c72dd8fb95e3d007effccf809254618b69b07cb9`, including the Cargo test step. That result does not qualify later commits.

Additional regression tests cover two competing manifest publishers, lost acknowledgments before and after publication, superseding writes, cancellation, conditional chunk creation/reuse, bounded reads and integrity rejection. These use immediate in-memory transports, not live cloud services.

Local publication assumes one trusted local filesystem and no concurrent chunk deletion. Process exit tests do not simulate power failure. Remote transports are interfaces and adapter logic, not authenticated S3/R2/GCS implementations. A manifest CAS token is not an ownership lease. Distributed fencing, typed compiler-derived state codecs, external effect protection, remote durability and cross-backend actor restoration remain unqualified.

No Python, interpreter or tracing GC is introduced. This is host-only Rust evidence, not evidence of guest AOT or cross-backend parity.

## Next gates

Qualify exact-head CI; implement authenticated and cancellation-aware transport with streaming bounded reads; test against a controlled S3-compatible service; qualify each real provider independently; implement distributed ownership and checkpoint publication with explicit retention and durability contracts. See atto-platform-conformance #2424 and #2426, and atto-formal-verification #162 for related candidate contracts.
