# Hosted nominal source object v1

`orescranelift emit-hosted-nominal-object-v1 source.atto > source.o`
checks a synchronous nominal source graph, then emits position-independent
native functions with Cranelift. An embedding OS wrapper links the object
and calls `int32_t oreslang_nominal_entry_v1(int64_t *out)`. The guest entry
is `pub fnc main(): int` with no arguments. Success writes the result and
returns zero. Failure leaves the result slot untouched and returns nonzero.

The compiler shares the native runtime's `NativeRecordRegion` and optional
`NativeStringRegion` C ABIs. The runtime repository and exact Git tree are
part of the qualification receipt. The compiler emits native application
control flow, methods, constructors and checked scalar expressions. The
runtime owns each invocation's record and string allocations and performs
checked schema/handle access and deterministic release. The String region
is opened with console capability disabled.

Class identities derive from their resolved source unit and declaration.
Typed references preserve nominal identity through module exports, fields,
returns and call arguments. Closed implicit constructors allocate records
with fixed fields and typed constructor values. `share!` of a proven deeply
immutable unique owner consumes that owner and produces `Shared<T>`.
`share!` of an existing shared reference preserves its allocation identity.
`is` compares only equal nominal Shared payload types. Arithmetic and value
equality refuse references. `take!` consumes a local owner, and an explicit
borrow cannot supply an owned field or return. Moving an owner while a
prior argument in the same expression holds its loan fails before emission.

This profile admits bounded synchronous read-only nominal classes, methods,
immutable strings and scalar control flow, including separately imported
public classes and functions. Mutable object methods, explicit constructors,
collections, tagged sums, general suspension and actor transfer require
additional lowering. The current invocation arena has no tracing collector.

Native execution verification uses the actual shared runtime source:
`python3 tests/native_nominal_identity.py --compiler target/debug/orescranelift --runtime <pinned-native-runtime-path> --sanitize`.
