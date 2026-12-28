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

Local publication assumes one trusted local filesystem and no concurrent chunk deletion. Process exit tests do not simulate power failure. An opt-in authenticated AWS SDK S3-compatible host transport has now been added, but is not yet qualified; no native GCS client exists. A manifest CAS token is not an ownership lease. Distributed fencing, typed compiler-derived state codecs, external effect protection, remote durability and cross-backend actor restoration remain unqualified.

No Python, interpreter or tracing GC is introduced. This is host-only Rust evidence, not evidence of guest AOT or cross-backend parity.

## Next gates

Qualify exact-head CI; implement authenticated and cancellation-aware transport with streaming bounded reads; test against a controlled S3-compatible service; qualify each real provider independently; implement distributed ownership and checkpoint publication with explicit retention and durability contracts. See atto-platform-conformance #2424 and #2426, and atto-formal-verification #162 for related candidate contracts.

## SDK host transport (candidate; qualification pending)

`cargo test --manifest-path Cargo.toml --features s3-sdk` builds the optional AWS SDK transport, cancellation/deadline tests and jittered retry tests. The SDK client is configured by the host (scoped credentials, region, endpoint and TLS). The adapter rebuilds the client with automatic retries disabled; only immutable writes use bounded application retries. Use distinct caller-provided jitter seeds. Reads enforce an accumulated byte budget and check declared length, but the SDK owns internal transport buffers. In-flight cancelled writes are ambiguous, not necessarily uncommitted.

The dedicated CI job starts an isolated loopback MinIO instance, uses disposable test-only credentials, and exercises conditional creation, digest integrity, bounded reads, and stale manifest ETag rejection. No real provider credentials are required, and no cloud bucket is created by that test. Actual S3, R2 and GCS qualification requires separate authorized disposable provider environments. See provider matrix in atto-platform-conformance #2426.

Prior exact-head local test evidence: [run 52194155169](https://github.com/atto-lang/atto-common-source/actions/runs/52194155169), commit `0d9c64bf59b781763c02403314dfff5b93730989`. New SDK feature and MinIO tests are unqualified until the exact-head steps complete.

Production ownership of provider adapters should be reconciled with atto-open-infra/atto-storage-buckets.rs #1. The host prototype is an executable reference, not a competing production storage subsystem. OresVM integration must preserve explicit suspension and ownership, concurrent actors by default, explicit serial actors, and AOT/zero guest GC.
