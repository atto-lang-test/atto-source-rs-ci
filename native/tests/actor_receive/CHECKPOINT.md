# Durable counter restart qualification

From native, run `bash tests/actor_receive/checkpoint.sh` on Unix with Rust, Cargo, clang and GNU timeout.

The opt-in oresc flags `--checkpoint-v1` and `--checkpoint-llvm-v1` accept the closed Counter fixture with checked addition or subtraction. Both use the same Rust frontend. The first emits a Cranelift object and the second emits LLVM IR. No other actor shape or general effect inference is supported. The grammar requires suspends, releases the critical-write scope before checkpoint! self and retains only an owned integer result for reply.

The generated ABI takes pc, state, mail and an output pointer. On entry at pc 0 it returns 1 with a staged integer, requesting a checkpoint. Only after durable success can the host resume at pc 1 with that integer and return 0 with the reply. Invalid pc and signed overflow return -1 and -2 respectively and leave output untouched. The trusted host owns the pc, validates the wait and fences failures.

The first process exits with code 73 after durable commit and before replying. A second process validates the supervisor-selected snapshot, recovers the reply and handles the single queued successor. A third validates the second checkpoint. Both code generators must recover each other's files. The test also rejects duplicate publication, stale versions, truncated bytes and a different update operation.

This is a host-driven qualification with a single data slot, a dedicated storage worker and a blocking test coordinator. The fixed two-message sequence uses a trusted private directory and known incarnation numbers. It does not discover the latest commit, authorize distributed ownership, provide general mailbox replay, or migrate live stacks. Production use requires supervisor arbitration, independently validated metadata and a durable inbox/outbox.
