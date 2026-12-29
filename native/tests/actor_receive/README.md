# Native receive component pilot

Run `bash tests/actor_receive/run.sh` from the native crate on Linux with Cargo,
rustc and a system linker. The script builds oresc, emits native objects with
`--actor-receive-v1`, links a fresh driver for each object and checks every reply.
The default scalar path continues to reject actors.

The experimental component grammar accepts one stateless actor with an explicit
suspending receive, an integer payload, a constant timer of 1–60000 ms, and one
output containing the payload with an optional constant addition or subtraction.
See the two fixtures for exact spellings. The actor name begins with an uppercase
ASCII letter. Mail is bound as `mail`. Only one component can be linked per driver.
The grammar is deliberately closed. It rejects state reads, other calls and
additional declarations. This is a local profile, pending language conformance.

## ABI and trust boundary

The native Cranelift object exports three C-compatible functions. All arguments
and results use signed 64-bit values.

| Function | Contract |
|---|---|
| `atto_actor_serial_v1()` | Returns zero for concurrent and one for serial |
| `atto_actor_park_ns_v1()` | Returns the requested timer delay in nanoseconds |
| `atto_actor_reply_v1(payload)` | Computes the output on resume with checked arithmetic |

The host supplies supervision, bounded admission, owned payload storage,
timer registration, wake validation, resume dispatch, retirement and the output
sink. The host owns the fixed two-step control flow. The compiler lowers the
three operations through scalar MIR. The only live data across the timer is an
owned integer. The host uses an empty state access set solely for this closed
profile. Extending it to stateful programs requires checked ownership metadata.
Overflow traps at the native boundary. There is no guest error translation.

## Reading the result

One dispatch thread admits a batch before consuming timer notifications from
a separate timer thread. The host deliberately queues early completions.
The peak counts parked frames with unconsumed wakes, including timers that
may already have fired. It does not measure physical parallelism or throughput.
The paired run changes only the serial qualifier. The negative case must return
a diagnostic and leave no object. The test checks a local quiescence predicate
only. No checkpoint bytes, migration, OresScheduler integration or independent
backend parity are exercised.
