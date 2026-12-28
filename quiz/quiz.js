"use strict";
const questions = [
  [
    "What was the previous name for Atto?",
    [
      "ores-lang",
      "lima lang",
      "llama lang",
      "rian lang"
    ],
    [
      0
    ],
    "The proposed historical answer is ores-lang. Ores survives in the naming of runtime infrastructure such as OresVM. The historical name should be checked against project records before publication.",
    "Think of the runtime's name."
  ],
  [
    "What is the name of the Atto compiler CLI?",
    [
      "attoc",
      "edna",
      "ecma",
      "ores"
    ],
    [
      0
    ],
    "attoc is the proposed compiler executable, distinct from the higher-level atto command. The driver coordinates project operations while the compiler analyzes and emits code.",
    "Think of the distinction between the driver and compiler."
  ],
  [
    "Can Atto consume native code and native header files?",
    [
      "Yes, through supported native interoperability and ABI bindings",
      "Only through a network service",
      "Only Java bytecode",
      "No native interoperability"
    ],
    [
      0
    ],
    "Native interoperability lets Atto call compiled native libraries using supported ABI declarations. Header ingestion must account for layouts, calling conventions, ownership and foreign lifetimes; support depends on the backend.",
    "Think about ABI boundaries rather than translating every foreign language."
  ],
  [
    "How should Atto generate native header files?",
    [
      "Emit declarations from exported ABI-compatible interfaces",
      "Rename arbitrary source files",
      "Copy machine code into headers",
      "Generate headers from runtime logs"
    ],
    [
      0
    ],
    "The compiler should derive headers from exported ABI-compatible declarations, including types, layout and calling conventions. Headers describe the interface rather than containing machine instructions. Exact flags and supported types need qualification.",
    "Think about which declarations are visible outside a compiled library."
  ],
  [
    "Which file suffixes are intended for Atto and its headers?",
    [
      ".atto",
      ".attoh",
      ".atto.h",
      ".ores"
    ],
    [
      0,
      1,
      2
    ],
    ".atto denotes source, .attoh denotes Atto headers and .atto.h denotes native headers under the proposed naming convention. A header describes an interface; it is not itself a compiled binary.",
    "Separate source files from language and foreign interface declarations."
  ],
  [
    "Do all actors live in separate heaps in Atto?",
    [
      "True",
      "False"
    ],
    [
      0
    ],
    "Actor-local heaps establish ownership and reclamation boundaries. Cross-actor communication must obey transfer or sharing contracts rather than granting arbitrary access to another actor's mutable state. This is a logical isolation boundary, not necessarily an OS process.",
    "Consider where an actor's mutable state belongs."
  ],
  [
    "Do all actors have a supervisor in Atto?",
    [
      "True, under the intended supervision model",
      "False, supervision is never used"
    ],
    [
      0
    ],
    "Supervisors manage actor lifecycle, failure and restart policy. The intended supervision hierarchy provides an accountable parent for ordinary actors; root and bootstrap rules need explicit specification.",
    "Think about who handles failure and lifecycle."
  ],
  [
    "Can an actor also be a supervisor?",
    [
      "Yes, it can own supervisory responsibilities and receive messages",
      "No, actors cannot receive messages",
      "Yes, because every actor shares a global heap",
      "No, supervision requires a separate OS process"
    ],
    [
      0
    ],
    "An actor can receive messages while supervising children. Supervisory responsibilities include lifecycle management and restart decisions; combining roles does not remove ownership or scheduling constraints.",
    "Consider whether supervision is a role or a mutually exclusive execution type."
  ],
  [
    "Which statements describe Atto's intended differences from Erlang?",
    [
      "Atto targets full AOT; Erlang commonly uses BEAM bytecode and may use JIT",
      "Atto targets compiler-managed reclamation without tracing GC; Erlang uses GC",
      "Atto favors bounded mailbox channels; ordinary Erlang mailboxes are not capacity-bounded by default",
      "Priority mail can be an Atto scheduling policy, but does not alone guarantee fairness"
    ],
    [
      0,
      1,
      2,
      3
    ],
    "Erlang uses BEAM bytecode and may JIT compile; Atto targets full AOT. Erlang uses garbage collection, while Atto targets compiler-managed reclamation without tracing GC. Ordinary Erlang mailboxes lack a fixed capacity by default; Atto favors bounded channels. Both can support priority messages, and fairness requires more than priority alone.",
    "Compare execution, reclamation and overload handling separately."
  ],
  [
    "What should happen when a mailbox or stdio channel is full?",
    [
      "Apply backpressure: suspend or wait when the operation permits, or report capacity failure for nonblocking operations",
      "Silently discard every message",
      "Allocate unlimited memory",
      "Terminate the entire OS process"
    ],
    [
      0
    ],
    "Bounded channels force overload to become visible. A suspending send can wait for capacity without necessarily blocking a worker; a nonblocking send can report failure. Cancellation, deadlines and explicit overflow policies must be respected. Unbounded allocation or silent loss is not the default solution.",
    "Think about what happens when producers outrun consumers."
  ],
  [
    "What is the intended role of OresVM?",
    [
      "Host scheduling and capabilities",
      "Interpret all Atto source",
      "Replace the operating system in every deployment",
      "Provide tracing GC"
    ],
    [
      0
    ],
    "OresVM hosts scheduler and capability services for compiled guests. It is not intended as a source interpreter. AOT code can use runtime services for actor scheduling, isolation and I/O.",
    "Distinguish hosting from executing source code."
  ],
  [
    "What does copy! represent?",
    [
      "A shallow shared readable view",
      "An independent deep copy",
      "A network broadcast",
      "A forced GC cycle"
    ],
    [
      0
    ],
    "copy! creates a shallow readable view under the intended ownership rules. The compiler must track shared access and prevent mutation while readers exist, including aliases nested in aggregate values.",
    "Think about aliases to the same underlying data."
  ],
  [
    "What does copy!! represent?",
    [
      "An independent deep copy",
      "An alias allowing concurrent writes",
      "A scheduler yield",
      "A mailbox reset"
    ],
    [
      0
    ],
    "copy!! creates an independent owned value according to the deep-copy contract. Independent mutable storage allows the original and copy to be modified separately; noncopyable resources need explicit rules.",
    "Think about whether nested mutable storage is shared."
  ],
  [
    "Which ownership arrangements are allowed?",
    [
      "Exclusive writable ownership",
      "Multiple shared readers without a writer",
      "Unrestricted simultaneous writers",
      "Mutation through an immutable shared view"
    ],
    [
      0,
      1
    ],
    "Exclusive writable ownership prevents conflicting access. Multiple readers can coexist when no writer is active. These rules apply to aliases and borrowed views, not just variable names.",
    "Consider the difference between reading and writing."
  ],
  [
    "What does define serial actor request?",
    [
      "Process exactly one message at a time",
      "A separate OS process",
      "A global heap",
      "An interpreted actor"
    ],
    [
      0
    ],
    "A serial actor processes one message at a time, including across suspension under the intended admission contract. This is distinct from thread affinity: an actor can also be configured so only one selected pool thread executes its work. A serial actor need not permanently execute on the same worker thread, and thread affinity alone does not establish message serialization.",
    "Think about the number of messages admitted for processing at once."
  ],
  [
    "Can actors run concurrently by default?",
    [
      "Yes",
      "No, every actor must be serial"
    ],
    [
      0
    ],
    "Concurrent actors are the default design. Their handlers may overlap subject to ownership and scheduling contracts. Serial admission and thread affinity are separate options; physical runtime threads are not the same as logical message invocations.",
    "Think about the default versus an explicit serial declaration."
  ],
  [
    "What does suspends fnc communicate?",
    [
      "The function may suspend",
      "The function must use tracing GC",
      "The function is a native thread",
      "The function cannot return"
    ],
    [
      0
    ],
    "suspends fnc exposes possible suspension in the function contract. The compiler can check callers, resource lifetimes and cancellation obligations across suspension instead of hiding execution effects.",
    "Think about what a caller must know before invoking a function."
  ],
  [
    "Why use separate actor heaps?",
    [
      "Limit cross-actor aliasing",
      "Make ownership transfer explicit",
      "Guarantee every program is deadlock-free",
      "Require one OS process per actor"
    ],
    [
      0,
      1
    ],
    "Separate heaps restrict arbitrary cross-actor mutable aliases. Typed message transfer and borrowing contracts can localize compiler analysis and reduce invalidation. Isolation does not automatically eliminate deadlocks, protocol bugs or unsafe foreign code.",
    "Think about how far alias analysis must follow a reference."
  ],
  [
    "What does checkpoint! aim to support?",
    [
      "Capture recoverable actor state",
      "Delete actor state",
      "Disable supervision",
      "Convert source into JavaScript"
    ],
    [
      0
    ],
    "Checkpointing captures actor state in a recoverable representation. A durable implementation must define consistency, message settlement, schema compatibility and persistence guarantees; saving bytes alone does not ensure recovery.",
    "Think about recovery after a process stops."
  ],
  [
    "What does migrate! aim to support?",
    [
      "Move actor execution/state under a safe ownership handoff",
      "Duplicate unrestricted writers",
      "Remove all message ordering contracts",
      "Force a GC cycle"
    ],
    [
      0
    ],
    "Migration transfers state and execution responsibility to another location. Fencing, message settlement and recovery protocols prevent old and new instances from acting as simultaneous owners.",
    "Think about moving ownership, not merely copying bytes."
  ],
  [
    "What is the purpose of incarnation fencing?",
    [
      "Prevent stale actor instances from acting as current owners",
      "Increase mailbox capacity",
      "Remove type checking",
      "Share mutable heaps"
    ],
    [
      0
    ],
    "Incarnation fencing uses an authority or epoch to reject stale ownership claims. It matters when delayed messages, partitions or crashes allow a previous actor instance to resume after replacement.",
    "Think about an old instance waking after failover."
  ],
  [
    "Does Atto require one OS process per tenant?",
    [
      "No, isolated TenantVMs may coexist in one process",
      "Yes, always"
    ],
    [
      0
    ],
    "Multiple TenantVMs may coexist within one process, reducing duplicated runtime overhead. Isolation profiles determine which capabilities and memory boundaries are enforced; a shared process is not automatically equivalent to a hardware VM.",
    "Distinguish an OS process from a tenant isolation boundary."
  ],
  [
    "What is the intended compilation model?",
    [
      "Ahead-of-time compilation across qualified backends, with optional JIT compilation for optimizations, instrumentation and metadata operations",
      "Mandatory interpretation",
      "Mandatory runtime source parsing",
      "Tracing GC as compilation"
    ],
    [
      0
    ],
    "Atto targets AOT compilation before application execution across qualified backends, with optional JIT compilation for optimizations, instrumentation and metadata operations. JIT is not required for ordinary application execution and does not replace the AOT model. Runtime scheduling and dynamic dispatch are compatible with AOT. Full backend parity is a goal, not a claim that every backend already meets it.",
    "Think about when executable instructions are produced."
  ],
  [
    "Which are useful incremental compilation boundaries?",
    [
      "Packages",
      "Namespaces",
      "Actor boundaries",
      "Random source line numbers"
    ],
    [
      0,
      1,
      2
    ],
    "Packages, namespaces and actors can serve as incremental units. Cached analysis is reusable when relevant dependencies and contracts remain unchanged. Actor message and ownership boundaries can reduce cross-unit borrow analysis, but changed interfaces still invalidate dependents.",
    "Think about boundaries with stable public contracts."
  ],
  [
    "What does shard! tensor over a mesh aim to express?",
    [
      "Distribute tensor partitions across devices",
      "Copy every tensor into one global heap",
      "Disable device placement",
      "Convert tensors into source headers"
    ],
    [
      0
    ],
    "Mesh-aware sharding expresses how tensor partitions are placed across devices. A compiler/runtime must account for communication, layout and memory budgets; the syntax is a proposed distributed ML primitive.",
    "Think about partitioning a large array across a device topology."
  ],
  [
    "What does atto build do?",
    [
      "Invokes attoc under the hood to build the project",
      "Interprets the source without compiling",
      "Runs the existing executable only",
      "Starts an actor supervisor without building"
    ],
    [
      0
    ],
    "atto build is the project-level driver command. It invokes attoc to compile the relevant source and produce build artifacts, coordinating dependencies and configuration as supported. It does not imply executing the resulting program.",
    "Distinguish the project driver from the compiler executable."
  ],
  [
    "How is incremental compilation intended to work in Atto?",
    [
      "Reuse valid cached compilation results",
      "Track package and namespace dependencies",
      "Use actor interfaces as additional analysis boundaries",
      "Invalidate affected dependents when relevant contracts change",
      "Recompile every file regardless of changes",
      "Ignore ownership and effect changes"
    ],
    [
      0,
      1,
      2,
      3
    ],
    "Incremental compilation reuses analysis and code generation when inputs and dependency contracts remain valid. Packages, namespaces and actor boundaries can localize invalidation. Separate actor heaps and typed message interfaces can reduce cross-boundary borrow checking, but changed ABI, ownership, effects or optimization dependencies must invalidate affected artifacts.",
    "Think about what can be reused safely and what must be invalidated."
  ],
  [
    "How does Atto's borrow checking address shallow-copy aliasing problems familiar from Go?",
    [
      "Track shared aliases and forbid writes while shared readers exist",
      "Distinguish copy! shared views from copy!! independent deep copies",
      "Treat every shallow copy as independent mutable storage",
      "Rely on tracing GC to prevent conflicting writes"
    ],
    [
      0,
      1
    ],
    "Go assignments can copy descriptors or aggregate fields while retaining references to shared backing storage, as with slices and maps. Go does not impose a general static ownership discipline on these aliases. Atto intends to track shared views, including nested aliases, and prevent conflicting mutation; copy!! instead creates independent ownership. Garbage collection alone cannot enforce these access rules.",
    "Copying a descriptor is not the same as copying its backing storage."
  ],
  [
    "What does atto run do?",
    [
      "Invokes attoc and then executes the resulting binary",
      "Interprets each source statement",
      "Only generates native headers",
      "Runs a binary without considering compilation"
    ],
    [
      0
    ],
    "The intended atto run workflow builds through attoc and then executes the produced binary, conceptually exec <binary> on a suitable native host. A driver may reuse valid build artifacts; the exact launch mechanism can vary by target. It is not an interpreter.",
    "Think of a build step followed by a launch step."
  ],
  [
    "Which compiler is intended for ephemeral Lambda functions and small CLI tools?",
    [
      "atto-source.mini",
      "atto-source.mlir",
      "atto-source.lean",
      "OresVM"
    ],
    [
      0
    ],
    "atto-source.mini is the lightweight, task-oriented compiler intended for short-lived workloads such as command-line utilities and ephemeral functions. Such workloads prioritize startup and small deployment footprint over long-running actor infrastructure. Actual performance requires benchmarks.",
    "Think about the compiler designed for minimal, task-oriented workloads."
  ],
  [
    "Which are suitable use cases for long-running actors?",
    [
      "Web Socket connection management",
      "Durable actor state",
      "Recoverable and replayable systems",
      "Stateful computation and workflows",
      "Device sessions and industrial control",
      "Agent memory and orchestration",
      "Persistent multiplayer sessions",
      "Guaranteeing exactly-once external effects without a protocol"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5,
      6
    ],
    "Long-running actors maintain logical identity and state across messages. They can manage connections, workflows, sessions, devices and agents; durable variants can checkpoint and recover. Replay requires suitable event records and deterministic or recorded effects. Long lifetime alone does not guarantee durability or exactly-once external effects.",
    "Look for workloads that benefit from retaining identity or state across events."
  ],
  [
    "What is the difference between serial actor execution and single-thread affinity?",
    [
      "Serial execution admits one message at a time",
      "Thread affinity restricts execution to one selected worker thread",
      "They are independent scheduling constraints",
      "An actor restricted to one worker thread automatically processes only one message at a time",
      "Every serial actor must permanently execute on the same worker thread"
    ],
    [
      0,
      1,
      2
    ],
    "Serial admission limits logical message processing to one invocation at a time. Thread affinity restricts which physical pool worker may execute the actor. A serial actor may move between workers when allowed, while an actor restricted to one worker thread could interleave multiple message invocations across suspension points unless serial admission is also enabled. The two policies can be combined.",
    "Separate logical message admission from physical worker selection."
  ],
  [
    "What is a TenantVM in Atto?",
    [
      "A logical tenant execution and isolation boundary hosted by OresVM",
      "A container for tenant actors, lifecycle and resource policies",
      "A boundary that can restrict host capabilities according to its isolation profile",
      "An execution environment that can coexist with other TenantVMs in one OS process",
      "Always a separate hardware virtual machine",
      "An interpreter required to execute Atto source",
      "A guarantee that every tenant has identical security isolation regardless of profile"
    ],
    [
      0,
      1,
      2,
      3
    ],
    "A TenantVM is a logical guest environment for a tenant's compiled Atto application and actors. OresVM hosts scheduling and capability services; multiple TenantVMs can coexist in one OS process, potentially sharing runtime infrastructure and executable code while maintaining tenant-specific state and policies. Trusted shared, trusted isolated and untrusted WASM profiles can enforce different boundaries. TenantVM lifecycle can support recovery and hibernation where implemented. A TenantVM is not necessarily a hardware VM, and isolation guarantees depend on the selected profile and its qualification.",
    "Distinguish a logical tenant boundary from an OS process, a hardware VM and a source interpreter."
  ],
  [
    "How does Atto differ from Rust, and what do they have in common? (Pick true statements)",
    [
      "Actor-native primitives and separate actor heaps",
      "Object parameters borrowed by default",
      "Integrated supervision",
      "Automatic reclamation without tracing GC, a goal shared with Rust",
      "Rust requires tracing GC",
      "Rust cannot implement actors",
      "Actor boundaries as additional incremental compilation units"
    ],
    [
      0,
      1,
      2,
      3,
      6
    ],
    "Rust and Atto both pursue memory safety without requiring tracing GC. Rust uses ownership and explicit borrowing in its type system; Atto intends default object borrowing and actor-native isolation, supervision and incremental boundaries. Rust libraries can implement actor systems, so the difference is built-in architecture, not impossibility in Rust. Automatic reclamation is a similarity rather than a unique differentiator.",
    "Compare built-in abstractions and shared goals, not what libraries can implement."
  ],
  [
    "What does rebind permit in Atto?",
    [
      "Reassign a local parameter to a different referent",
      "Give the compiler an opportunity to avoid unnecessary reference materialization for ordinary borrows",
      "Automatically deep-copy an object",
      "Change the caller's original binding",
      "Automatically grant mutable access to fields",
      "Separate binding reassignment from object mutation"
    ],
    [
      0,
      1,
      5
    ],
    "An ordinary borrowed object parameter does not grant local rebinding permission. A declaration such as rebind Person p permits set p = bob, subject to ownership and lifetime checks, without changing the caller's binding. Java passes reference values by value, allowing local reassignment without copying the object. Atto makes that permission explicit; this can help avoid unnecessary reference materialization but does not guarantee zero machine-level pointer moves. Java and Rust optimizers can also remove redundant copies.",
    "Changing which object a binding refers to differs from changing the object itself."
  ],
  [
    "How do Rust Send and Sync relate to Atto actor ownership?",
    [
      "Send permits safe transfer across threads",
      "Sync permits safe sharing of references across threads",
      "Atto actor heaps introduce additional ownership boundaries",
      "Typed messages can transfer ownership across actor boundaries",
      "Separate heaps eliminate all concurrency safety requirements",
      "Atto native threads still need thread-safety rules"
    ],
    [
      0,
      1,
      2,
      3,
      5
    ],
    "Rust Send describes safe transfer across threads; Sync means shared references can safely be sent across threads. Atto additionally establishes actor heap boundaries and typed message transfer contracts. Rust can implement isolated actor heaps too. Atto native threads, where permitted, still require synchronization and ownership checks, as do concurrent handlers within an actor.",
    "A thread boundary is not necessarily a heap boundary."
  ],
  [
    "Why might Atto potentially compile faster than Rust?",
    [
      "Actor boundaries can localize borrow checking",
      "Separate heaps restrict cross-actor mutable aliasing",
      "Stable message contracts can reduce incremental invalidation",
      "Atto's isolated actor heaps and typed message boundaries provide additional actor-level units for parallel ownership analysis, beyond conventional package and module boundaries",
      "Atto does not need type checking",
      "Atto can ignore lifetime safety"
    ],
    [
      0,
      1,
      2,
      3
    ],
    "Packages, namespaces and actors can provide incremental analysis boundaries. Typed message interfaces and separate heaps can limit how far ownership analysis propagates. Changed ABI, effects or ownership contracts still require invalidation. This is a potential architectural advantage, not a measured general speed advantage over Rust.",
    "Consider how much analysis is needed after a local change."
  ],
  [
    "What does zero-GC mean in Atto?",
    [
      "Memory can be reclaimed automatically",
      "The compiler determines safe reclamation points where possible",
      "No tracing garbage collector is required",
      "Every allocation must be manually freed",
      "Actor heap lifetimes offer reclamation opportunities",
      "Memory leaks are impossible in every program"
    ],
    [
      0,
      1,
      2,
      4
    ],
    "Atto targets automatic compiler-managed reclamation without tracing GC. Ownership analysis, lifetime analysis, generated destruction and actor heap lifecycle can cooperate to reclaim resources. This shares fundamental goals with Rust and differs from tracing collectors used in Java, Go and Erlang. It does not guarantee absence of all leaks.",
    "Automatic memory management need not mean tracing garbage collection."
  ],
  [
    "How do tasks, actors and native threads differ in Atto? (Pick true statements)",
    [
      "Tasks represent units of computation",
      "Actors provide identity, message handling and isolated state",
      "Native threads are OS scheduling resources",
      "Every actor requires its own native thread",
      "Tasks and actors can use shared thread pools",
      "Native threads are preferred for every application"
    ],
    [
      0,
      1,
      2,
      4
    ],
    "Tasks and actors express logical concurrency, while native threads provide physical execution resources. OresScheduler can dispatch independent work onto shared workers. Native threads are available in appropriate host contexts but direct native thread creation is not intended inside TenantVMs. Actor serialization and thread affinity are separate scheduling policies.",
    "Logical concurrency differs from physical execution."
  ],
  [
    "Why distinguish suspending and non-suspending functions?",
    [
      "Suspension affects resource lifetimes",
      "Suspension affects cancellation behavior",
      "The compiler needs execution-effect information",
      "All functions should hide suspension",
      "Explicit contracts help prevent accidental blocking or suspension",
      "Suspension always creates an OS thread"
    ],
    [
      0,
      1,
      2,
      4
    ],
    "Atto preserves explicit execution and effect coloring for functions, methods and routines. A suspends fnc exposes possible suspension so callers and compilers can reason about resource retention, cancellation and borrowing across suspension. Execution polymorphism must preserve relevant contracts rather than hide them.",
    "Consider what happens to borrowed resources when execution temporarily stops."
  ],
  [
    "Why support callback invocation cardinality contracts?",
    [
      "Express whether a callback may run zero, one or multiple times",
      "Determine captured resource lifetimes",
      "Prevent repeated consumption of owned resources",
      "Improve closure allocation and reclamation opportunities",
      "Guarantee every callback runs exactly once",
      "Improve correctness across cancellation"
    ],
    [
      0,
      1,
      2,
      3,
      5
    ],
    "Invocation contracts let the compiler reason about callback counts along control-flow paths. A closure consuming an exclusively owned resource cannot consume it twice. A callback that may never run needs a cleanup path. These contracts can inform escape analysis, allocation and cancellation-safe retirement. Language comparison: Kotlin has experimental callsInPlace contracts with EXACTLY_ONCE, AT_MOST_ONCE and AT_LEAST_ONCE; these inform caller analysis but should not be confused with a general proof of the implementation's promise. Rust's FnOnce allows a consuming call at most once through that bound, but the closure can be dropped without calling it; Fn and FnMut permit repeated calls without guaranteeing a minimum. Java, C#, Go, JavaScript, TypeScript, Python and C++ ordinary callback types do not express or enforce a general invocation-count contract; particular APIs, static analyzers and custom wrappers may impose additional rules. Atto's intended distinction is verified invocation counts integrated with ownership, capture lifetimes, cancellation and reclamation, rather than merely trusting documentation. Exact guarantees depend on the declared normal-return, failure and cancellation paths. References: https://kotlinlang.org/api/latest/jvm/stdlib/kotlin.contracts/-invocation-kind/ and https://doc.rust-lang.org/core/ops/function/trait.FnOnce.html.",
    "What if a callback captures a resource that can only be consumed once?"
  ],
  [
    "What are potential benefits of hot-loading actors and supervisors?",
    [
      "Update parts of an application without restarting the entire process",
      "Preserve unaffected actors and connections",
      "Support controlled upgrades",
      "Support versioned state migration",
      "Eliminate compatibility checks",
      "Reduce deployment disruption"
    ],
    [
      0,
      1,
      2,
      3,
      5
    ],
    "Actor and supervision boundaries can become deployment units. Safe hot loading requires compatible message interfaces, state schemas, ownership rules, and controlled handling of in-flight invocations. Unaffected actors may continue operating when the upgrade protocol permits it; this is an intended capability, not a guarantee for every upgrade.",
    "Imagine an application with thousands of active Web Socket connections."
  ],
  [
    "Why can a long-running Atto process contain application and infrastructure actors?",
    [
      "Infrastructure services can themselves be actors",
      "Both can use common supervision primitives",
      "Actors can manage routing, storage and reconciliation",
      "Every infrastructure component needs a separate OS process",
      "Isolated tenants can potentially share runtime infrastructure",
      "The architecture can reduce unnecessary deployment boundaries"
    ],
    [
      0,
      1,
      2,
      4,
      5
    ],
    "Atto's infrastructure vision allows application and infrastructure actors within a process or fleet. Independently supervised actors can manage sessions, workflows, routing, storage replication and reconciliation. Shared runtime infrastructure may reduce overhead, but distributed fault domains, external storage and stronger isolation remain necessary where appropriate.",
    "What if infrastructure is itself part of the actor system?"
  ],
  [
    "Why does the Atto ecosystem use many repositories? Select all that apply.",
    [
      "Different AGENTS.md instructions for different contexts",
      "Different permissions, security boundaries and ownership",
      "Independent deployment and release schedules",
      "Large monorepos can become cumbersome to navigate and build",
      "AI agents and automation can reduce multi-repository coordination costs",
      "Decouple components that should evolve independently",
      "Every source file needs its own repository",
      "Multiple repositories automatically eliminate dependency problems"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5
    ],
    "Repository boundaries can align with ownership, security, release cadence and architectural interfaces. Focused AGENTS.md files help agents work within the relevant context, although monorepos can also use nested instructions. AI agents can help coordinate cross-repository changes, but do not remove the need for integration tests and dependency management. Independent repositories are useful when independence is real, not merely organizational.",
    "Think about ownership, deployment, context and coupling."
  ],
  [
    "What are the downsides of managing many repositories? Select all that apply.",
    [
      "Cross-repository changes may require coordinated pull requests and releases",
      "Dependency version skew and incompatible interfaces",
      "Duplicated CI, configuration and governance maintenance",
      "Harder cross-repository refactoring, discovery and integration testing",
      "More administrative overhead and potential policy drift",
      "Multiple repositories make independent deployment impossible",
      "Every multi-repository system necessarily performs worse at runtime"
    ],
    [
      0,
      1,
      2,
      3,
      4
    ],
    "Multi-repository architectures trade local autonomy for coordination costs. A change spanning a compiler, runtime and conformance suite may need compatible versions, ordered merges and integration evidence. Automation can mitigate these costs but cannot make separate commits atomic. Repository layout alone does not determine runtime performance.",
    "Consider a change that must land consistently in several repositories."
  ],
  [
    "Which Atto components are reasonable candidates for consolidation into focused monorepos? Select all that apply.",
    [
      "Compiler-internal crates and helpers that always change and release together",
      "Tightly coupled scheduler/runtime modules with the same ownership and release lifecycle",
      "Closely related SDK modules for the same language that share a build and version",
      "Small infrastructure modules with frequent atomic changes and identical access requirements",
      "Public and private infrastructure implementations regardless of access policy",
      "All independent compiler backends simply because they implement Atto",
      "Unrelated services with different owners and deployment schedules"
    ],
    [
      0,
      1,
      2,
      3
    ],
    "Consolidation candidates should be identified from actual co-change history, dependency cycles, shared build graphs, ownership, access policy and release cadence. For example, compiler-internal helpers, tightly coupled runtime modules, same-language SDK packages and closely related infrastructure modules may benefit from a focused monorepo. Independent compiler backends and cross-backend conformance suites can retain separate ownership and qualification boundaries; public and private infrastructure must not be combined in ways that expose private source. These are candidate categories, not approved repository migrations. Nested AGENTS.md and path-scoped CI can preserve local context inside a monorepo.",
    "Look for components that must change atomically and share security and release boundaries."
  ],
  [
    "In \"Atto PL\" or \"AttoPL\", what does PL stand for?",
    [
      "Programming language",
      "Partial limitation",
      "Parametric lineage",
      "Panda lambda",
      "Privileged loanshark"
    ],
    [
      0
    ],
    "PL stands for programming language. Atto PL identifies the Atto programming language, distinguishing it from other projects in the broader Atto ecosystem.",
    "Think about what kind of software Atto itself is."
  ],
  [
    "Which potential benefits follow from Atto's actor-owned heaps and strict typed message boundaries?",
    [
      "Local ownership, borrow and lifetime analysis",
      "Actor-level incremental compilation alongside packages and namespaces",
      "Parallel compilation of independent actor units",
      "Early cutoff when a private edit leaves interface fingerprints unchanged",
      "Actor-scoped verification with reusable certificates",
      "Independent actor upgrades with compatibility checks",
      "Automatic elimination of all data races, including host code",
      "Guaranteed faster cold builds than every other language",
      "Reduced cross-actor mutable aliasing",
      "No need to validate message schemas or effects"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5,
      8
    ],
    "Isolation partitions ownership and alias analysis. Typed interfaces can also define compilation dependencies, proof contracts and deployment boundaries. A private implementation edit can potentially rebuild only its actor while unchanged contracts permit reuse of dependent results. This requires compiler, proof and loader support; heap isolation alone does not guarantee speed, safety of host code or independent upgrades.",
    "Think of memory, compilation, verification and deployment as four boundaries that could align."
  ],
  [
    "What must hold for actor-granular compilation, verification and hot deployment to be sound?",
    [
      "No mutable references into another actor heap",
      "Owned transfers, frozen immutable values or explicit capability handles",
      "Typed and versioned message protocols",
      "Separate interface, implementation and proof fingerprints",
      "Dependency cycles handled as strongly connected components where necessary",
      "Explicit versioned shared dependencies and foreign-code boundaries",
      "Composable proofs keyed to code, contracts and trusted base",
      "Protocol and state compatibility, migration and generation fencing",
      "Unrestricted cross-actor specialization without dependency tracking",
      "Treat every private edit as a guaranteed zero-cost rebuild"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5,
      6,
      7
    ],
    "Separate heaps are necessary but not sufficient. The compiler must enforce sendability and track protocol, effects, capabilities, ABI, target and shared dependencies. Cyclic dependencies may require joint analysis. Proof reuse requires valid assumptions, and upgrades require compatible protocols and state plus fencing. Actor-local specialization is useful; cross-boundary specialization must not silently defeat invalidation.",
    "Look for enforceable boundaries and explicit dependencies, not unconditional performance promises."
  ],
  [
    "Which measurements would substantiate the claim that isolation is the build system?",
    [
      "Number of actors recompiled after one private handler edit",
      "Number of downstream actors re-typechecked",
      "Proof certificates reused and rechecked",
      "Incremental rebuild latency at p50 and p95",
      "Live upgrade latency and message loss under a defined workload",
      "Exact affected protocol dependencies after a schema change",
      "Cold-build time and binary size alongside incremental results",
      "Reproducible comparison against relevant language and runtime baselines",
      "A claim that every actor is always independently deployable",
      "Counting repository stars as proof of compiler speed"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5,
      6,
      7
    ],
    "A useful benchmark would use a large typed actor graph, change one private handler, and measure whether only that actor rebuilds and re-verifies while other results are reused. Then change a schema and measure the actual invalidation set. Include cold builds, linking, runtime versions, workload, delivery guarantees and reproducible baselines. The one-actor rebuild and zero-message-loss upgrade are targets to demonstrate, not established results.",
    "Prefer reproducible measurements of the actual edit-to-deployment path."
  ],
  [
    "How is Atto application code organized? (Pick true statements)",
    [
      "Applications are composed of packages",
      "Packages contain namespaces",
      "Namespaces contain modules",
      "Modules organize declarations and implementations such as actors, functions and types",
      "Every namespace must be a separate application",
      "Every module must run in a separate OS process",
      "Logical code organization and runtime actor isolation are distinct concepts"
    ],
    [
      0,
      1,
      2,
      3,
      6
    ],
    "The intended logical hierarchy is application → package → namespace → module. Modules organize declarations and implementations. This hierarchy does not imply a separate process for each module or prescribe a one-to-one mapping to source files. Actor isolation is a separate runtime and semantic boundary. The v3 specification confirms namespaces belong to exactly one package, and app, CLI and library are all package kinds. File-local namespaces are the default; named scopes may span files within a package. The module hierarchy is an intended teaching model, not independently established by that specification.",
    "Think from the complete application down to its code organization units."
  ],
  [
    "How do Atto modules compare with Rust modules? (Pick true statements)",
    [
      "Both languages use modules to organize code and declarations",
      "Rust modules form a potentially nested tree within a crate",
      "Atto's intended hierarchy explicitly places modules within namespaces within packages",
      "Rust modules can be declared inline or loaded from source files",
      "A Rust Cargo package may contain multiple crates",
      "Atto modules automatically create isolated actor heaps",
      "Rust modules cannot contain functions or types",
      "Atto actor boundaries provide an additional intended ownership and incremental compilation boundary beyond code organization"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      7
    ],
    "Both languages organize code into modules. Rust uses a crate-rooted module tree; a Cargo package can contain a library crate and binary crates. Atto's intended organization distinguishes applications, packages, namespaces and modules. Actor isolation is a separate semantic boundary, not a property of every module. Rust also supports incremental and parallel compilation; the proposed Atto distinction is actor-granular analysis, not exclusive access to those techniques. The Atto hierarchy is a design description, not a claim of verified implementation parity.",
    "Compare logical code organization with compilation and runtime isolation boundaries."
  ],
  [
    "How do Atto manifests compare with manifests in other languages? (Pick true statements)",
    [
      ".atto.toml is an Atto application manifest",
      ".atto.pkg.toml identifies an importable library or SDK package",
      ".atto.cli.toml identifies a runnable CLI tool package",
      "package.json describes a Node.js package or application project, including dependencies and scripts",
      "Cargo.toml describes a Rust package or workspace and its configuration",
      "go.mod declares a Go module and its module dependencies",
      "All these manifest formats have identical semantics",
      "Every Atto package manifest must describe an independently running application"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      5
    ],
    "The package manifests v3 specification defines three package kinds: .atto.toml for an app/project with [entrypoints].main; .atto.pkg.toml for an importable library/SDK with no runnable entry; .atto.cli.toml for a CLI command with [cli].name. Exactly one manifest is allowed per package folder. Only libraries are intended to be importable; nested manifests start new packages. All three kinds own namespaces and incremental cache domains. Java implementation is reported in the specification, with app/CLI import rejection not yet enforced; other backends are marked NOT_EXECUTED. Node.js package.json describes metadata, dependencies and scripts; Rust Cargo.toml describes packages/workspaces; Go go.mod defines a module and dependency requirements. Source: https://github.com/atto-lang/atto-spec/blob/main/language/package-manifests-and-namespace-scopes-v3.md.",
    "Distinguish application, package and CLI configuration from other ecosystems' package or module manifests."
  ],
  [
    "How do Left-Right data structures compare with mutexes and reader-writer locks? (Pick true statements)",
    [
      "A mutex normally permits one holder at a time",
      "A reader-writer lock permits concurrent readers or an exclusive writer",
      "Left-Right maintains two representations so readers can access a published side while a writer updates the other",
      "Before modifying the formerly published side, a writer must ensure its previous readers have departed",
      "Left-Right can be attractive for read-heavy workloads but adds memory and update costs",
      "Left-Right automatically makes all writes wait-free",
      "Left-Right guarantees that every read sees the newest uncommitted write",
      "Actor-local state and message passing may eliminate the need for shared-memory synchronization in some designs"
    ],
    [
      0,
      1,
      2,
      3,
      4,
      7
    ],
    "A mutex serializes access; a reader-writer lock allows multiple readers but excludes writers while readers hold the lock. A typical Left-Right design serializes writers, updates an inactive replica, publishes it, waits for readers of the former active replica to depart, and brings that replica up to date. Readers observe a consistent published representation, not uncommitted changes. Reader progress guarantees depend on the implementation; writers may wait for readers. Replication and repeated updates cost memory and work. Actor isolation can avoid some shared-memory synchronization, but concurrent actors and host resources still need appropriate synchronization. This is a general data-structure comparison, not a claim that Atto currently ships a qualified Left-Right primitive.",
    "Consider whether readers and writers access the same representation at the same time."
  ]
];
const explanationDiagrams = {
"How do Left-Right data structures compare with mutexes and reader-writer locks? (Pick true statements)": "MUTEX\n Reader OR Writer --> [ lock ] --> [ data ]\n\nREADER-WRITER LOCK\n R1 + R2 --> [ read lock ] --> [ data ]\n Writer waits for exclusive access.\n\nLEFT-RIGHT\n Readers --> [ LEFT: published ]\n Writer  --> [ RIGHT: updating ]\n                  |\n               publish\n                  v\n New readers --> [ RIGHT: published ]\n Old readers --> [ LEFT: drain ]\n Writer waits, then updates LEFT.\n\n Two replicas; serialized writers.",
  "How do Atto manifests compare with manifests in other languages? (Pick true statements)": "ATTO (intended)\nApplication  --> .atto.toml\n  Package    --> .atto.pkg.toml\nCLI config   --> .atto.cli.toml\n\nOTHER ECOSYSTEMS\nNode.js package/project --> package.json\nRust package/workspace  --> Cargo.toml\nGo module               --> go.mod",
  "How do Atto modules compare with Rust modules? (Pick true statements)": "RUST                       ATTO (intended)\nCargo package              Application\n  +-- Crate                  +-- Package\n      +-- Root module            +-- Namespace\n          +-- Module                 +-- Module\n              +-- Submodule              +-- Declarations\n\nModules organize code in both languages.\nAtto actor isolation is an additional boundary.",
  "How is Atto application code organized? (Pick true statements)": "Application\n  +-- Package\n       +-- Namespace\n            +-- Module\n                 +-- Actors / functions / types",
  "Do all actors live in separate heaps in Atto?": "Actor A [private heap]     Actor B [private heap]\n        |                         ^\n        +---- typed message ------+\n        No shared mutable heap references",
  "Do all actors have a supervisor in Atto?": "Root supervisor\n  +-- Supervisor A\n  |     +-- Actor A1\n  |     +-- Actor A2\n  +-- Actor B",
  "Can an actor also be a supervisor?": "Supervisor\n  +-- Actor / supervisor\n        +-- Child actor",
  "What should happen when a mailbox or stdio channel is full?": "Sender --> [ bounded channel ] --> Receiver\n                    FULL\n                     |\n           suspend / capacity error\n           (according to send contract)",
  "What is the intended role of OresVM?": "OS process\n  OresVM (host)\n    +-- Scheduler and host capabilities\n    +-- TenantVM A --> Actors\n    +-- TenantVM B --> Actors",
  "What does copy! represent?": "Owner ----> [ object ] <---- Read view\n                     <---- Read view\n             No writer while shared",
  "What does copy!! represent?": "Original owner --> [ object A ]\n                         | deep copy\n                         v\nNew owner -------> [ object B ]\n                   Independent storage",
  "Which ownership arrangements are allowed?": "Exclusive phase:   Writer --> [ value ]\nShared phase:      Reader --> [ value ]\n                   Reader --> [ value ]\n                   No concurrent writer",
  "Why use separate actor heaps?": "[ Actor A heap ] -- typed transfer --> [ Actor B heap ]\n   local analysis                         local analysis\n                no mutable alias edge",
  "What does checkpoint! aim to support?": "Actor state --> Consistent checkpoint\n                       |\n                       v\n                 Durable storage\n                       |\n                       v\n                 Restore actor",
  "What does migrate! aim to support?": "Source actor --> checkpoint / transfer --> Target actor\n     |                                          |\n     +------ fence old generation --------------+\n                      then activate",
  "What is the purpose of incarnation fencing?": "Generation 7 --> rejected after fence\nAuthority: current generation = 8\nGeneration 8 --> accepted",
  "Does Atto require one OS process per tenant?": "One OS process\n  +-- Shared runtime\n  +-- TenantVM A --> private actor heaps\n  +-- TenantVM B --> private actor heaps\n  +-- TenantVM C --> private actor heaps",
  "What is the intended compilation model?": "Atto source --> AOT compiler --> Target executable\n                                      |\n                                      v\n                                Execution\n                                      |\n                              Optional JIT for\n                       optimization / instrumentation\n                            / metadata operations",
  "Which are useful incremental compilation boundaries?": "Package\n  +-- Namespace\n        +-- Actor A [build unit]\n        +-- Actor B [build unit]\n        +-- Actor C [build unit]",
  "What does shard! tensor over a mesh aim to express?": "Tensor --> shard across mesh\n          +------+------+ \n          | A    | B    |\n          +------+------+ \n          | C    | D    |\n          +------+------+",
  "What does atto build do?": "atto build --> attoc --> executable artifact",
  "How is incremental compilation intended to work in Atto?": "Edit Actor A --> Recompile A --> Interface hash\n                                    |\n                     unchanged -----+----- changed\n                         |                    |\n                     reuse B,C          invalidate dependents",
  "How does Atto's borrow checking address shallow-copy aliasing problems familiar from Go?": "GO: shallow copy of a slice descriptor\n\n  a ----+\n        +----> [ 10 | 20 | 30 ]  shared backing array\n  b ----+             ^\n                      |\n                 b[1] = 99\n\n  a[1] now reads 99 too.\n\nATTO: copy! (shared readable views)\n\n  a ----+\n        +----> [ 10 | 20 | 30 ]  read-only while shared\n  b ----+\n\n  Write through either view: rejected while shared.\n\nATTO: copy!! (independent owned copy)\n\n  a ---------> [ 10 | 20 | 30 ]\n  b ---------> [ 10 | 99 | 30 ]\n\n  Mutating b does not change a.",
  "What does atto run do?": "atto run --> attoc --> executable --> launch",
  "What is a TenantVM in Atto?": "OresVM host\n  +-- TenantVM A [capabilities / lifecycle]\n  |     +-- Actor A [heap]\n  |     +-- Actor B [heap]\n  +-- TenantVM B [capabilities / lifecycle]",
  "How do Rust Send and Sync relate to Atto actor ownership?": "Rust threads:  Thread A -- Send/Sync -- Thread B\nAtto actors:   Heap A ---- typed send ---> Heap B\n               Local ownership            Local ownership",
  "Why might Atto potentially compile faster than Rust?": "Actor A edit --> Local ownership check --> Codegen A\n                      |\n               stable interface\n                      |\n               reuse B and C (target)",
  "What does zero-GC mean in Atto?": "Allocate --> Own / borrow --> Lifetime ends\n                                  |\n                                  v\n                          Compiler-planned reclaim",
  "How do tasks, actors and native threads differ in Atto? (Pick true statements)": "Actor identity / state\n  +-- Task A\n  +-- Task B\n       |\n       v\nRuntime scheduler --> OS worker threads",
  "Why distinguish suspending and non-suspending functions?": "Invocation --> work --> suspend --> resume --> finish\n                         |\n                   worker can run other work",
  "Why support callback invocation cardinality contracts?": "Callback contract --> allowed invocation count\n                       0 / 1 / multiple\n                              |\n                       capture lifetime checks",
  "What are potential benefits of hot-loading actors and supervisors?": "Actor image v1 --> compatibility check --> Actor image v2\n                          |\n                   state migration / fencing\n                   rollback if needed",
  "Why can a long-running Atto process contain application and infrastructure actors?": "One Atto process\n  +-- Application actors\n  +-- Infrastructure actors\n  +-- Runtime / supervision\n       External services where required",
  "Which potential benefits follow from Atto's actor-owned heaps and strict typed message boundaries?": "Actor-owned heap + typed protocol\n          |\n          +-- Local ownership analysis\n          +-- Incremental compilation\n          +-- Composable verification\n          +-- Compatible live upgrade",
  "What must hold for actor-granular compilation, verification and hot deployment to be sound?": "Actor A <-- typed protocol --> Actor B\n   |                              |\nCode + contract              Code + contract\n   |                              |\nProof certificate            Proof certificate\n   +-------- composition ---------+\n       Versioned dependencies / trusted base",
  "Which measurements would substantiate the claim that isolation is the build system?": "Private edit --> Build A --> Verify A --> Deploy A\n                    |           |           |\n                count/time   proof reuse   loss/latency\nSchema edit --> Measure affected protocol edges"
};
const $ = id => document.getElementById(id);
let i=0, score=0, answered=false;
const history=new Map();
function current(){if(!history.has(i))history.set(i,{order:shuffle(questions[i][1].map((_,n)=>n)),selected:[],graded:false,hint:false,explanation:false});return history.get(i);}
function saveView(){const s=current();s.selected=[...$('options').querySelectorAll('input:checked')].map(x=>Number(x.value));s.hint=$('hint-box').open;s.explanation=$('explanation-box').open;}
function shuffle(a){for(let j=a.length-1;j>0;j--){const k=Math.floor(Math.random()*(j+1));[a[j],a[k]]=[a[k],a[j]];}return a;}
const difficultyByQuestion=new Map(questions.map((q,n)=>[q[0],n<33?'Fundamentals':([34,35,36,39,40,47,48,49].includes(n)?'Advanced':'Intermediate')]));
shuffle(questions);

// Render known language constructs as inline code, without parsing HTML.
function formatCode(node,text){
 const pattern=/(?:\.atto\.pkg\.toml|\.atto\.toml|\.atto\.cli\.toml\b|\bpackage\.json\b|\bCargo\.toml\b|\bgo\.mod\b|\b(?:checkpoint|fork|migrate|copy|shard|replicate)!!?|\bdefine serial actor\b|\bsuspends fnc\b|\b(?:atto build|atto run|attoc|rebind|atto-source\.mini)\b|(?<![\w.])\.atto(?:h|\.h)?\b)/g;
 node.replaceChildren();let offset=0;
 for(const match of text.matchAll(pattern)){
  node.append(document.createTextNode(text.slice(offset,match.index)));
  const code=document.createElement("code");code.textContent=match[0];node.append(code);offset=match.index+match[0].length;
 }
 node.append(document.createTextNode(text.slice(offset)));
}


const hintSamples=[
 [/What does copy!!/, "let original = new Parcel();\nlet detached = copy!! original;\n// How are the two values related?"],
 [/What does copy!(?!\!)/, "val source = new Point();\nval copied = copy! source;\n// How are the two values related?"],
 [/What does rebind/, "fnc choose(rebind Person p, Person bob, bool change): int {\n    if change { set p = bob; }\n    return p.value;\n}"],
 [/What does define serial actor/, "define serial actor Counter\n    // Message handlers go here.\nend"]
];
function renderHintSample(question){
 const pre=$("hint-code"),code=pre.querySelector("code"),sample=hintSamples.find(([pattern])=>pattern.test(question))?.[1];
 pre.hidden=!sample;code.replaceChildren();if(!sample)return;
 const tokens=/(\/\/[^\n]*|\b(?:let|val|new|fnc|if|return|set|rebind|define|serial|actor|end)\b|\bcopy!!?|\b\d+\b|\b(?:Person|Counter|Parcel|Point|int|bool)\b)/g;
 let offset=0;for(const m of sample.matchAll(tokens)){
 code.append(document.createTextNode(sample.slice(offset,m.index)));
 const span=document.createElement("span");span.className=m[0].startsWith("//")?"syntax-comment":/^\d/.test(m[0])?"syntax-number":/^[A-Z]/.test(m[0])?"syntax-type":"syntax-keyword";span.textContent=m[0];code.append(span);offset=m.index+m[0].length;
 }code.append(document.createTextNode(sample.slice(offset)));
}

function show(){
 const state=current();answered=state.graded;
 const [question,options,correct,explanation,hint]=questions[i];
 $("progress").textContent="Question "+(i+1)+" of "+questions.length;
 $("bar").max=questions.length; $("bar").value=[...history.values()].filter(s=>s.graded).length;
 formatCode($("question"),question); $("difficulty").textContent=difficultyByQuestion.get(question);
 $("hint").textContent=correct.length>1?"Select all that apply.":"Select one answer.";
 formatCode($("clue"),hint);renderHintSample(question); $("hint-box").open=state.hint;
 $("actor-diagram").hidden=!(question.includes("define serial actor")||question.includes("single-thread affinity")); $("rebind-diagram").hidden=!question.startsWith("What does rebind"); formatCode($("explanation"),explanation);const diagram=explanationDiagrams[question];$("text-diagram").hidden=!diagram;$("text-diagram").textContent=diagram||""; $("explanation-box").open=false; $("explanation-box").hidden=true;
 const field=$("options"); field.replaceChildren();
 const legend=document.createElement("legend"); legend.textContent="Choose your answer";field.append(legend);
 for(const n of state.order){
  const label=document.createElement("label"),input=document.createElement("input");
  input.type=correct.length>1?"checkbox":"radio";input.name="answer";input.value=n;
  input.checked=state.selected.includes(n);const choice=document.createElement("span");choice.className="choice-text";formatCode(choice,options[n]);label.append(input,choice);field.append(label);
 }
 $("feedback").textContent="";$("feedback").className="";$("check").disabled=false;$("edit").hidden=true;$("next").hidden=true;$("back").disabled=i===0;if(answered)renderFeedback(state.selected);$("explanation-box").open=state.explanation;$("question").focus();
}
function renderFeedback(selected){
 const [,options,correct]=questions[i];
 const hits=selected.filter(n=>correct.includes(n)).length,wrong=selected.length-hits,missing=correct.length-hits;
 const ok=wrong===0&&missing===0;
 $("feedback").className=ok?"feedback-correct":hits?"feedback-partial":"feedback-wrong";
 $("feedback").textContent=ok?"Correct!":(hits?"Not quite. ":"Incorrect. ")+hits+" of "+correct.length+" correct choices selected; "+wrong+" incorrect; "+missing+" missed.";
 for(const input of $("options").querySelectorAll("input")){
  input.disabled=true;const right=correct.includes(Number(input.value));
  if(right||input.checked){const label=input.parentElement;label.classList.add(right?(input.checked?"choice-right":"choice-missed"):"choice-wrong");const marker=document.createElement("span");marker.className=right?(input.checked?"right":"missed"):"wrong";marker.textContent=right?(input.checked?"Correct choice":"Missed correct choice"):"Incorrect choice";label.append(marker);}
 }
 $("bar").value=[...history.values()].filter(s=>s.graded).length;$("check").disabled=true;$("edit").hidden=false;$("explanation-box").hidden=false;$("next").hidden=false;$("next").textContent=i===questions.length-1?"See results":"Next question";
}
$("check").addEventListener("click",()=>{
 if(answered)return;saveView();const state=current(),selected=state.selected;
 if(!selected.length){$("feedback").textContent="Choose an answer first.";return;}
 answered=true;state.graded=true;const correct=questions[i][2];if(selected.length===correct.length&&correct.every(n=>selected.includes(n)))score++;
 renderFeedback(selected);
});
$("edit").addEventListener("click",()=>{
 if(!answered)return;
 saveView();const state=current(),correct=questions[i][2];
 if(state.selected.length===correct.length&&correct.every(n=>state.selected.includes(n)))score--;
 state.graded=false;state.explanation=false;show();
});
$("back").addEventListener("click",()=>{if(i>0){saveView();i--;show();}});
$("next").addEventListener("click",()=>{if(!answered)return;saveView();if(++i<questions.length){show();return;}$("game").hidden=true;$("result").hidden=false;$("score").textContent=score+" / "+questions.length+" ("+Math.round(score/questions.length*100)+"%)";$("score").focus();});
$("retry").addEventListener("click",()=>{i=0;score=0;history.clear();shuffle(questions);$("result").hidden=true;$("game").hidden=false;show();});show();