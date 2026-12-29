# Durable counter restart qualification

From native, run `bash tests/actor_receive/checkpoint.sh` on Unix with Rust, Cargo, clang and GNU timeout.

The opt-in oresc flags `--checkpoint-v1` and `--checkpoint-llvm-v1` accept the closed Counter fixture with checked addition or subtraction. Both use the same Rust frontend. The first emits a Cranelift object and the second emits LLVM IR. No other actor shape or general effect inference is supported. The grammar requires suspends, releases the critical-write scope before checkpoint! self and retains only an owned integer result for reply.

The generated ABI takes pc, state, mail and an output pointer. On entry at pc 0 it returns 1 with a staged integer, requesting a checkpoint. Only after durable success can the host resume at pc 1 with that integer and return 0 with the reply. Invalid pc and signed overflow return -1 and -2 respectively and leave output untouched. The trusted host owns the pc, validates the wait and fences failures.

The first process exits with code 73 after durable commit and before replying. A second process validates the supervisor-selected snapshot, recovers the reply and handles the single queued successor. A third validates the second checkpoint. Both code generators must recover each other's files. The test also rejects duplicate publication, stale versions, truncated bytes and a different update operation.

This is a host-driven qualification with a single data slot, a dedicated storage worker and a blocking test coordinator. The fixed two-message sequence uses a trusted private directory and known incarnation numbers. It does not discover the latest commit, authorize distributed ownership, provide general mailbox replay, or migrate live stacks. Production use requires supervisor arbitration, independently validated metadata and a durable inbox/outbox.

## Ordered restart and retry qualification

The separate batch profile uses the same compiled guest with the native durable_inbox module. It commits one turn per process. The local supervisor opens a dedicated private directory, acquires a nonblocking exclusive advisory lock, validates a contiguous set of immutable version names and decodes the latest entry before admitting work. A numeric version is an expected head. Only explicit zero can provision an empty directory. The latest selector refuses to initialize empty storage. Pending staging files, gaps, unexpected entries and malformed newest records stop activation.

The envelope holds one counter, the pending FIFO, a contiguous committed sequence and a receipt window for one authenticated producer stream. The fixture limits pending inputs and retained replies to eight each. A retry with matching sequence and payload returns a cached reply or pending status. A mismatched payload, gap, expired sequence or attempt to bypass the head fails. No acceptance is durable until the complete envelope is published. A sender must retry unconfirmed submissions with the same sequence and payload. An overflow leaves the previous checkpoint authoritative.

The restart test alternates code generators between processes. It loses a reply after publication, cancels a parked receive before publication, and checks that ten committed messages give a final count of 32. This exercises local state and inbox recovery only. No guarantee extends to arbitrary external effects. The directory lock requires cooperating processes on one filesystem. This unpruned fixture scans all names on startup and cannot detect deletion of a complete suffix without an independent trusted watermark.

## Local lifecycle and process handoff

The life fixture uses a trusted supervisor and pre-provisioned per-actor directories. It checks the actor identity, supervisor and expected revision under the same exclusive journal lock that guards publication. Every accepted transition advances the revision. A handoff preserves queued inputs and receipts. Even after ownership returns to the same supervisor, old revisions cannot publish. A fork creates a dormant child in an empty journal with a distinct identity and explicit supervisor. It copies only the scalar value. A subsequent turn can wake a dormant actor. Separate native processes race for one revision and exactly one may commit.

The fleet fixture parks 1,000 distinct compiled counter invocations before dispatching checkpoint futures to a shared bounded storage queue. A coordinator polls receipts by wake index. It resumes and retires each frame, creates an independent child, seals the original dispatcher and records hibernation and handoff. A second process uses LLVM-generated code to validate each child and resume each original actor with the pending second message from Cranelift. The test needs at least 2,048 available file descriptors. Its temporary directory is private and discarded after the run.

These lifecycle commands are supervisor operations. Only the counter update and checkpoint continuation are AOT guest instructions. This test exercises overlapping actor lifetimes on a local filesystem. It does not measure parallel CPU throughput, prove zero leaks, implement distributed consensus, or transfer a live stack. Supervisor IDs in the harness are test inputs and confer no authentication. Blocking setup, journal scans and administrative writes belong on supervisor I/O workers outside actor dispatch.
