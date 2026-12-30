"use strict";

// Keep each answer key, difficulty and walkthrough with its question when shuffling.
// Each Markdown list item traces one path. The hint leaves the last step open.
const questions = [
  {
    level: "Easy",
    prompt: "A project still ships Oreslang fixtures. Which migration choices preserve compatibility?",
    correct: ["Use .atto for new files", "Keep pinned .ores fixtures intact", "Preserve published wire identifiers"],
    alternatives: ["Rename published wire identifiers along with user-facing branding"],
    hint: "Which names do existing clients depend on?",
    explanation: "Atto was formerly Oreslang. An old client still sends the original identifier, so changing the brand must preserve the protocol it speaks.",
    diagram: `- **New file** → _choose suffix_ → .atto
- **Old fixture** → _preserve bytes_ → .ores`,
    example: `| Found in | Example | Contributor action |
| --- | --- | --- |
| Current guide | Oreslang | Use AttoLang |
| Legacy test | demo.ores | Keep filename |
| Runtime docs | OresVM | Keep name |`
  },
  {
    level: "Easy",
    prompt: "Which name belongs in a build guide for the developer command that drives the toolchain?",
    correct: ["atto"],
    alternatives: ["attoc", "atto-format"],
    hint: "Which tool coordinates the others?",
    explanation: "The naming contract assigns atto to the driver, attoc to the compiler and atto-format to the formatter. Availability varies by backend.",
    diagram: `- **Developer** → _build request_ → atto
- **Compiler** → _code generation_ → attoc
- **Formatter** → _source formatting_ → atto-format`
  },
  {
    level: "Intermediate",
    prompt: "A client imports a proposed .atto.h header. What must it check before calling a native library?",
    correct: ["Target layout and calling convention", "Ownership and borrow lifetimes", "Declared effects and runtime ABI"],
    alternatives: ["The private field layout behind every opaque handle"],
    hint: "What must both sides agree on when passing a buffer?",
    explanation: "A matching symbol can still accept a differently laid out buffer or retain it too long. Reject unsupported contracts.",
    diagram: `- **Buffer** → _how passed?_ → layout and ABI
- **Buffer** → _who frees it?_ → ownership contract`
  },
  {
    level: "Intermediate",
    prompt: "Which input should determine the declarations in a generated native header?",
    correct: ["Validated exports with their ABI contracts"],
    alternatives: ["All names in the source tree", "Symbols observed in one execution trace"],
    hint: "Would a test run visit every public entry point?",
    explanation: "Resolution identifies the public surface even for paths no test exercised. A source scan also picks up private names.",
    diagram: `- **Library** → _resolve exports_ → public declarations
- **Declarations** → _encode ABI_ → .atto.h`
  },
  {
    level: "Intermediate",
    prompt: "Which generated files describe a library’s semantic interface under the proposals?",
    correct: [".attoh for human readers", ".attoi for tools"],
    alternatives: [".atto.h for native linking", ".atto for editable source"],
    hint: "Who consumes each generated artifact?",
    explanation: "The semantic report and machine metadata come from the same declarations. Native linking uses a separate ABI header.",
    diagram: `- **Resolved API** → _human review_ → .attoh
- **Resolved API** → _tool input_ → .attoi`
  },
  {
    level: "Easy",
    prompt: "Two shared actors run in one pool. What stays private to each incarnation?",
    correct: ["Its actor heap", "The meaning of offsets into that heap"],
    alternatives: ["The pool’s worker list", "The common executable image"],
    hint: "What base address gives an offset meaning?",
    explanation: "Each incarnation has one heap. An unsigned 32-bit offset is relative to that heap even on a 64-bit host.",
    diagram: `- **Actor A** → _offset 32_ → A’s heap
- **Actor B** → _offset 32_ → B’s heap`
  },
  {
    level: "Intermediate",
    prompt: "A supervisor manages three workers. Which responsibilities belong to that relationship?",
    correct: ["Track the children", "Apply a restart policy after failure"],
    alternatives: ["Select recipients for group broadcasts", "Decide the dispatch order of ordinary application messages"],
    hint: "Who decides what happens after a child fails?",
    explanation: "Supervision records lifecycle authority. The scheduler assigns workers and ordinary messages follow their delivery routes.",
    diagram: `- **Child** → _failure notice_ → supervisor
- **Supervisor** → _apply policy_ → restart or stop`
  },
  {
    level: "Easy",
    prompt: "An actor also supervises children. Which state belongs in its actor heap?",
    correct: ["Its own application state"],
    alternatives: ["Every child’s mutable state", "The runtime’s authoritative child registry"],
    hint: "Separate the actor’s two roles.",
    explanation: "An actor can supervise other actors. Its heap follows from its actor role, while the runtime maintains supervision records.",
    diagram: `- **Actor** → _handles mail_ → own heap
- **Supervisor** → _tracks children_ → control plane`
  },
  {
    level: "Intermediate",
    prompt: "Which choices distinguish Atto’s target from a typical Erlang runtime?",
    correct: ["Bounded mailboxes by default", "Compiler-managed guest reclamation"],
    alternatives: ["Message passing between isolated workers", "Supervision of failed workers"],
    hint: "Which features do both actor models already share?",
    explanation: "Both models support messaging and supervision. Atto targets explicit mailbox limits and ownership-based reclamation, while Erlang normally uses unbounded mailboxes and garbage-collected process heaps.",
    diagram: `- **Atto** → _memory cleanup_ → ownership rules
- **Erlang** → _memory cleanup_ → garbage collection`
  },
  {
    level: "Easy",
    prompt: "A bounded channel is full and has no drop policy. Which send outcomes fit the operation used?",
    correct: ["A suspending send waits for space", "A nonblocking send reports that it cannot enqueue"],
    alternatives: ["A nonblocking send evicts the oldest item", "A suspending send expands the buffer"],
    hint: "What can a caller do if it cannot wait?",
    explanation: "Backpressure lets the caller react to overload. A waiting operation still observes cancellation and deadlines.",
    diagram: `- **Full queue** → _try send_ → report full
- **Full queue** → _suspending send_ → wait for space`
  },
  {
    level: "Easy",
    prompt: "Which responsibilities belong to OresVM when one process hosts several tenants?",
    correct: ["Broker capabilities", "Manage carrier pools", "Supervise tenant environments"],
    alternatives: ["Own the application data of every actor as one shared heap"],
    hint: "Which services must remain trusted across tenants?",
    explanation: "The runtime root coordinates resources across tenants while each tenant retains its own permissions and private state.",
    diagram: `- **OS process** → _trusted root_ → OresVM
- **OresVM** → _separate grants_ → TenantVMs`
  },
  {
    level: "Easy",
    prompt: "What does copy! do to a record with an integer and a proven immutable string?",
    correct: ["Create a fresh record", "Copy the integer by value", "Allow reuse of the string"],
    alternatives: ["Reuse the original record as the result"],
    hint: "Which parts could change independently after copying?",
    explanation: "A fresh root lets the two records change independently. Sharing immutable text cannot introduce a second writer.",
    diagram: `- **Record** → _copy root_ → new record
- **Immutable text** → _reuse reference_ → same text`
  },
  {
    level: "Easy",
    prompt: "What does copy!! do when two fields point to the same owned mutable child and graph copying is supported?",
    correct: ["Duplicate the child once", "Point both new fields at that duplicate"],
    alternatives: ["Make two unrelated child copies", "Keep one field pointing at the original child"],
    hint: "Sketch the two paths to the child before copying.",
    explanation: "The copy context remembers each visited object. It preserves internal sharing while detaching mutable data from the original.",
    diagram: `- **Fields A and B** → _original paths_ → child X
- **Copies A′ and B′** → _memoized paths_ → new child X′`
  },
  {
    level: "Easy",
    prompt: "A cart owns a mutable list. Which borrowing arrangements are valid during a single interval?",
    correct: ["Two read-only loans", "One exclusive mutable loan with no other access"],
    alternatives: ["A read loan alongside a writer", "Two mutable loans to the whole value"],
    hint: "Could one borrower change what another is reading?",
    explanation: "Readers can overlap because none changes the value. A writer needs exclusive access for the duration of its loan.",
    diagram: `- **Read access** → _other readers_ → allowed
- **Write access** → _other access_ → conflict`,
    example: `| List access | Other access | Result |
| --- | --- | --- |
| Read | Read | Allowed |
| Read | Write same list | Conflict |
| Write | Write same list | Conflict |
| Read ends | Then write | Allowed |
| Read | Edit deep copy | Allowed |`
  },
  {
    level: "Easy",
    prompt: "A define serial actor handler suspends. What still holds under the scheduling proposal?",
    correct: ["The next DATA receive must wait", "At most one carrier runs this actor at a time"],
    alternatives: ["The suspended handler keeps its worker busy", "A second receive may start on that same worker"],
    hint: "Keep two counts while the handler waits. How many receives are live, and how many workers are occupied?",
    explanation: "Suspension frees execution capacity. The live receive keeps its slot until completion, though eligible child tasks can interleave.",
    diagram: `- **Handler** → _await I/O_ → worker released
- **Receive slot** → _during await_ → still occupied`,
    figure: "actor"
  },
  {
    level: "Easy",
    prompt: "What limits parallel work in an ordinary actor under the proposed PoolSize policy?",
    correct: ["Healthy eligible carriers in its domain", "Actor and tenant budgets", "Global scheduler limits"],
    alternatives: ["The pool size recorded once at spawn"],
    hint: "What changes when a worker goes offline?",
    explanation: "The scheduler recalculates capacity at admission. Permission to overlap does not guarantee simultaneous execution.",
    diagram: `- **Pool** → _filter by health_ → eligible workers
- **Eligible workers** → _apply budgets_ → parallelism ceiling`,
    example: `| Actor class | Worker pool | Who uses it? |
| --- | --- | --- |
| Shared | VM-wide | Trusted shared actors |
| Isolated | Private | One isolated actor |
| Untrusted | Tenant pool | Actors in that TenantVM |`
  },
  {
    level: "Easy",
    prompt: "A suspends fnc returns a cached value immediately. How does that fit its declaration?",
    correct: ["It may complete without suspending"],
    alternatives: ["It must yield at least once", "It must return a pending task even on a cache hit"],
    hint: "Does the effect describe a possibility or a count?",
    explanation: "The declaration warns callers about paths that can pause. A ready result needs no pause.",
    diagram: `- **Cache hit** → _value ready_ → return now
- **Cache miss** → _pending I/O_ → may suspend`
  },
  {
    level: "Easy",
    prompt: "Which tasks become simpler when each actor owns its heap?",
    correct: ["Tracking mutable aliases within an actor", "Reclaiming private memory at retirement"],
    alternatives: ["Reclaiming another live actor’s allocations", "Validating a remote message’s wire format"],
    hint: "What can the runtime discard when one incarnation ends?",
    explanation: "Keeping mutable references local narrows ownership analysis and lets the runtime reclaim an actor’s private allocations together.",
    diagram: `- **Actor A** → _retire safely_ → release heap A
- **Actor B** → _continue_ → retain heap B`
  },
  {
    level: "Easy",
    prompt: "A service wants a recovery point while keeping the same live actor. Which operation records recoverable state?",
    correct: ["checkpoint!"],
    alternatives: ["migrate!", "fork!"],
    hint: "Does recovery preparation require another running instance?",
    explanation: "A checkpoint saves state for later use. Migration changes placement and forking creates a separate branch.",
    diagram: `- **Live actor** → _capture state_ → checkpoint
- **Later failure** → _restore snapshot_ → recovered state`
  },
  {
    level: "Easy",
    prompt: "An actor must leave a host scheduled for maintenance. What does migrate! need to accomplish?",
    correct: ["Transfer recoverable state", "Move authority to the destination", "Fence the previous owner"],
    alternatives: ["Give the destination a new independent logical identity"],
    hint: "Should callers still address the same service?",
    explanation: "Migration preserves logical identity while changing where the actor runs. Two independent writers would let the state diverge.",
    diagram: `- **Host A** → _handoff_ → host B
- **Old authority** → _fence_ → stale writes rejected`
  },
  {
    level: "Intermediate",
    prompt: "A reply for generation 7 arrives after generation 8 starts. Which check prevents delivery to the replacement?",
    correct: ["Compare the reply’s generation with the active incarnation"],
    alternatives: ["Compare the actor’s logical name", "Compare the sender’s current thread"],
    hint: "Which identifier changes on restart?",
    explanation: "The logical name survives restart. Fencing distinguishes work created for an earlier lifetime.",
    diagram: `- **Reply** → _generation 7_ → stale
- **Live actor** → _generation 8_ → reject old reply`
  },
  {
    level: "Easy",
    prompt: "Two tenants need separate grants but policy permits co-hosting. Which placement meets that requirement in one process?",
    correct: ["Two TenantVMs under one OresVM"],
    alternatives: ["Two actors using one tenant grant set", "Two worker pools using one tenant identity"],
    hint: "Which boundary carries a tenant’s permissions?",
    explanation: "A TenantVM is a logical authority boundary. A host can use separate processes when stronger isolation is required.",
    diagram: `- **Process** → _TenantVM A_ → grants A
- **Process** → _TenantVM B_ → grants B`
  },
  {
    level: "Easy",
    prompt: "Which steps fit Atto’s ahead-of-time guest execution target?",
    correct: ["Compile guest instructions before launch", "Dispatch a message to compiled code at runtime"],
    alternatives: ["Compile each handler from source on first use", "Interpret an unsupported handler as a fallback"],
    hint: "When are instructions produced, and when are they selected?",
    explanation: "The runtime can choose a handler dynamically because its instructions already exist.",
    diagram: `- **Build** → _compile_ → executable image
- **Runtime** → _dispatch_ → compiled handler`
  },
  {
    level: "Intermediate",
    prompt: "Which units can a compiler use to limit rechecking after a local edit?",
    correct: ["A package with tracked dependencies", "A namespace with a known interface", "An actor with a typed protocol"],
    alternatives: ["A group of handlers that happened to run on one thread in a test"],
    hint: "Which boundaries exist when the compiler runs?",
    explanation: "The compiler needs a record of what consumers rely on. Scheduler placement says nothing about those dependencies.",
    diagram: `- **Source edit** → _check interface_ → changed dependencies
- **Stable interface** → _validate cache_ → reuse eligible work`
  },
  {
    level: "Intermediate",
    prompt: "In the ML proposal, which roles describe a calculation’s values and mathematical dependencies?",
    correct: ["Tensors hold the numeric values", "A graph records dependencies between operations"],
    alternatives: ["A device mesh specifies the mathematical order of operations", "An actor’s mailbox order defines tensor dependencies"],
    hint: "Separate what to compute from who coordinates it.",
    explanation: "A graph captures mathematical dependencies. Actors coordinate execution and kernels perform the arithmetic.",
    diagram: `- **Tensors** → _graph operation_ → kernel inputs
- **Actor** → _schedule kernel_ → numeric result`
  },
  {
    level: "Easy",
    prompt: "You want a compiled artifact for later use without starting the program. Which driver command fits?",
    correct: ["atto build"],
    alternatives: ["atto run", "atto-format"],
    hint: "Where should the workflow stop?",
    explanation: "The build step produces the artifact. The run workflow goes on to launch it.",
    diagram: `- **Source** → _compile and stop_ → atto build
- **Source** → _compile and launch_ → atto run`,
    example: `| Step | Tool | Job |
| --- | --- | --- |
| 1 | atto build | Coordinate build |
| 2 | attoc where supported | Compile source |
| 3 | Output | Artifact ready to run |`
  },
  {
    level: "Intermediate",
    prompt: "A private helper changes but its public signature stays fixed. Which steps support a sound incremental rebuild?",
    correct: ["Rebuild the changed implementation", "Check dependent fingerprints before reuse"],
    alternatives: ["Reuse every caller based only on the name", "Discard all prior results on every edit"],
    hint: "Could a caller have inlined the old code?",
    explanation: "An unchanged signature permits some reuse. A caller that embedded the old body still depends on it.",
    diagram: `- **Edited helper** → _new body_ → rebuild helper
- **Inlined caller** → _body dependency_ → recheck caller`
  },
  {
    level: "Intermediate",
    prompt: "A record contains a mutable buffer. Which choices avoid creating two writers when copying the record?",
    correct: ["Deep-copy the owned buffer", "Verify read-only sharing across all aliases"],
    alternatives: ["Copy the buffer reference into a new writable field", "Mark only the new binding read-only"],
    hint: "Can an older reference still change the bytes?",
    explanation: "A shallow root copy can leave two paths to the same storage. Either separate that storage or prove that all paths are read-only.",
    diagram: `- **Shared buffer** → _freeze every alias_ → readers only
- **Detached buffer** → _duplicate bytes_ → independent writer`
  },
  {
    level: "Easy",
    prompt: "Which steps belong to the documented atto run launcher workflow?",
    correct: ["Use the toolchain to build the program", "Launch the target program"],
    alternatives: ["Start an interactive source interpreter", "Attach the proposed debugger by default"],
    hint: "What happens after the build succeeds?",
    explanation: "The driver coordinates build and execution. Debugger integration is a separate proposal.",
    diagram: `- **atto run** → _toolchain_ → built target
- **Built target** → _launcher_ → running program`
  },
  {
    level: "Intermediate",
    prompt: "Which compiler project targets small actor-free CLI tools and serverless functions using Cranelift AOT?",
    correct: ["atto-source.mini"],
    alternatives: ["atto-source.llvm", "atto-source.java"],
    hint: "Look for the profile that omits the actor runtime.",
    explanation: "The mini project narrows the runtime requirements for short-lived tools. The other projects target LLVM and the JVM.",
    diagram: `- **Small CLI** → _actor-free profile_ → atto-source.mini
- **Mini compiler** → _Cranelift AOT_ → native artifact`
  },
  {
    level: "Easy",
    prompt: "Which workloads benefit directly from a long-lived actor’s identity and mailbox?",
    correct: ["A chat room tracking members", "A device session processing commands"],
    alternatives: ["A pure unit conversion with no saved history", "A one-off checksum of immutable bytes"],
    hint: "Which operation needs to remember earlier messages?",
    explanation: "Rooms and sessions keep state across requests. A pure conversion or checksum needs no persistent address.",
    diagram: `- **Room** → _member joins_ → updated roster
- **Next message** → _consult roster_ → route to members`
  },
  {
    level: "Advanced",
    prompt: "Which question does single-thread affinity answer independently of serial receive admission?",
    correct: ["Which thread may resume a handler?"],
    alternatives: ["How many receives may remain live?", "How many messages fit in the queue?"],
    hint: "Imagine the same handler resuming on a different worker.",
    explanation: "A one-at-a-time rule limits overlap. It leaves thread identity unspecified unless placement is constrained too.",
    diagram: `- **Serial gate** → _count live receives_ → one
- **Affinity** → _constrain placement_ → specific thread`,
    figure: "actor"
  },
  {
    level: "Intermediate",
    prompt: "Which two controls can a host use to give co-hosted tenants different permissions and resource quotas?",
    correct: ["Capability grants", "Execution budgets"],
    alternatives: ["Separate actor names within a single shared grant set", "Different worker assignments under the same unrestricted budget"],
    hint: "What would you change to limit a single customer?",
    explanation: "Tenant identity scopes authority and budgets. Co-hosted tenants may share a process and approved code.",
    diagram: `- **Tenant A** → _network grant_ → allowed endpoint
- **Tenant B** → _no grant_ → access denied`
  },
  {
    level: "Intermediate",
    prompt: "Which techniques are common to Rust and Atto’s target design?",
    correct: ["Static ownership checks", "Borrow analysis", "Ahead-of-time native compilation"],
    alternatives: ["A mandatory private heap for each actor"],
    hint: "Which techniques work even in a program without actors?",
    explanation: "Both can check ownership before execution. Atto adds an actor memory model that Rust does not impose on programs.",
    diagram: `- **Rust** → _borrow checks_ → controlled access
- **Atto** → _actor boundary_ → additional isolation`
  },
  {
    level: "Advanced",
    prompt: "What does rebind allow for parameter p in the borrow-default profile?",
    correct: ["Use set p <- bob; in the function body", "Change which value the local parameter denotes"],
    alternatives: ["Replace the caller’s variable", "Acquire write access to the original object"],
    hint: "Draw separate boxes for the caller’s name and the parameter.",
    explanation: "The modifier permits local reassignment. Mutating an object or writing through to a caller would require separate authority.",
    diagram: `- **Caller** → _before and after_ → original value
- **Local p** → _after reassignment_ → bob`,
    figure: "rebind"
  },
  {
    level: "Advanced",
    prompt: "Which properties do Rust’s Send and Sync describe?",
    correct: ["Send permits transferring a value across threads", "Sync permits sharing a reference across threads"],
    alternatives: ["Send specifies a wire encoding", "Sync grants access to an actor heap"],
    hint: "Compare moving a value with lending a shared reference.",
    explanation: "These traits concern thread safety. Actor messaging also needs an admissible message and a delivery contract.",
    diagram: `- **Owned value** → _cross a thread boundary_ → Send
- **Shared reference** → _cross a thread boundary_ → Sync`
  },
  {
    level: "Advanced",
    prompt: "Which design choices could reduce compiler work after editing one actor?",
    correct: ["Analyze private loans locally", "Reuse callers when their dependencies remain valid"],
    alternatives: ["Repeat whole-program ownership analysis for each actor", "Invalidate all callers after any private edit"],
    hint: "Where could the compiler stop following dependencies?",
    explanation: "Narrower dependencies could save work. A speed comparison with Rust still needs matched benchmarks.",
    diagram: `- **Private edit** → _local analysis_ → new actor code
- **Stable API** → _validate callers_ → possible reuse`
  },
  {
    level: "Easy",
    prompt: "Which cleanup mechanisms fit the zero-GC goal for guest objects?",
    correct: ["Compiler-inserted cleanup at ownership boundaries", "Bulk release of a retired actor heap"],
    alternatives: ["Periodic tracing of all reachable guest objects"],
    hint: "Who can tell when the last permitted use ends?",
    explanation: "Zero-GC describes how guest memory is reclaimed. It still allows allocation and requires cleanup.",
    diagram: `- **Local owner** → _end of lifetime_ → cleanup
- **Actor heap** → _safe retirement_ → bulk release`
  },
  {
    level: "Intermediate",
    prompt: "An actor starts a child task. Which component can the operating system schedule directly?",
    correct: ["A carrier thread"],
    alternatives: ["The logical actor identity", "The task’s saved continuation"],
    hint: "Which resource can run several tasks in succession?",
    explanation: "An actor provides identity and state. A task represents work that a physical worker executes.",
    diagram: `- **Actor** → _admits request_ → logical work
- **Task** → _scheduled on_ → carrier thread`
  },
  {
    level: "Advanced",
    prompt: "A function holds a mutex guard and calls a helper. Why does the helper’s suspension effect matter?",
    correct: ["The compiler must check whether the guard could remain live across a pause"],
    alternatives: ["A suspension transfers the guard to the next waiting task", "A pause automatically releases any live guard"],
    hint: "What remains held while execution is paused?",
    explanation: "A paused owner could prevent other work from acquiring the lock. A visible effect lets the compiler catch that risk.",
    diagram: `- **Live guard** → _possible pause_ → unsafe wait
- **Released guard** → _possible pause_ → no held lock`
  },
  {
    level: "Advanced",
    prompt: "Which callback guarantees help a compiler account for a captured handle that can only be consumed once?",
    correct: ["A bound on the number of calls", "A rule for cleanup if the callback never runs"],
    alternatives: ["A guarantee that every call uses the same worker", "A guarantee that calls never overlap"],
    hint: "Trace the handle if the callback runs twice or never.",
    explanation: "Even sequential calls could consume the same handle twice. If cancellation prevents the call, someone must still release the handle.",
    diagram: `- **No call** → _cancel closure_ → release capture
- **One call** → _consume handle_ → no second use`
  },
  {
    level: "Intermediate",
    prompt: "Which checks matter before replacing a live actor implementation?",
    correct: ["Can the new code read or migrate existing state?", "Can queued messages still be handled?", "Can old invocations finish safely?"],
    alternatives: ["Will handlers keep their exact instruction addresses after every old reference retires?"],
    hint: "What survives the change of code?",
    explanation: "Hot replacement can preserve service continuity only if active work, stored values and pending mail have defined outcomes.",
    diagram: `- **Old work** → _drain_ → safe switch point
- **Existing state** → _validate schema_ → keep or migrate`
  },
  {
    level: "Intermediate",
    prompt: "Which services could run as supervised infrastructure actors inside an Atto web application?",
    correct: ["An HTTP ingress actor", "A database synchronization actor"],
    alternatives: ["The operating system’s TCP stack", "An independently hosted database server"],
    hint: "Which services can the application runtime supervise directly?",
    explanation: "Ingress and synchronization can expose message interfaces and lifecycle policies inside the process. External dependencies retain their own management.",
    diagram: `- **Runtime** → _application branch_ → room service
- **Runtime** → _infrastructure branch_ → HTTP ingress`
  },
  {
    level: "Intermediate",
    prompt: "A compiler and its editor extension share a protocol. Which needs favor keeping them in separate repositories?",
    correct: ["They have different release schedules", "Their maintainers need different write permissions"],
    alternatives: ["All changes require one atomic commit spanning both projects"],
    hint: "Where would independent versioning save coordination?",
    explanation: "Separate repositories allow independent releases and access policies. Coupled edits then require coordination.",
    diagram: `- **Compiler** → _release cycle_ → compiler version
- **Editor** → _release cycle_ → extension version`,
    example: `| Project | Release schedule | Who can publish? |
| --- | --- | --- |
| Compiler | Quarterly | Compiler team |
| Editor extension | Weekly | Editor team |`
  },
  {
    level: "Intermediate",
    prompt: "A protocol change spans three repositories. Which costs arise from the split?",
    correct: ["Coordinating compatible versions", "Sequencing dependent reviews and releases"],
    alternatives: ["Choosing a field type for the protocol", "Defining the meaning of a message"],
    hint: "Which work would remain even in a single repository?",
    explanation: "Message design is needed either way. Separate histories add work to keep dependent releases aligned.",
    diagram: `- **Protocol change** → _publish version_ → update consumers
- **Consumer changes** → _coordinate rollout_ → compatible versions`
  },
  {
    level: "Intermediate",
    prompt: "Which pairs are good candidates for sharing one repository?",
    correct: ["A compiler and helpers changed in lockstep", "SDK modules released and reviewed together"],
    alternatives: ["A public SDK and a deployment project with restricted access", "Independent tools that share only a programming language"],
    hint: "Would one atomic change benefit both teams?",
    explanation: "Frequent joint changes favor consolidation when ownership and access rules also align.",
    diagram: `- **Shared release** → _one change_ → one review cycle
- **Different access** → _shared history_ → permission conflict`
  },
  {
    level: "Easy",
    prompt: "What does PL abbreviate in the project name AttoPL?",
    correct: ["Programming language"],
    alternatives: ["Platform library", "Protocol layer"],
    hint: "Does the name refer to syntax, a dependency or a network component?",
    explanation: "The abbreviation identifies the language itself. Its libraries and runtime are separate parts of the ecosystem.",
    diagram: `- **Atto** → _source syntax_ → programs
- **PL** → _expanded name_ → programming language`
  },
  {
    level: "Advanced",
    prompt: "A compiler checks a typed message between actors with private heaps. Which facts can simplify analysis?",
    correct: ["The protocol constrains what crosses the boundary", "Private mutable references stay local"],
    alternatives: ["The receiver’s queue will stay short", "The receiver will run before the sender resumes"],
    hint: "Which facts concern types rather than timing?",
    explanation: "Typed boundaries narrow the data and references to inspect. Timing and queue depth still depend on workload.",
    diagram: `- **Sender** → _typed message_ → known payload
- **Private heap** → _local references_ → smaller alias set`
  },
  {
    level: "Advanced",
    prompt: "Which dependencies must an actor-level build and upgrade system track?",
    correct: ["Message schemas", "State layout needed for replacement", "Assumptions used by callers and proofs"],
    alternatives: ["The worker assignment used during the previous build"],
    hint: "What could make yesterday’s compiled client unsafe today?",
    explanation: "Separate compilation depends on explicit contracts. A private edit can still invalidate inlined code or migration assumptions.",
    diagram: `- **Protocol change** → _check clients_ → rebuild if affected
- **State change** → _check migration_ → safe replacement`
  },
  {
    level: "Advanced",
    prompt: "Which measurements test whether actor isolation reduces incremental build work?",
    correct: ["Actors rechecked after a private edit", "Valid proof results reused", "Rebuild latency across repeated edits"],
    alternatives: ["Peak messages per second in the running service"],
    hint: "Choose observations made between editing and finishing the build.",
    explanation: "Measure work and elapsed time on comparable changes. Runtime throughput answers a different question.",
    diagram: `- **Private edit** → _count dependents_ → recheck scope
- **Repeated builds** → _time each run_ → latency distribution`
  },
  {
    level: "Intermediate",
    prompt: "A subfolder adds its own v3 library manifest. What changes at that folder?",
    correct: ["A new package starts", "It owns a separate namespace scope"],
    alternatives: ["It inherits the parent’s package-private access", "It extends the parent namespace automatically"],
    hint: "Which file establishes package identity?",
    explanation: "A nested manifest cuts the outer package’s scope. Package-private visibility follows identity even when folders are nested.",
    diagram: `- **Outer manifest** → _parent package_ → parent scope
- **Nested manifest** → _child package_ → new scope`
  },
  {
    level: "Intermediate",
    prompt: "Which descriptions correctly locate modules in Rust and Atto?",
    correct: ["Rust modules form a crate-rooted tree", "Atto modules sit within package-owned namespaces"],
    alternatives: ["Each Rust module defines a separate Cargo package", "An Atto namespace can merge modules across package roots"],
    hint: "Where does a module sit in each hierarchy?",
    explanation: "A Cargo package may contain multiple crates. Atto v3 organizes names within a package independently of runtime actors.",
    diagram: `- **Rust package** → _crate_ → module tree
- **Atto package** → _namespace_ → module`
  },
  {
    level: "Intermediate",
    prompt: "Which v3 manifest belongs in a folder meant to be imported as an SDK?",
    correct: [".atto.pkg.toml"],
    alternatives: [".atto.toml", ".atto.cli.toml"],
    hint: "Does a consumer import this package or start its entry point?",
    explanation: "Only library packages are importable. An app uses .atto.toml and a command uses .atto.cli.toml.",
    diagram: `- **SDK** → _importable library_ → .atto.pkg.toml
- **Command** → _CLI entry_ → .atto.cli.toml`
  },
  {
    level: "Intermediate",
    prompt: "A Left-Right writer publishes an updated replica. What must happen before it modifies the old side?",
    correct: ["Readers still using the old side must leave"],
    alternatives: ["Wait for all readers of the newly published side to leave", "Wait only for the first reader of the old side to finish"],
    hint: "Which readers can still see the bytes about to change?",
    explanation: "A reader may retain the previous replica across publication. Waiting for those readers lets the writer reuse it safely.",
    diagram: `- **New readers** → _after switch_ → new side
- **Old readers** → _finish reads_ → old side reusable`
  },
  {
    level: "Intermediate",
    prompt: "Which grouped spawn requests should the proposed validator reject?",
    correct: ["Two schedule sections", "An init block missing a required field", "A resource request above the host limit"],
    alternatives: ["One valid schedule block alongside a valid init block"],
    hint: "Check structure, required values and host authority separately.",
    explanation: "Each section may appear once. Initialization must match its declared schema and resource requests stay within authorized limits.",
    diagram: `- **Duplicate section** → _schema check_ → reject
- **Excess budget** → _host check_ → reject`
  },
  {
    level: "Advanced",
    prompt: "Which declarations select an execution trust domain in the proposal?",
    correct: ["shared", "isolated", "untrusted"],
    alternatives: ["serial"],
    hint: "Does the word limit overlap or specify where code may run?",
    explanation: "Each actor has one execution domain. Serial execution is a separate concurrency constraint.",
    diagram: `- **Execution class** → _placement_ → pool or sandbox
- **Serial** → _admission_ → one live receive`
  },
  {
    level: "Advanced",
    prompt: "Generation N has a suspended receive during an upgrade. Which actions fit the proposed switch?",
    correct: ["Stop admitting new work to N", "Drain existing frames on N", "Migrate changed state before publishing N+1"],
    alternatives: ["Resume the suspended frame in N+1 code"],
    hint: "Which version understands the frame’s saved locals?",
    explanation: "Changing code beneath a saved frame can invalidate its layout. Incompatible queued mail needs an explicit failure for the sender.",
    diagram: `- **Old frames** → _finish on N_ → quiescence
- **State** → _validate or migrate_ → publish N+1`
  },
  {
    level: "Advanced",
    prompt: "In val b = copy! a, a child remains writable through an alias the compiler cannot freeze. What does the candidate copy contract require?",
    correct: ["Reject the shallow copy with E_COPY_SHALLOW_ALIAS"],
    alternatives: ["Silently switch to copy!!", "Freeze only the path through b"],
    hint: "Could a write through a still affect b?",
    explanation: "Read-only sharing must cover every alias. A deep copy changes object identity and cost, so the caller must request it.",
    diagram: `- **Mutable child** → _unverified alias_ → reject copy!
- **Detached copy** → _explicit alternative_ → copy!! if supported`
  },
  {
    level: "Advanced",
    prompt: "Which inputs support safe reuse of a generated semantic interface?",
    correct: ["Validated .attoi metadata", "Fingerprints of the dependencies actually used"],
    alternatives: ["Manual edits to the .attoh report", "A matching file name alone"],
    hint: "Which artifact can tools validate against resolved declarations?",
    explanation: "The report helps people inspect an API. Cache reuse needs canonical facts and matching dependencies.",
    diagram: `- **Resolved declarations** → _tool metadata_ → .attoi
- **Same declarations** → _reader report_ → .attoh`
  },
  {
    level: "Intermediate",
    prompt: "A child panics while its supervisor’s DATA queue is full. What should the runtime do?",
    correct: ["Capture a bounded failure record", "Notify the immediate supervisor through reserved CONTROL", "Fence the failed generation"],
    alternatives: ["Queue the panic as ordinary DATA for a catch block"],
    hint: "Which route must remain available during overload?",
    explanation: "A panic ends that generation. A dedicated notification path lets the supervisor apply policy even when application mail cannot enter.",
    diagram: `- **Panic** → _capture record_ → immutable snapshot
- **Snapshot** → _reserved CONTROL_ → supervisor`
  },
  {
    level: "Intermediate",
    prompt: "A value is Sendable locally. What additional evidence matters before sending it to another machine?",
    correct: ["A supported serialization format", "Permission to cross the destination boundary"],
    alternatives: ["A matching pointer size on both hosts", "An agreement that both hosts use the same allocator"],
    hint: "Could another process reconstruct the value and lawfully receive it?",
    explanation: "Sendable addresses local transfer. Serializable addresses representation, and neither alone grants access to a remote tenant.",
    diagram: `- **Local message** → _transfer rules_ → Sendable
- **Remote message** → _encode and authorize_ → wire delivery`
  },
  {
    level: "Intermediate",
    prompt: "In package red-fox, which v3 choices keep names local to one file?",
    correct: ["Omit a namespace directive", "Write use file namespace;"],
    alternatives: ["Write use default namespace;", "Join a named shared namespace"],
    hint: "Does the package root include a file automatically?",
    explanation: "The explicit default directive selects the package-root namespace, spelling hyphens as underscores. Omitting the directive keeps names file-local.",
    diagram: `- **No directive** → _scope_ → file only
- **Default directive** → _package root_ → red_fox`
  },
  {
    level: "Intermediate",
    prompt: "Which mechanisms can reclaim guest resources without tracing the guest object graph?",
    correct: ["Cleanup on ownership exits", "Bulk retirement of private heaps", "A runtime ledger for outstanding handles"],
    alternatives: ["A periodic reachability scan from all guest roots"],
    hint: "Who accounts for a handle if its actor fails?",
    explanation: "Ownership covers ordinary exits. Retirement also needs a record of external resources that freeing heap bytes cannot close.",
    diagram: `- **Normal exit** → _owner cleanup_ → release value
- **Failed actor** → _ledger sweep_ → release handles`
  },
  {
    level: "Advanced",
    prompt: "Which exits should reach the proposed trusted actor retirement path?",
    correct: ["Clean stop", "Deadline cancellation", "Panic"],
    alternatives: ["A temporary pause awaiting I/O"],
    hint: "Can this incarnation still resume normal work?",
    explanation: "A trusted reaper handles final cleanup even if the supervisor is unavailable. A suspended invocation still owns live state.",
    diagram: `- **Terminal exit** → _fence generation_ → retire resources
- **Pending I/O** → _save context_ → resume later`
  },
  {
    level: "Advanced",
    prompt: "Which observations justify rejecting a wait under the target deadlock rules?",
    correct: ["A proven serial self-request cycle", "A mandatory wait edge that closes a known cycle"],
    alternatives: ["A queue that is empty right now", "A slow request with an external producer"],
    hint: "Could an independent event still satisfy the wait?",
    explanation: "A mandatory cycle leaves no producer able to run. A delay or an empty queue alone cannot establish that condition.",
    diagram: `- **A needs B** → _B needs A_ → closed cycle
- **A awaits I/O** → _external producer_ → possible wake`
  },
  {
    level: "Advanced",
    prompt: "A retry loop has an exit that the scheduler may never select. What can you conclude?",
    correct: ["An execution can keep retrying without progress", "A progress proof must address scheduling assumptions"],
    alternatives: ["The exit proves every run terminates", "The loop is a closed trap with no exit"],
    hint: "Compare an available exit with an inevitable exit.",
    explanation: "An available exit rules out a closed trap here. To guarantee progress, show why indefinite retries are impossible under the stated fairness assumptions.",
    diagram: `- **Retry** → _retry again_ → possible livelock
- **Retry** → _take exit_ → progress`
  },
  {
    level: "Advanced",
    prompt: "Which facts should compiler phases establish before code generation under the correctness charter?",
    correct: ["Resolved names have stable identities", "Typed operations expose effects", "Ownership analysis records moves and cleanup"],
    alternatives: ["Parser recovery placeholders count as verified expressions"],
    hint: "What would a later phase need to trust about an earlier phase?",
    explanation: "Each stage supplies facts the next stage relies on. Unresolved recovery nodes cannot serve as valid operations.",
    diagram: `- **Resolution** → _bind names_ → stable identities
- **Ownership** → _track moves_ → cleanup obligations`
  },
  {
    level: "Advanced",
    prompt: "A solver times out while checking an array access. Which conclusions are justified?",
    correct: ["The property remains unproven", "Checked execution still needs its bounds check unless another proof applies"],
    alternatives: ["The timeout establishes an out-of-bounds access", "A required proof can be marked successful"],
    hint: "What evidence did the solver actually return?",
    explanation: "A timeout proves neither safety nor a violation. A policy requiring proof cannot accept that result as success.",
    diagram: `- **Timeout** → _proof status_ → unknown
- **Checked mode** → _no proof_ → retain guard`
  },
  {
    level: "Advanced",
    prompt: "An open resource moves from handle A to handle B via take!. Which statements hold afterward?",
    correct: ["B owns the open capability", "A can no longer use that capability"],
    alternatives: ["A keeps a usable read handle", "B starts in a new unopened state"],
    hint: "Follow the permission as well as the resource.",
    explanation: "The move transfers the current protocol state along with unique ownership. It creates no second handle.",
    diagram: `- **A owns Open** → _take!_ → A consumed
- **Transferred capability** → _arrives at B_ → B owns Open`
  },
  {
    level: "Advanced",
    prompt: "A client sends a state-changing unary request. Which event justifies issuing the next protocol handle?",
    correct: ["A correlated success reply after commit"],
    alternatives: ["Mailbox admission", "A timeout after transmission", "Completion of the local send"],
    hint: "When does the caller know the remote transition succeeded?",
    explanation: "Sending establishes intent. An uncertain outcome requires resynchronization before the client can rely on the new state.",
    diagram: `- **Request** → _queue admission_ → outcome pending
- **Commit** → _matched success_ → next handle`
  },
  {
    level: "Advanced",
    prompt: "A task pauses on worker A and resumes on worker B. Which parts follow it?",
    correct: ["Its logical execution identity", "Its saved continuation"],
    alternatives: ["Worker A’s native thread identity", "Worker A’s thread-local storage"],
    hint: "Which information belongs to the computation itself?",
    explanation: "The logical stack records where the task should continue. A carrier supplies execution time and can change across a pause.",
    diagram: `- **Worker A** → _save locals_ → continuation
- **Worker B** → _restore locals_ → same task`
  },
  {
    level: "Intermediate",
    prompt: "How does a direct call to a suspending Atto function returning int differ from calling a JavaScript async function returning 3?",
    correct: ["Atto keeps the declared int result", "JavaScript returns a Promise for the value"],
    alternatives: ["Atto wraps every result in a Future", "JavaScript returns a plain number on a cache hit"],
    hint: "Inspect the value the caller receives directly.",
    explanation: "A suspension effect describes execution. JavaScript async functions also wrap the result in a Promise even when the value is ready.",
    diagram: `- **Atto** → _direct call_ → int
- **JavaScript** → _async call_ → Promise`
  },
  {
    level: "Advanced",
    prompt: "Which changes could reduce competition for a lock on a busy heap?",
    correct: ["Keep most mutations local to its actor", "Limit carriers sharing the memory domain"],
    alternatives: ["Replace per-domain locks with one global lock for unrelated heaps", "Route more simultaneous writers to the same critical section"],
    hint: "How many workers compete for the same cache lines?",
    explanation: "Locality and bounded pools reduce competition. Pool sizing is runtime guidance that varies with hardware and backend.",
    diagram: `- **Private state** → _fewer writers_ → less contention
- **Bounded pool** → _limit contenders_ → less lock pressure`
  },
  {
    level: "Advanced",
    prompt: "A trusted host starts an untrusted plugin actor. What placement satisfies the proposal?",
    correct: ["A verified tenant sandbox with host-issued admission"],
    alternatives: ["A private thread pool alone", "A serial actor in the trusted pool"],
    hint: "Which boundary enforces access to host resources?",
    explanation: "The code’s trust requirements survive the call from trusted code. Restricting threads alone cannot enforce permissions.",
    diagram: `- **Plugin** → _host validation_ → TenantAdmission
- **Admitted code** → _bounded grants_ → confined execution`
  },
  {
    level: "Advanced",
    prompt: "How do shared and isolated trusted actors differ in worker allocation?",
    correct: ["Shared actors use a common bounded pool", "An isolated actor gets a private pool subject to quotas"],
    alternatives: ["Isolated actors share a single private pool with each other", "Shared actors require one thread per actor"],
    hint: "Draw the pool used by two actors of each class.",
    explanation: "Isolation here controls scheduling resources. Both classes remain trusted and subject to worker budgets.",
    diagram: `- **Shared A and B** → _first work_ → common pool
- **Isolated C** → _first work_ → private pool C`
  },
  {
    level: "Advanced",
    prompt: "Which layer should own a Left-Right implementation that allocates both replicas on the heap?",
    correct: ["alloc"],
    alternatives: ["core", "The OS integration layer of std"],
    hint: "Which dependency does creating the replicas introduce?",
    explanation: "The heap-backed version needs allocation support. Scheduler-aware waiting may separately require std.",
    diagram: `- **Scalar atomics** → _no allocator_ → core
- **Heap replicas** → _need allocation_ → alloc`
  },
  {
    level: "Advanced",
    prompt: "A bounded channel closes after accepting two values. Which behavior preserves its delivery contract?",
    correct: ["Allow the receiver to drain accepted values", "Settle pending operations according to close rules"],
    alternatives: ["Discard accepted values immediately", "Keep admitting new sends until the buffer fills"],
    hint: "Distinguish accepted data from a new send.",
    explanation: "Closing stops new admission. Existing values and waiters still need defined outcomes.",
    diagram: `- **Accepted items** → _close_ → drain queue
- **New send** → _closed channel_ → reject`
  },
  {
    level: "Advanced",
    prompt: "Which failure can an ordinary matching catch handle directly under the proposal?",
    correct: ["throw"],
    alternatives: ["raise", "panic"],
    hint: "Which route stays in checked error handling?",
    explanation: "A raise bypasses ordinary catch. A panic terminates the actor generation and routes failure to supervision.",
    diagram: `- **Checked failure** → _matching catch_ → throw
- **Escalated failure** → _eligible recover_ → raise
- **Terminal failure** → _notify supervisor_ → panic`
  },
  {
    level: "Advanced",
    prompt: "An actor joins an ActorGroup. What can membership provide without a separate subscription or supervision grant?",
    correct: ["Discovery within the group", "Participation in group routing"],
    alternatives: ["A subscription to the group’s topics", "Authority to restart group members"],
    hint: "Which actions need another relationship beyond membership?",
    explanation: "Group membership identifies participants. Subscriptions govern topic delivery, mailboxes accept messages and supervisors govern lifecycle.",
    diagram: `- **Group** → _membership_ → routing
- **Topic** → _subscription_ → event delivery`
  },
  {
    level: "Intermediate",
    prompt: "Which Theater component should define restart policy for a service tree?",
    correct: ["Director"],
    alternatives: ["Ensemble", "The mailbox admission policy"],
    hint: "Is the decision about lifecycle or group communication?",
    explanation: "Theater plays a role similar to OTP in organizing services. Director builds supervision policy on runtime primitives.",
    diagram: `- **Child fails** → _apply lifecycle policy_ → Director
- **Member joins** → _update group routing_ → Ensemble`
  },
  {
    level: "Advanced",
    prompt: "An application shares a process with ingress actors. Where can its declared supervision policy live?",
    correct: ["Below the runtime-created root for its domain"],
    alternatives: ["In a replacement root minted by the application", "In the ingress group’s membership list"],
    hint: "Which part of the tree must the runtime authenticate?",
    explanation: "Co-hosting leaves the runtime responsible for the root. Application policy can govern an authorized subtree.",
    diagram: `- **Runtime** → _create root_ → domain supervisor
- **Application** → _install policy_ → managed subtree`
  },
  {
    level: "Advanced",
    prompt: "Which evidence can establish that a host meets the network and placement requirements of an untrusted tenant?",
    correct: ["An explicit network capability covering the endpoint", "Confirmation that the required side-channel protections are available"],
    alternatives: ["Whether another tenant already has access to the same endpoint", "Whether the guest requested the endpoint without an approved grant"],
    hint: "Separate permission to use a resource from safety of placement.",
    explanation: "Network access starts denied. Even a valid grant cannot compensate for a host that fails required isolation policy.",
    diagram: `- **Network request** → _check grants_ → allowed scope
- **CPU placement** → _check policy_ → admit or reject`
  },
  {
    level: "Easy",
    prompt: "Thousands of actors run the same approved build. Where should their common instructions reside?",
    correct: ["In a protected shareable executable image"],
    alternatives: ["In a private writable copy in each actor’s heap", "In a single writable code buffer shared across tenants"],
    hint: "Which bytes should remain identical for every invocation?",
    explanation: "Executable pages can serve many actors. Per-actor data changes independently.",
    diagram: `- **Build** → _protected image_ → shared instructions
- **Actor** → _private heap_ → mutable values`,
    example: `| One process | Used by | Shared image |
| --- | --- | --- |
| Host code | OresVM | Scheduler |
| App code | All 1,000 actors | Increment handler |

| Private state | Alice · Tenant A | Bob · Tenant B |
| --- | --- | --- |
| Mailbox | Receives +1 | No message |
| Actor count | 7 → 8 | 42 → 42 |
| Tenant settings | Alice’s | Bob’s |`
  },
  {
    level: "Easy",
    prompt: "Counters A and B share code. A starts at 4 and receives one increment. B starts at 9 and receives no mail. What are their final values?",
    correct: ["A is 5 and B is 9"],
    alternatives: ["A and B are both 5", "A is 4 and B is 10"],
    hint: "Which counter receives the message?",
    explanation: "The handler code is shared. The receiver determines which private count the increment changes.",
    diagram: `- **A starts at 4** → _increment once_ → 5
- **B starts at 9** → _no message_ → 9`,
    example: `| Counter state | A | B |
| --- | --- | --- |
| Before | 4 | 9 |
| Message | Increment | None |
| After | 5 | 9 |`
  },
  {
    level: "Intermediate",
    prompt: "Actor A stops while B still runs their shared code. Which resource must remain available to B?",
    correct: ["The executable image B uses"],
    alternatives: ["A’s private actor heap", "The saved frame of A’s completed receive"],
    hint: "Which resource still has a live consumer?",
    explanation: "Code lifetime follows all users of the image. A’s private allocations have their own retirement path.",
    diagram: `- **Actor A** → _retire_ → release private state
- **Actor B** → _still running_ → retain image`
  },
  {
    level: "Intermediate",
    prompt: "Which boundary decides whether an actor may open a host file?",
    correct: ["The tenant and host capability policy"],
    alternatives: ["The actor’s heap ownership rules", "The actor’s scheduling domain alone"],
    hint: "Is the request about addressing memory or exercising authority?",
    explanation: "A private heap limits data access inside the program. Host operations require separately granted authority.",
    diagram: `- **Heap boundary** → _local data_ → ownership
- **Tenant policy** → _host file_ → permission check`
  },
  {
    level: "Easy",
    prompt: "A cart actor sends checkout the number 48, an offset into the cart’s private heap. What does checkout receive?",
    correct: ["A number that grants no access to the cart’s heap"],
    alternatives: ["A read-only reference to the cart’s object", "An offset into checkout’s heap that identifies the same object"],
    hint: "What information gives an offset its meaning?",
    explanation: "The cart alone can resolve that offset in its heap. To get the item count, checkout can send a request and let the cart read its own state.",
    diagram: `- **Cart** → _look up offset 48_ → local object
- **Checkout** → _receive number 48_ → no access grant`,
    example: `| Step | Checkout actor | Cart actor |
| --- | --- | --- |
| Request | Asks for count | Receives request |
| Local read | Waits for reply | Counts 3 items |
| Reply | Receives 3 | Sends 3 |`
  },
  {
    level: "Intermediate",
    prompt: "A uniquely owned temporary reaches its last legal use. What lets Atto reclaim it without a tracing pass?",
    correct: ["Compiler-established lifetime and cleanup rules"],
    alternatives: ["Waiting for the enclosing actor to become idle", "Waiting for the allocating thread to exit"],
    hint: "What proves the object cannot be used again?",
    explanation: "Ownership analysis can schedule cleanup when access ends. Queue and thread counts do not describe remaining references.",
    diagram: `- **Unique owner** → _lifetime ends_ → run cleanup
- **Released storage** → _allocator_ → available for reuse`
  },
  {
    level: "Advanced",
    prompt: "Which conditions support moving a buffer without copying its bytes?",
    correct: ["The sender relinquishes conflicting access", "The allocation remains valid for the receiver", "The transfer is authorized"],
    alternatives: ["Both actors happen to run on the same thread"],
    hint: "Who may access the bytes after handoff?",
    explanation: "A zero-copy move changes who may use existing storage. That storage must outlive the handoff and be accessible under policy.",
    diagram: `- **Sender** → _relinquish buffer_ → handoff
- **Receiver** → _valid storage_ → new owner`
  },
  {
    level: "Advanced",
    prompt: "Why might moving a buffer across TenantVMs require copying the bytes into new storage?",
    correct: ["The destination may lack permission to map the source allocation", "The allocation may depend on a source-only allocator"],
    alternatives: ["The receiving worker has a different thread identity even though storage and permissions are compatible"],
    hint: "Can the receiver safely access and eventually release the storage?",
    explanation: "A move is safe only if the destination can legally retain and release the allocation. Otherwise use an approved copying path or reject it.",
    diagram: `- **Source** → _allocator lifetime_ → check provenance
- **Destination** → _mapping rights_ → check authority`
  },
  {
    level: "Advanced",
    prompt: "A sender dies during a buffer handoff. Which final outcomes preserve ownership?",
    correct: ["Commit the move to one receiver", "Reclaim the buffer once if the transfer aborts"],
    alternatives: ["Reclaim the buffer on sender exit even after a committed move", "Let both sides retain independent cleanup rights"],
    hint: "Assign responsibility for cleanup on each side of commit.",
    explanation: "Settlement must distinguish an aborted move from a committed one. That distinction prevents both leaks and double release.",
    diagram: `- **Before commit** → _abort safely_ → release once
- **After commit** → _receiver owns_ → receiver releases`
  },
  {
    level: "Intermediate",
    prompt: "Two actors read a shared lookup table. What makes the sharing compatible with exclusive mutation rules?",
    correct: ["No alias can modify the published table"],
    alternatives: ["Only the two active readers have read-only aliases while a third actor can write", "The table structure is frozen but referenced entries remain writable"],
    hint: "Could a third reference still write to the table?",
    explanation: "Transitive immutability removes conflicting writes, so readers can access the same data concurrently.",
    diagram: `- **Frozen table** → _reader A_ → stable view
- **Frozen table** → _reader B_ → same stable view`
  },
  {
    level: "Advanced",
    prompt: "An actor changes its private index from a list to a map. When can a client avoid recompilation?",
    correct: ["Its recorded dependencies and protocol remain valid"],
    alternatives: ["The client runs in a different process regardless of its build dependencies", "The actor keeps the same name even if its protocol changes"],
    hint: "Can the client observe the storage representation through its contract?",
    explanation: "Private layout changes can stay local when the client depends only on stable facts about the message interface.",
    diagram: `- **Actor** → _private index_ → rebuild locally
- **Client** → _unchanged dependencies_ → reuse build`
  },
  {
    level: "Easy",
    prompt: "A private edit leaves public contracts stable. Which units can serve as tracked incremental compilation boundaries?",
    correct: ["A package", "A namespace", "An actor with a declared protocol"],
    alternatives: ["The set of tasks currently waiting on one worker"],
    hint: "Match each unit to information available before launch.",
    explanation: "These units can bound incremental work because each exposes facts a compiler can track. Runtime pool selection comes later.",
    diagram: `- **Namespace** → _lookup dependencies_ → recheck affected names
- **Actor** → _message contract_ → validate callers`
  },
  {
    level: "Intermediate",
    prompt: "A service loads a native library at startup. Which detail makes this compatible with AOT?",
    correct: ["Its instructions were compiled before startup"],
    alternatives: ["The loader receives source and compiles it on demand", "The loader interprets each function body"],
    hint: "Separate the time of translation from the time of linking.",
    explanation: "Dynamic linking can resolve addresses after compilation. It does not require translating guest source at startup.",
    diagram: `- **Build** → _compile library_ → native image
- **Startup** → _link symbols_ → call code`
  },
  {
    level: "Intermediate",
    prompt: "Which checks let a host load a precompiled actor module safely under the proposed design?",
    correct: ["Validate the artifact for the target", "Check its runtime and interface contracts"],
    alternatives: ["Trust the filename as proof of compatibility", "Treat successful symbol lookup as complete validation"],
    hint: "What does the loader need to know beyond where the file is?",
    explanation: "Loading executable code requires evidence that the image and interface fit the host. An interpreter is unnecessary.",
    diagram: `- **Module** → _validate target_ → compatible image
- **Exports** → _check contracts_ → admit actor`
  },
  {
    level: "Advanced",
    prompt: "An old image has no running frames but one suspended continuation. When may the host unload it?",
    correct: ["After the continuation and all other references retire"],
    alternatives: ["As soon as active CPU use drops to zero", "As soon as a replacement image loads"],
    hint: "Where will the saved return address lead?",
    explanation: "A suspended frame may resume in old code. Idle CPU time gives no evidence that the image is unused.",
    diagram: `- **Suspended frame** → _saved address_ → keep old code
- **Last reference** → _retires_ → unload permitted`
  },
  {
    level: "Advanced",
    prompt: "Two versions serve different actor instances during rollout. What must the host preserve?",
    correct: ["Routing to the intended version", "Compatible state and protocol contracts for each instance"],
    alternatives: ["Shared writable state across both schemas without conversion", "A single unversioned routing entry that cannot distinguish instances"],
    hint: "Which code understands each instance’s state?",
    explanation: "Versioned routing lets each instance use compatible code. Any crossing between versions still requires compatibility checks.",
    diagram: `- **Old instance** → _schema 1_ → version 1
- **New instance** → _schema 2_ → version 2`
  },
  {
    level: "Advanced",
    prompt: "A client compiles without the actor implementation. What information does it need at the boundary?",
    correct: ["Message representations", "Ownership and transfer rules", "Declared effects and protocol operations"],
    alternatives: ["The order of private fields that never appear in the interface"],
    hint: "What does the sender rely on to construct a valid request?",
    explanation: "An explicit protocol lets both sides agree on calls and effects while leaving private storage independent.",
    diagram: `- **Client** → _encode message_ → agreed layout
- **Receiver** → _consume value_ → agreed ownership`
  },
  {
    level: "Intermediate",
    prompt: "Which benefits can independent compiler backends provide?",
    correct: ["Support for more deployment targets", "Independent results for the same conformance tests"],
    alternatives: ["Proof of language-wide equivalence from agreement on one benchmark"],
    hint: "What can comparing two runs actually establish?",
    explanation: "Different targets broaden deployment choices. Agreement on shared tests supplies evidence scoped to those cases.",
    diagram: `- **Same program** → _backend A_ → observed result A
- **Same program** → _backend B_ → compare result B`
  },
  {
    level: "Intermediate",
    prompt: "Two backends emit different instructions for the same deterministic calculation. What should a parity test compare?",
    correct: ["The specified result and observable effects"],
    alternatives: ["The register numbers used", "The exact sequence of native opcodes"],
    hint: "What can the program’s caller observe?",
    explanation: "Instruction selection varies by architecture. Both implementations must preserve the specified behavior.",
    diagram: `- **Target A** → _native sequence A_ → result 42
- **Target B** → _native sequence B_ → result 42`
  },
  {
    level: "Easy",
    prompt: "A compiled handler receives mail. Which work belongs to OresVM in the target design?",
    correct: ["Schedule the handler", "Enforce runtime resource limits"],
    alternatives: ["Resolve source-level types for each message", "Compile the handler body on its first call"],
    hint: "Which work remains after the compiler emits code?",
    explanation: "Compiled programs still need scheduling, supervision and resource enforcement. Those services can operate on prebuilt code.",
    diagram: `- **Compiler** → _translate handler_ → instructions
- **OresVM** → _schedule work_ → execute handler`
  },
  {
    level: "Easy",
    prompt: "A request pauses while another request runs on its worker. Which abstraction stores the paused work’s continuation?",
    correct: ["The logical task or invocation"],
    alternatives: ["The mailbox entry for the next request", "The physical worker’s thread-local state"],
    hint: "What could move to a different worker?",
    explanation: "The actor owns service state, the invocation owns its progress and a worker can execute many invocations over time.",
    diagram: `- **Task A** → _save continuation_ → paused
- **Worker** → _take task B_ → busy`
  },
  {
    level: "Advanced",
    prompt: "A Rust type implements Send. What else must an Atto actor bridge validate before delivering it?",
    correct: ["The destination protocol accepts the value", "The transfer preserves actor heap ownership"],
    alternatives: ["The receiving worker uses the sender’s thread-local allocator"],
    hint: "Does a thread-safety trait describe the receiver’s message schema?",
    explanation: "Thread transfer safety alone does not describe which messages a receiver accepts or how their storage crosses heaps.",
    diagram: `- **Rust Send** → _thread transfer_ → type eligible
- **Actor transfer** → _protocol and ownership_ → delivery decision`
  },
  {
    level: "Intermediate",
    prompt: "Two receives in a concurrent actor await separate responses. What can coexist under suitable budgets?",
    correct: ["Two distinct suspended continuations", "Two pending response identities"],
    alternatives: ["One shared stack frame for both receives", "Two exclusive loans to the same field"],
    hint: "What must the runtime distinguish when one response arrives?",
    explanation: "Multiple paused invocations can retain independent state. Each still has to respect borrowing rules.",
    diagram: `- **Request A** → _wait for A_ → continuation A
- **Request B** → _wait for B_ → continuation B`
  },
  {
    level: "Easy",
    prompt: "A serial actor runs one receive on worker 1 and its next receive on worker 2. Which condition makes that valid without affinity?",
    correct: ["The first receive completed before the second began"],
    alternatives: ["The first receive was suspended when the second began", "Both receives ran on different workers at the same time"],
    hint: "Count live receives across the handoff.",
    explanation: "Serialization limits concurrent admission. Consecutive receives may use different workers.",
    diagram: `- **Worker 1** → _finish receive A_ → slot opens
- **Worker 2** → _start receive B_ → one live receive`,
    figure: "actor"
  },
  {
    level: "Intermediate",
    prompt: "A filesystem call may block for seconds. Why move it to a blocking pool?",
    correct: ["Keep scheduler workers available for runnable tasks"],
    alternatives: ["Guarantee cancellation of a running system call", "Turn the blocking API into nonblocking kernel I/O"],
    hint: "What else could the blocked worker have executed?",
    explanation: "A blocking call ties up its thread. A separate pool limits how much unrelated work stalls.",
    diagram: `- **Blocking pool** → _disk wait_ → worker occupied
- **Scheduler pool** → _ready tasks_ → continue running`
  },
  {
    level: "Easy",
    prompt: "A handler awaits a socket read with no bytes ready. Which actions let other work proceed?",
    correct: ["Save the handler’s continuation", "Release the carrier while waiting", "Resume on a validated readiness event"],
    alternatives: ["Spin on the socket on the same carrier"],
    hint: "Which part needs to wait for the network?",
    explanation: "The invocation can pause while the worker serves other tasks. A valid completion identifies which invocation to resume.",
    diagram: `- **Pending read** → _park invocation_ → free carrier
- **Readiness** → _validate wake_ → resume invocation`,
    example: `| Pending reply | Invocation | Worker |
| --- | --- | --- |
| Send | Await reply | Runs handler |
| Suspend | Save order ID and next step | Runs other work |
| Resume | Use reply | Runs next step |`
  },
  {
    level: "Intermediate",
    prompt: "A guest runs with one execution thread. Which host activities can still overlap with it?",
    correct: ["Network polling on a host thread", "Background storage work on another host thread"],
    alternatives: ["Two simultaneous guest instructions on different guest workers"],
    hint: "Whose execution does the single-thread setting constrain?",
    explanation: "Host services can use their own workers while respecting the guest’s execution limit.",
    diagram: `- **Guest** → _one worker_ → serial execution
- **Host** → _service threads_ → concurrent I/O`
  },
  {
    level: "Advanced",
    prompt: "An I/O completion arrives twice after a wait slot has been reused. What should distinguish the old wake from the new one?",
    correct: ["A generation-fenced, single-use wait identity"],
    alternatives: ["The slot number alone", "The current worker’s ID"],
    hint: "Which identifiers might be recycled?",
    explanation: "A recycled slot can refer to unrelated work. Validating a fresh ticket prevents replay from waking the wrong invocation.",
    diagram: `- **First completion** → _consume ticket_ → resume once
- **Duplicate** → _spent ticket_ → ignore`
  },
  {
    level: "Advanced",
    prompt: "A mutable borrow remains live across a suspension point. Which facts must the checker establish to allow it?",
    correct: ["The storage survives the pause", "No conflicting access can occur", "The suspension contract permits the loan"],
    alternatives: ["The task usually resumes quickly"],
    hint: "What could happen between pause and resume?",
    explanation: "Even a short pause can admit interfering work. Without proof of lifetime and exclusivity the loan cannot safely span the pause.",
    diagram: `- **Borrow** → _pause_ → storage must live
- **Other work** → _check aliases_ → no competing access`
  },
  {
    level: "Easy",
    prompt: "A simulation should branch into two independent futures from its current state. Which operation expresses that intent?",
    correct: ["fork!"],
    alternatives: ["checkpoint!", "migrate!"],
    hint: "How many independent instances should continue?",
    explanation: "Forking creates a branch. A checkpoint records a recovery point and migration relocates the same logical actor.",
    diagram: `- **Save state** → _restore later_ → checkpoint!
- **Branch state** → _continue both runs_ → fork!
- **Move state** → _continue on a new host_ → migrate!`
  },
  {
    level: "Intermediate",
    prompt: "A deployment retains immutable versioned binaries. What can a checkpoint store to locate compatible code?",
    correct: ["A validated reference to the required artifact version"],
    alternatives: ["A pointer into the old process’s code pages", "The unversioned name of the latest build"],
    hint: "What identifier survives a restart and a new deployment?",
    explanation: "A stable reference lets recovery reuse retained code without embedding its instructions. A raw address expires with the process.",
    diagram: `- **Checkpoint** → _artifact identity_ → locate version
- **Restore** → _validate compatibility_ → load code`
  },
  {
    level: "Intermediate",
    prompt: "Which choices reduce active resource use while an actor hibernates?",
    correct: ["Persist the state needed to resume", "Release idle execution resources"],
    alternatives: ["Reserve a dedicated worker until mail arrives", "Poll continuously for new requests"],
    hint: "What must survive even when no handler runs?",
    explanation: "Persistent state and routing identity allow a dormant actor to give up active resources between requests.",
    diagram: `- **Actor state** → _persist_ → durable record
- **Idle resources** → _release_ → capacity for others`
  },
  {
    level: "Intermediate",
    prompt: "A cart hibernates with two items. A request to add a third arrives. Which steps preserve delivery and ownership?",
    correct: ["Resolve its durable identity", "Restore state under a valid ownership claim", "Deliver through the restored mailbox"],
    alternatives: ["Process the message against empty state while restoration is pending"],
    hint: "What must be true before the first handler runs?",
    explanation: "Reactivation reconnects pending work to the correct state. Independent fresh instances could process the same identity inconsistently.",
    diagram: `- **Incoming mail** → _resolve owner_ → reactivation
- **Saved state** → _restore_ → handle mail`,
    example: `| Step | Action | Items |
| --- | --- | --- |
| Sleep | Save | 2 |
| Wake | Restore | 2 |
| Handle | Add one | 3 |`
  },
  {
    level: "Intermediate",
    prompt: "An actor needs to update an order and its local audit entry together. Why use a local SQLite transaction?",
    correct: ["Commit or roll back both local changes as a unit"],
    alternatives: ["Commit the remote replica as part of the local transaction", "Guarantee that a retried request has no repeated effects"],
    hint: "Which records participate in the same local commit?",
    explanation: "A local database provides transactional persistence near the actor. Distributed ownership and replication require separate mechanisms.",
    diagram: `- **Order update** → _same transaction_ → audit entry
- **Commit fails** → _rollback_ → neither published`
  },
  {
    level: "Advanced",
    prompt: "Which inputs can support a consistent backup of an active SQLite-backed actor?",
    correct: ["A coordinated database snapshot", "An ordered sequence of compatible log segments with a known base"],
    alternatives: ["Uncoordinated copies of pages taken across different commits", "Log segments with gaps after the last snapshot"],
    hint: "Can recovery reconstruct one coherent point in time?",
    explanation: "A usable backup needs consistent contents and a known replay order. Mixing pages across commits can lose that consistency.",
    diagram: `- **Base snapshot** → _apply ordered log_ → recovered state
- **Background service** → _upload snapshot_ → remote copy`
  },
  {
    level: "Advanced",
    prompt: "After migration, the old host reconnects and tries to write. What stops it from overwriting newer state?",
    correct: ["The storage service rejects its obsolete ownership epoch"],
    alternatives: ["The new host has a faster clock", "The old host received a stop request"],
    hint: "Which component can refuse a stale write even after a network partition?",
    explanation: "An authority issues a newer epoch and the write path checks it. A delayed stop message cannot enforce exclusivity.",
    diagram: `- **Host A** → _epoch 6_ → reject write
- **Host B** → _current epoch 7_ → accept write`
  },
  {
    level: "Advanced",
    prompt: "A mailbox redelivers a request after an acknowledgment was lost. What lets recovery recognize the retry?",
    correct: ["A stable request ID", "A durable record of completed IDs"],
    alternatives: ["A fresh random ID for every retry", "The current queue position"],
    hint: "What information survives both retry and restart?",
    explanation: "Retries must retain the same identity. A durable completion record lets the receiver distinguish a replay from new work.",
    diagram: `- **First delivery** → _record ID 42_ → completed
- **Retry** → _look up ID 42_ → already handled`
  },
  {
    level: "Advanced",
    prompt: "An actor crashes after a payment succeeds but before recording success. Which mechanisms can prevent a second charge?",
    correct: ["Reuse an idempotency key enforced by the payment service", "Use a transaction that covers the effect and its record"],
    alternatives: ["Rely on persistence of the incoming message alone", "Assign a new payment key to the retry"],
    hint: "Which system knows whether money already moved?",
    explanation: "The external service may have committed before the actor crashed. Local message durability alone cannot disambiguate that outcome.",
    diagram: `- **First charge** → _key K_ → payment recorded
- **Retry** → _same key K_ → prior result`
  },
  {
    level: "Intermediate",
    prompt: "Where does Atto aim to define durable actor behavior across deployments?",
    correct: ["In portable language and runtime contracts"],
    alternatives: ["In one hosting provider’s deployment API", "In the storage format of one database engine"],
    hint: "Would moving providers change what a checkpoint means?",
    explanation: "The distinction concerns where developers obtain the abstraction. Portability remains a design goal that each runtime must demonstrate.",
    diagram: `- **Atto goal** → _defined by_ → language and runtime
- **Durable Objects** → _defined by_ → hosted platform`
  },
  {
    level: "Easy",
    prompt: "What lets a runtime manage HTTP ingress and storage synchronization in the same way as application actors?",
    correct: ["They provide services through messages", "They participate in supervised lifecycles"],
    alternatives: ["They must run in dedicated operating-system processes", "They implicitly supervise every actor that uses them"],
    hint: "How can the runtime manage an ingress service like other actors?",
    explanation: "Infrastructure can be packaged as supervised services in the same process. Serving a client does not grant lifecycle authority over it.",
    diagram: `- **Ingress actor** → _route request_ → application actor
- **Supervisor** → _monitor ingress_ → restart on failure`,
    example: `- Root supervisor · owned by OresVM
  - Platform supervisor
    - Storage service actor
    - Application supervisor
      - Cart actor
      - Checkout actor`
  },
  {
    level: "Intermediate",
    prompt: "Why might 1,000 co-hosted TenantVMs use less memory than 1,000 processes?",
    correct: ["They may reuse runtime bookkeeping", "They may share bounded worker pools"],
    alternatives: ["They must combine tenant-private heaps", "Each process necessarily stores a private copy of every instruction"],
    hint: "Which per-process costs could be paid once?",
    explanation: "Pooling can reduce repeated fixed costs. The actual saving depends on workload and on what the operating system already shares.",
    diagram: `- **Many tenants** → _common runtime_ → shared overhead
- **Each tenant** → _private state_ → remaining cost`
  },
  {
    level: "Easy",
    prompt: "Two processes run the same binary. Which pages are natural candidates for physical sharing by the OS?",
    correct: ["Unmodified file-backed executable pages"],
    alternatives: ["Independently modified private heap pages", "Live stack frames containing different local values"],
    hint: "Which bytes can both processes read unchanged?",
    explanation: "Separate virtual address spaces can map the same immutable physical page. Private writes need independent storage.",
    diagram: `- **Process A** → _map executable_ → code page X
- **Process B** → _map same file_ → code page X`
  },
  {
    level: "Intermediate",
    prompt: "Why deploy more than one OS process even when co-hosting works?",
    correct: ["Contain process-wide failures", "Meet stricter isolation requirements", "Spread services across hosts"],
    alternatives: ["Share a single process-local address space across all workers"],
    hint: "What happens to co-hosted tenants if the entire process exits?",
    explanation: "Separating processes can limit failure impact and permit independent placement. Cross-process coordination then needs explicit communication.",
    diagram: `- **Process A** → _host failure_ → service A stops
- **Process B** → _separate host_ → service B can continue`
  },
  {
    level: "Intermediate",
    prompt: "A service starts on one machine and later adds hosts. What does treating local hosting as the first shard imply?",
    correct: ["Use explicit ownership and routing from the start"],
    alternatives: ["Use raw local addresses as permanent remote identities", "Assign every host ownership of every actor"],
    hint: "Which identifier could stay stable after a move?",
    explanation: "A stable identity and an ownership map let placement evolve without changing what clients address.",
    diagram: `- **Initial route** → _actor A_ → local host
- **Updated route** → _actor A_ → remote host`
  },
  {
    level: "Advanced",
    prompt: "A team wants to replace HTTP ingress without restarting its application actors. What should it verify?",
    correct: ["The replacement accepts the existing protocol", "In-flight work has a defined handoff", "Retained state is compatible or migratable"],
    alternatives: ["The replacement will run on the same worker thread"],
    hint: "What do clients and pending requests depend on?",
    explanation: "An independent upgrade requires a controlled lifecycle transition. Protocol and state compatibility keep the surrounding services usable.",
    diagram: `- **Old ingress** → _drain work_ → switch point
- **New ingress** → _compatible API_ → clients continue`
  },
  {
    level: "Intermediate",
    prompt: "A deployment requests three replicas, but only two exist. Which component compares actual count with desired count?",
    correct: ["An infrastructure reconciler"],
    alternatives: ["A supervisor enforcing only a per-child restart limit", "A scheduler balancing runnable tasks"],
    hint: "Is the task restoring desired configuration or decoding a request?",
    explanation: "Reconciliation repeatedly compares observed resources with the desired configuration. A supervisor handles the lifecycle of its own children.",
    diagram: `- **Desired 3** → _observe 2_ → create one
- **Child failure** → _supervisor policy_ → restart decision`
  },
  {
    level: "Intermediate",
    prompt: "Which inputs let a deployment tool validate infrastructure needs before startup?",
    correct: ["Typed resource declarations", "Configuration checked against a schema"],
    alternatives: ["Resource names inferred solely from past logs", "An estimate based on the last observed deployment"],
    hint: "Where can a tool check required fields and value types?",
    explanation: "Machine-readable requirements can be checked before provisioning. Traffic history can inform sizing without defining required resources.",
    diagram: `- **Resource request** → _schema validation_ → accepted plan
- **Missing field** → _validation error_ → revise request`
  },
  {
    level: "Intermediate",
    prompt: "A planner must know that a service depends on a database. What does an infrastructure ontology add?",
    correct: ["Explicit resource types and relationships"],
    alternatives: ["A list of utilization readings", "A flat inventory of resource names"],
    hint: "How could software follow the dependency from one resource to another?",
    explanation: "A typed relationship lets tools traverse dependencies and validate plans. Measurements alone do not encode those relationships.",
    diagram: `- **Service** → _depends on_ → database
- **Database** → _requires_ → storage`
  },
  {
    level: "Intermediate",
    prompt: "Which responsibilities can coexist when Kubernetes hosts an Atto service?",
    correct: ["Kubernetes schedules a pod", "Atto supervises actors inside the running process"],
    alternatives: ["The actor supervisor chooses the cluster node for the pod", "Kubernetes decides the order of receives within the actor"],
    hint: "Locate each decision inside or outside the process.",
    explanation: "External orchestration manages deployment units. In-process supervision manages the actors within them.",
    diagram: `- **Cluster** → _schedule pod_ → running process
- **Process** → _supervise child_ → running actor`
  },
  {
    level: "Easy",
    prompt: "A plugin has a private actor heap. What else is needed before treating it as sandboxed?",
    correct: ["Enforced memory confinement", "Mediated access to host resources"],
    alternatives: ["A dedicated worker alone", "A smaller mailbox alone"],
    hint: "What prevents code from reaching outside its assigned memory?",
    explanation: "An ownership model identifies which data belongs to an actor. Untrusted execution also needs controls that enforce the boundary.",
    diagram: `- **Private heap** → _ownership_ → local state
- **Sandbox** → _enforcement_ → restricted access`,
    graphic: "tenant-security-diagram"
  },
  {
    level: "Intermediate",
    prompt: "Which native-call behaviors would violate the confinement expected of an untrusted tenant?",
    correct: ["Accessing host files without a grant", "Reading memory outside the guest’s authorized range"],
    alternatives: ["An approved adapter rejects an operation outside the tenant’s grants", "The host validates a buffer before passing it to a library"],
    hint: "Which checks might disappear when control leaves guest code?",
    explanation: "A trusted adapter can validate inputs and enforce grants before invoking host functions. Arbitrary native code may operate outside those checks.",
    diagram: `- **Guest request** → _mediated API_ → policy checked
- **Raw native call** → _direct OS access_ → possible bypass`
  },
  {
    level: "Easy",
    prompt: "A reporting actor can read files in the reports bucket, but it can’t upload sales.csv. Which change lets it save the file there?",
    correct: ["The host gives the actor permission to write to reports/sales.csv."],
    alternatives: ["The host lets the actor list every file in reports.", "The host lets the actor write to archive/sales.csv.", "The actor sets its upload path to reports/sales.csv."],
    hint: "Compare the action and the bucket in each choice. Do both match the upload?",
    explanation: "The actor needs write permission for reports/sales.csv. Listing files only shows their names, and a grant for archive covers a different bucket. The actor can choose an upload path, but it can’t give itself permission to use it.",
    diagram: `- **Read only** → _upload to reports_ → denied
- **Write in archive** → _upload to reports_ → denied
- **Write in reports** → _upload to reports_ → allowed`,
    example: `| Permission | File covered | Can upload to reports? |
| --- | --- | --- |
| Read | reports/sales.csv | No |
| Write | archive/sales.csv | No |
| Write | reports/sales.csv | Yes |`
  },
  {
    level: "Advanced",
    prompt: "An application needs signatures but should never hold the signing key. What design fits?",
    correct: ["Request scoped signing operations from a separate broker"],
    alternatives: ["Copy the key into each actor heap", "Place the key in a process-wide environment variable"],
    hint: "Which side of the boundary needs the raw key?",
    explanation: "A broker can enforce request policy and keep key material outside the application process.",
    diagram: `- **Actor** → _authorized request_ → broker
- **Broker** → _use private key_ → return signature`
  },
  {
    level: "Intermediate",
    prompt: "What does a write-xor-execute policy prevent for one memory page?",
    correct: ["Granting write and execute permissions simultaneously"],
    alternatives: ["Mapping a page as read-only data", "Executing a sealed read-only code page"],
    hint: "Can a running program also rewrite the instructions on that page?",
    explanation: "Separating these permissions limits opportunities to modify executable instructions while the page can run.",
    diagram: `- **Writable page** → _prepare contents_ → execution disabled
- **Executable page** → _run code_ → writes disabled`
  },
  {
    level: "Advanced",
    prompt: "A host enforces read-only code mappings. Which risks still need separate controls?",
    correct: ["Information leakage through speculative execution", "Unauthorized access to data through a missing permission check"],
    alternatives: ["An ordinary store modifying instructions through the read-only mapping"],
    hint: "Can computation leave observable traces without writing code?",
    explanation: "Page permissions protect instruction bytes. Access checks protect application data, and microarchitectural leakage needs separate mitigations.",
    diagram: `- **Read-only mapping** → _write attempt_ → blocked
- **Speculative work** → _cache effects_ → possible leakage`
  },
  {
    level: "Advanced",
    prompt: "Why might policy keep two trust domains off sibling hardware threads?",
    correct: ["To reduce exposure through shared CPU resources"],
    alternatives: ["To isolate virtual address spaces without memory protection", "To prevent tenants from sharing mapped files"],
    hint: "Which resources might two hardware threads share?",
    explanation: "Shared execution resources can expose timing effects. Placement can reduce specific exposures without eliminating every side channel.",
    diagram: `- **Sibling threads** → _shared core_ → possible interference
- **Placement rule** → _separate cores_ → less sharing`
  },
  {
    level: "Intermediate",
    prompt: "A host cannot enforce a required tenant isolation policy. Which responses preserve the requirement?",
    correct: ["Refuse admission", "Route to an authorized host that meets the policy"],
    alternatives: ["Start with weaker isolation and log a warning", "Let the guest waive the host requirement"],
    hint: "Which choices provide the promised protection before execution?",
    explanation: "Mandatory protection must hold wherever the code runs. A warning leaves the requirement unmet.",
    diagram: `- **Local check** → _requirement unmet_ → deny launch
- **Approved fallback** → _verify policy_ → admit there`
  },
  {
    level: "Intermediate",
    prompt: "Why should an operator set minimum tenant protections outside the guest program?",
    correct: ["The operator can enforce a common baseline", "Guest changes cannot silently relax host policy"],
    alternatives: ["Every application then receives identical grants", "The host can skip admission checks"],
    hint: "Who controls the policy if the application is compromised?",
    explanation: "External policy keeps enforcement under trusted control while allowing different tenants to receive different grants.",
    diagram: `- **Operator** → _sets minimum_ → host policy
- **Guest request** → _checked against policy_ → bounded authority`
  },
  {
    level: "Easy",
    prompt: "The correctness charter covers representation and construction. Which three pillars complete it?",
    correct: ["Transition", "Capability", "Verification"],
    alternatives: ["Deployment", "Scheduling"],
    hint: "After a value exists, what may change, who may act and what evidence is required?",
    explanation: "Representation and construction define valid starting values. Transitions describe changes, capabilities restrict authority and verification checks the claims.",
    diagram: `- **Data model** → _create valid value_ → representation and construction
- **Authorized action** → _change state_ → capability and transition
- **Safety claim** → _check evidence_ → verification`,
    graphic: "pillar-map"
  },
  {
    level: "Intermediate",
    prompt: "Why retain distinct fnc, mtd and routine contracts in compiler metadata?",
    correct: ["Callers need the applicable execution and effect rules"],
    alternatives: ["The declaration alone fixes the native calling convention on every platform", "Different callable forms always require separate worker pools"],
    hint: "What must survive when source declarations are lowered?",
    explanation: "The compiler needs semantic information about how a callable may execute even after its source syntax is gone.",
    diagram: `- **Declaration** → _resolve contract_ → execution rules
- **Call site** → _check effects_ → permitted call`
  },
  {
    level: "Intermediate",
    prompt: "Handler A runs on the only guest worker and must finish without pausing or blocking. Which helper calls could violate that requirement?",
    correct: ["Waiting for a pending asynchronous read", "Making a blocking filesystem call"],
    alternatives: ["Returning an already available scalar", "Reading an immutable local constant"],
    hint: "Could the helper pause its caller or tie up its worker?",
    explanation: "An asynchronous wait can pause A while the worker runs task B. A blocking call occupies the worker, so B must wait too.",
    diagram: `- **Suspension** → _park caller_ → worker may run others
- **Blocking** → _occupy worker_ → other work waits`,
    example: `| A waits | Worker | Task B |
| --- | --- | --- |
| Suspends | Available | Can run |
| Blocks | Tied up | Must wait |`
  },
  {
    level: "Easy",
    prompt: "A callback contract requires exactly one invocation on a successful path. Which trace satisfies it?",
    correct: ["Register, invoke once, return"],
    alternatives: ["Register, return without invoking", "Register, invoke twice, return"],
    hint: "Count calls within the specified path.",
    explanation: "Exactly once sets both a lower and an upper bound. Skipping the call and repeating it violate different bounds.",
    diagram: `- **Registration** → _one invocation_ → obligation met
- **Return** → _zero invocations_ → obligation missed`
  },
  {
    level: "Advanced",
    prompt: "A callback may run at most once and captures a resource. What cleanup paths must exist?",
    correct: ["Release or transfer the capture when invoked", "Release it if cancellation prevents invocation"],
    alternatives: ["Keep a spare handle for a second invocation", "Release the resource before the callback can use it"],
    hint: "Does at most once include zero calls?",
    explanation: "The capture must remain available until invocation or cancellation. Each path must settle ownership once.",
    diagram: `- **Invoked** → _consume capture_ → settled
- **Cancelled first** → _drop capture_ → settled`
  },
  {
    level: "Intermediate",
    prompt: "A file API uses Open and Closed states. Which choices let the type checker reject reads after close?",
    correct: ["Require an Open handle for read", "Consume the Open handle when closing"],
    alternatives: ["Keep an unrestricted copy of the Open handle", "Accept either state and rely only on a runtime flag"],
    hint: "Which type is available after closing?",
    explanation: "Closing removes the capability that read requires. The invalid call then lacks a suitable argument.",
    diagram: `- **Open** → _read_ → allowed
- **Open** → _close_ → Closed`
  },
  {
    level: "Easy",
    prompt: "A test passes for 100 inputs and a proof covers all inputs satisfying a precondition. Which conclusions follow?",
    correct: ["The tests provide evidence for the exercised inputs", "The proof depends on its assumptions"],
    alternatives: ["The tests establish all remaining cases", "The proof also covers inputs excluded by its precondition"],
    hint: "Draw the set covered by each kind of evidence.",
    explanation: "Tests demonstrate behavior on particular executions. A sound proof generalizes within its specified model and assumptions.",
    diagram: `- **Test suite** → _100 examples_ → observed outcomes
- **Proof** → _stated assumptions_ → all covered inputs`
  },
  {
    level: "Advanced",
    prompt: "Which facts should ownership MIR make explicit before backend lowering?",
    correct: ["Where values move", "Where loans are live", "Which exits need cleanup"],
    alternatives: ["Final physical register assignments"],
    hint: "What does a backend need to preserve when translating an early return?",
    explanation: "An intermediate representation records ownership obligations before target-specific instruction and register choices.",
    diagram: `- **Move** → _source consumed_ → prevent reuse
- **Early exit** → _live owners_ → emit cleanup`
  },
  {
    level: "Advanced",
    prompt: "An optimizer rewrites one loop. What would translation validation check?",
    correct: ["Whether the rewritten loop preserves the original loop’s specified behavior"],
    alternatives: ["Whether every future optimizer version is correct", "Whether this output is faster in a benchmark"],
    hint: "Is the claim about one transformation or the entire compiler?",
    explanation: "Translation validation checks a particular input-output pair. A performance result cannot establish semantic equivalence.",
    diagram: `- **Original loop** → _specified behavior_ → reference
- **Rewritten loop** → _compare behavior_ → validation result`
  },
  {
    level: "Advanced",
    prompt: "What should a package proof receipt identify?",
    correct: ["The exact artifact covered", "The obligations checked", "The assumptions used"],
    alternatives: ["The latest release tag without an artifact identity"],
    hint: "Could a reviewer tell which claim applies to which build?",
    explanation: "A receipt connects specific evidence to a particular build. Its scope limits what a consumer may infer.",
    diagram: `- **Artifact** → _bind identity_ → receipt
- **Property** → _record evidence_ → scope of claim`
  },
  {
    level: "Advanced",
    prompt: "A proof relies on a dependency’s upper bound of 100. A new version allows 200. How should the build treat the receipt?",
    correct: ["Recheck proofs that relied on the old bound"],
    alternatives: ["Reuse the receipt because the function signature is unchanged", "Report a concrete out-of-bounds failure without examining any callers"],
    hint: "Which premises might the dependency have supplied?",
    explanation: "A changed dependency can invalidate a premise without changing the package name. Reuse needs evidence that the premise still holds.",
    diagram: `- **Old dependency** → _maximum 100_ → original premise
- **New dependency** → _maximum 200_ → recheck affected proof`
  },
  {
    level: "Intermediate",
    prompt: "In the ML proposal, what does define mesh describe before tensors are placed?",
    correct: ["A logical arrangement of devices"],
    alternatives: ["The numerical values of a tensor", "The sequence of gradient updates"],
    hint: "Where will a placement rule refer to rows or columns of devices?",
    explanation: "A mesh names the topology used for placement. A separate rule decides how tensor values map onto it.",
    diagram: `- **Four devices** → _define mesh_ → 2 × 2 topology
- **Mesh axes** → _placement rule_ → tensor distribution`
  },
  {
    level: "Easy",
    prompt: "A tensor has four rows. Which operation places two rows on each of two GPUs without duplicating any row?",
    correct: ["shard!"],
    alternatives: ["replicate!", "copy!!"],
    hint: "How many elements should each device hold?",
    explanation: "Sharding places parts on different devices. Replication would put the whole tensor on each device.",
    diagram: `- **GPU 1** → _first half_ → rows 1 and 2
- **GPU 2** → _second half_ → rows 3 and 4`,
    example: `| Tensor | GPU 1 | GPU 2 |
| --- | --- | --- |
| Sharded | Rows 1–2 | Rows 3–4 |
| Replicated | Rows 1–4 | Rows 1–4 |`
  },
  {
    level: "Advanced",
    prompt: "A GPU kernel returns control to the host before finishing. What must the tensor owner ensure?",
    correct: ["The buffer remains valid until device use ends", "Conflicting writes wait for the necessary synchronization"],
    alternatives: ["The host frees the buffer as soon as launch returns", "The next kernel reuses the memory immediately"],
    hint: "Which event marks the last actual use of the bytes?",
    explanation: "Device execution can outlive the host call. Ownership must account for asynchronous readers and writers.",
    diagram: `- **Host** → _launch returns_ → GPU may be busy
- **Device** → _completion confirmed_ → safe to release if unused`
  },
  {
    level: "Intermediate",
    prompt: "How can an actor own GPU storage while keeping device memory separate from its heap?",
    correct: ["Hold a tracked capability for the allocation"],
    alternatives: ["Use the device pointer as an actor-relative offset", "Let every copy of a raw pointer release the allocation"],
    hint: "Where are the bytes and where is permission to manage them?",
    explanation: "Ownership can attach to a handle even when the storage lives on a device. Cleanup must respect outstanding device operations.",
    diagram: `- **Actor heap** → _owned handle_ → device allocation
- **Retirement** → _settle device work_ → release allocation`
  },
  {
    level: "Advanced",
    prompt: "Which decisions support distributing an ML job across machines?",
    correct: ["Place work near suitable devices", "Use typed messages to coordinate stages", "Define tensor transfers between hosts"],
    alternatives: ["Pass a process-local tensor pointer as the complete remote payload"],
    hint: "How will the remote device get the bytes it needs?",
    explanation: "Actors can coordinate work across hosts. Data movement still needs a representation and a valid destination allocation.",
    diagram: `- **Host A** → _encode or transfer_ → tensor data
- **Host B** → _placed kernel_ → next stage`
  },
  {
    level: "Intermediate",
    prompt: "What role could MPI play in a supported distributed Atto training job?",
    correct: ["Transport data or perform collectives between ranks"],
    alternatives: ["Decide when an actor incarnation must restart", "Enforce Atto ownership rules on local tensor aliases"],
    hint: "Which layer already knows how to exchange data across ranks?",
    explanation: "MPI can supply distributed communication while actor protocols and ownership govern application behavior.",
    diagram: `- **Actors** → _coordinate step_ → local work
- **MPI ranks** → _collective_ → combined result`
  },
  {
    level: "Intermediate",
    prompt: "A training job uses 12 GiB of weights, a GPU with 8 GiB free, and a disk cache. Which storage limits must the planner track separately?",
    correct: ["Device VRAM", "Host RAM", "SSD capacity for spill files"],
    alternatives: ["One combined byte limit as the sole constraint"],
    hint: "Can bytes on disk be used directly as resident GPU storage?",
    explanation: "The weights exceed free GPU memory by 4 GiB before accounting for temporary buffers. The planner must stage smaller batches or change placement. A disk cache still needs its own space.",
    diagram: `- **Weights** → _12 GiB required_ → 4 GiB short on GPU
- **Smaller batch** → _stage before transfer_ → check host and disk limits`
  },
  {
    level: "Advanced",
    prompt: "Why might an MLIR backend keep tensor operations at a high level before lowering them?",
    correct: ["Optimize tensor operations before choosing device instructions", "Reuse target-specific lowering paths"],
    alternatives: ["Fix the final register allocation before tensor fusion", "Use one device instruction sequence for all accelerators"],
    hint: "Which information disappears once an operation becomes individual instructions?",
    explanation: "Multiple representation levels let a compiler optimize mathematical structure before handling device-specific details.",
    diagram: `- **Tensor operations** → _graph optimization_ → revised operations
- **Lowering** → _target selection_ → device code`
  },
  {
    level: "Easy",
    prompt: "Which features together characterize Atto’s target execution and memory model?",
    correct: ["Ahead-of-time guest compilation", "Private actor heaps and logical invocation stacks", "Static ownership with compiler-managed cleanup"],
    alternatives: ["A mandatory tracing collector for guest allocations"],
    hint: "Consider code generation, isolation and reclamation separately.",
    explanation: "The design combines compiled execution, actor isolation and checked lifetimes. Individual features also appear in other languages.",
    diagram: `- **Guest source** → _AOT build_ → compiled code
- **Actor heap** → _ownership checks_ → planned cleanup`
  },
  {
    level: "Easy",
    prompt: "An application actor is ready to start but lacks an owning supervisor. What should admission do under explicit assignment?",
    correct: ["Reject the request until an authorized owner is assigned"],
    alternatives: ["Admit it temporarily and assign ownership on first failure", "Use the first available monitor as the owner"],
    hint: "Who would receive a failure immediately after startup?",
    explanation: "Every admitted application incarnation needs one accountable owner from the beginning of its lifetime.",
    diagram: `- **Missing owner** → _admission check_ → cannot start
- **Authorized owner** → _record relationship_ → eligible to start`
  },
  {
    level: "Easy",
    prompt: "Who creates the parentless root supervisor for a new domain?",
    correct: ["The trusted runtime during initialization"],
    alternatives: ["The first application actor admitted to the domain", "A supervisor elected by application actors after launch"],
    hint: "What must exist before application actors can be admitted?",
    explanation: "The runtime establishes the root of authority before application supervision policy is installed.",
    diagram: `- **Domain startup** → _runtime initialization_ → root supervisor
- **Root** → _authorized assignment_ → managed subtree`
  },
  {
    level: "Easy",
    prompt: "Checkout asks Orders to start Payment with Orders as its supervisor. Who decides whether Payment restarts?",
    correct: ["Orders, the assigned supervisor"],
    alternatives: ["Checkout, the actor requesting the spawn", "The first monitor to register for B"],
    hint: "Separate the caller of spawn from the declared owner.",
    explanation: "Starting an actor and accepting responsibility for its failures are separate operations. The authorized assignment names Orders.",
    diagram: `- **Checkout** → _requests spawn_ → Payment
- **Orders** → _owns supervision_ → Payment`,
    graphic: "spawn-map"
  },
  {
    level: "Intermediate",
    prompt: "Which spawn forms can establish an owner under explicit assignment?",
    correct: ["Name an authorized supervisor", "Use an explicit authorized supervision scope"],
    alternatives: ["Rely on an unstated caller default", "Infer ownership from the destination mailbox"],
    hint: "Where can a reviewer see the intended owner?",
    explanation: "The proposal requires a visible source of supervision authority. Bare spawn cannot silently inherit one.",
    diagram: `- **Named supervisor** → _validate authority_ → owner selected
- **Explicit scope** → _resolve supervisor_ → owner selected`
  },
  {
    level: "Intermediate",
    prompt: "An actor has a monitor, a routing group and a supervisor. Which relationship grants the owning lifecycle role?",
    correct: ["The designated supervisor"],
    alternatives: ["The monitor", "The routing group"],
    hint: "Who may decide a restart instead of only observing it?",
    explanation: "An incarnation has one supervisor. Other relationships can provide visibility or routing without creating competing owners.",
    diagram: `- **Monitor** → _observe failure_ → notification
- **Owner** → _apply policy_ → restart decision`
  },
  {
    level: "Advanced",
    prompt: "Which steps preserve supervision across migration or hot replacement?",
    correct: ["Retain the authorized owner or explicitly approve a compatible change", "Fence stale generation references"],
    alternatives: ["Let the destination’s nearest actor adopt the child implicitly", "Leave both old and new generations authorized"],
    hint: "Who can issue lifecycle decisions after the switch?",
    explanation: "A change of placement or code does not itself grant supervision rights. The handoff must preserve one valid authority.",
    diagram: `- **Current owner** → _validate transition_ → authorized successor state
- **Old generation** → _fence references_ → stale commands rejected`
  },
  {
    level: "Easy",
    prompt: "Which outcomes make JVM and .NET targets useful to the Atto project?",
    correct: ["Access to established library ecosystems", "Feedback from developers using managed runtimes", "Evidence about how Atto contracts map to different runtimes"],
    alternatives: ["Qualification of the native backends based on managed test results"],
    hint: "What can a working bridge demonstrate on its own platform?",
    explanation: "These targets can broaden adoption and expose integration issues. Each backend still needs its own evidence.",
    diagram: `- **JVM target** → _library adapters_ → Java ecosystem
- **.NET target** → _library adapters_ → .NET ecosystem`
  },
  {
    level: "Easy",
    prompt: "Which library ecosystems map directly to the JVM and .NET targets?",
    correct: ["Kotlin/JVM and Scala/JVM libraries for the JVM", "C# and F# assemblies for .NET"],
    alternatives: ["Kotlin/Native binaries as JVM bytecode", "Native C++ object files as .NET assemblies"],
    hint: "Which runtime normally loads each community’s libraries?",
    explanation: "The opportunity comes from shared runtime ecosystems. Native-only libraries need a separate bridge.",
    diagram: `- **JVM** → _managed libraries_ → Java, Kotlin, Scala
- **.NET** → _managed libraries_ → C#, F#`
  },
  {
    level: "Intermediate",
    prompt: "An Atto team meets engineers from Oracle and Microsoft about managed runtimes. What could the team reasonably ask them for?",
    correct: ["Feedback on runtime integration", "Introductions to developer communities", "A discussion about sponsorship options"],
    alternatives: ["Certification of untested backends based on a JVM demo"],
    hint: "Separate possible collaboration from evidence already earned.",
    explanation: "These are potential goals. A partnership, funding commitment or compatibility claim would require independent evidence.",
    diagram: `- **Technical exchange** → _runtime feedback_ → integration ideas
- **Community outreach** → _new contacts_ → possible collaboration`
  },
  {
    level: "Intermediate",
    prompt: "Why test the same managed library both inside an actor and in a host service?",
    correct: ["Check actor-local state and lifetime rules", "Check host-side service integration", "Compare callback behavior across the boundary"],
    alternatives: ["Use one successful host call to certify all actor callback paths"],
    hint: "Which constraints change when an actor owns the call?",
    explanation: "A library that works in the host may retain references or invoke callbacks after an actor retires. Both contexts need coverage.",
    diagram: `- **Host call** → _service lifetime_ → host cleanup
- **Actor call** → _generation lifetime_ → actor cleanup`
  },
  {
    level: "Intermediate",
    prompt: "When can a managed library coexist with Atto’s zero-GC guest objective?",
    correct: ["Foreign objects stay in a bounded managed runtime with explicit lifetime rules at the bridge"],
    alternatives: ["All guest objects rely on the foreign tracing collector", "Foreign references cross the bridge without ownership tracking"],
    hint: "Which heap depends on tracing for reclamation?",
    explanation: "The objective concerns guest reclamation. A managed dependency needs a defined boundary and does not make the whole host collector-free.",
    diagram: `- **Guest values** → _ownership cleanup_ → guest heap
- **Foreign values** → _managed collector_ → foreign heap`
  },
  {
    level: "Advanced",
    prompt: "Before two actors use one mutable foreign object, what must the bridge establish?",
    correct: ["Who owns and releases the object", "Whether concurrent access is safe", "Which actors have authority to use it"],
    alternatives: ["Whether both actors happen to run on the same worker during the first call"],
    hint: "Who can write, and who can release the object during a call?",
    explanation: "A foreign handle can bypass local alias checks. The bridge must enforce access, synchronization and lifetime constraints.",
    diagram: `- **Shared object** → _check aliases_ → coordinate access
- **Outstanding calls** → _track lifetime_ → defer release`
  },
  {
    level: "Advanced",
    prompt: "A foreign API blocks and later invokes a callback. Which measures protect the actor runtime?",
    correct: ["Declare the blocking effect", "Run the call on a suitable worker", "Check the actor generation before admitting the callback"],
    alternatives: ["Resume the original actor directly from any foreign thread"],
    hint: "Consider both the initial wait and the eventual return path.",
    explanation: "Blocking work can occupy a scheduler thread. A delayed callback can also target an actor that has since restarted.",
    diagram: `- **Blocking call** → _qualified worker_ → scheduler stays available
- **Callback** → _validate generation_ → admit or reject`
  },
  {
    level: "Advanced",
    prompt: "A JVM integration test passes for one library version and one profile. What does that result support?",
    correct: ["The exercised behavior for that JVM configuration"],
    alternatives: ["The same library under an untested runtime version", "Every profile of that JVM backend", "Equivalent behavior on the native backend"],
    hint: "Which variables did the test actually cover?",
    explanation: "A result is bounded by its backend, library version, profile and tested contract. Broader claims need corresponding runs.",
    diagram: `- **JVM case** → _observed pass_ → scoped evidence
- **Other profiles** → _separate tests_ → evidence still needed`
  },

  {
    level: "Intermediate",
    prompt: "You port a JVM service to a standalone WebAssembly host. Which checks establish whether the port can run?",
    correct: ["The target supports the language features in use", "The host supplies bindings for required libraries", "The module can run in the chosen host"],
    alternatives: ["The service still runs on the original JVM"],
    hint: "Which assumptions depend on the runtime that loads the program?",
    explanation: "Shared source can target different instruction formats. A Java library call can work on the JVM and still lack a binding in the WebAssembly host.",
    diagram: `- **JVM build** → _resolve Java library_ → JVM binding
- **WebAssembly build** → _check host imports_ → binding required`,
    example: `| Compiler | Target example | Check separately |
| --- | --- | --- |
| atto-source.java | JVM | Java library |
| atto-source.net | .NET | CIL or Native AOT |
| atto-source.rs | Wasm | Host imports |`
  },

  {
    level: "Intermediate",
    prompt: "One guest worker is available. A handler suspends on a network reply. Which work can proceed while it waits?",
    correct: ["The host reactor can detect socket readiness", "A Mailman can decode incoming mail", "The worker can run another eligible handler"],
    alternatives: ["Two guest handlers can execute simultaneously on that worker"],
    hint: "Which work needs a guest worker and which runs in host services?",
    explanation: "Suspending frees the worker. The network reactor and mailbox services can also make progress independently. Parallel guest handlers require multiple workers.",
    diagram: `- **Guest worker** → _handler A pauses_ → run eligible B
- **Host reactor** → _reply arrives_ → signal readiness`,
    example: `| Work | One guest worker | Multiple guest workers |
| --- | --- | --- |
| NIO reactor | Socket I/O | Socket I/O |
| Mailmen | Mailbox I/O | Mailbox I/O |
| Guest code | A pauses, B runs | A and B can run together |`
  },

  {
    level: "Intermediate",
    prompt: "You call choose(alice, bob) with borrowed objects. Inside choose, what changes when the function runs set p <- bob; on a rebind parameter initially pointing to Alice?",
    correct: ["The local name p now refers to Bob"],
    alternatives: ["The caller’s alice now refers to Bob", "Bob’s fields replace Alice’s fields"],
    hint: "Track the caller’s name and the callee’s parameter separately.",
    explanation: "The caller retains ownership. Rebinding redirects the local parameter without copying object contents or granting mutation rights.",
    diagram: `- **Caller** → _after return_ → alice still names Alice
- **Callee** → _after reassignment_ → p names Bob`,
    example: `| Name | Before set | After set |
| --- | --- | --- |
| Caller’s alice | Alice | Alice |
| Local p | Alice | Bob |
| Caller’s bob | Bob | Bob |`
  },

  {
    level: "Intermediate",
    prompt: "What does :: mark in Atto construction calls and function declarations?",
    correct: ["A virtual construction call in Cart::new()", "The start of the function body in fnc square(int x) -> int ::"],
    alternatives: ["An ordinary static member in Point.diagonal(2)", "Each namespace boundary in shop.pricing.total(cart)"],
    hint: "Compare the symbol after a type name with the one after a return type.",
    explanation: "A type can expose compiler-provided construction methods. After a function signature the same punctuation opens the body. Ordinary static members and nested names use dots.",
    diagram: `- **Cart** → _::new()_ → construct an instance
- **Function signature** → _trailing ::_ → begin body`,
    example: `| Context | Atto | Meaning |
| --- | --- | --- |
| Class | ::new | Construct |
| Struct | ::make | Construct |
| After result type | :: | Body starts |
| Static member | . | Select |
| Nested name | . | Select |`
  },
];

const $ = id => document.getElementById(id);
let i = 0;
const history = new Map();

function current() {
  if (!history.has(i)) {
    const {correct, alternatives} = questions[i];
    const choices = shuffle([...correct, ...alternatives]);
    history.set(i, {choices, selected: [], graded: false, hint: false, explanation: false});
  }
  return history.get(i);
}

function saveView() {
  const state = current();
  state.selected = [...$("options").querySelectorAll("input:checked")].map(x => state.choices[x.value]);
  state.hint = $("hint-box").open;
  state.explanation = $("explanation-box").open;
}

function shuffle(a){for(let j=a.length-1;j>0;j--){const k=Math.floor(Math.random()*(j+1));[a[j],a[k]]=[a[k],a[j]];}return a;}
const difficultyLabels={Easy:"Easy / Fundamentals",Intermediate:"Medium / Intermediate",Advanced:"Hard / Advanced / Difficult"};
const difficultyOrder=['Easy','Intermediate','Advanced'];
function shuffleQuestions() {
  const tiers = difficultyOrder.map(level => shuffle(questions.filter(q => q.level === level)));
  questions.splice(0, questions.length, ...tiers.flat());
}
shuffleQuestions();

// Render known language constructs as inline code, without parsing HTML.
function formatCode(node,text){
 const pattern=/(?:\.atto\.pkg\.toml|\.atto\.toml|\.atto\.cli\.toml\b|\.oreslangc\.cfg\.toml\b|\bpackage\.json\b|\bCargo\.toml\b|\bgo\.mod\b|\b(?:checkpoint|fork|migrate|copy|shard|replicate)!!?|\bdefine serial actor\b|\bsuspends fnc\b|\b(?:atto build|atto run|attoc|atto-format|rebind|atto-source\.mini|actor-supervisor)\b|(?<![\w.])\.(?:attoi|attoh|atto\.h|atto|ores)\b|\b(?:set\s+[A-Za-z_]\w*\s*(?:<-|=)\s*[A-Za-z_]\w*;|rebind\s+[A-Za-z_]\w*\s*=\s*[A-Za-z_]\w*;)|\b(?:take_init|actor_id|failure_epoch|DeepCopyable|Copyable|Sendable|Serializable|TenantWire|E_COPY_SHALLOW_ALIAS|PoolSize|TenantVM|TenantAdmission|ActorRef|Channel|Mailman|ActorGroup|Topic|Subscription|CONTROL|SocketBroker)\b)/g;
 node.replaceChildren();let offset=0;
 for(const match of text.matchAll(pattern)){
  node.append(document.createTextNode(text.slice(offset,match.index)));
  const code=document.createElement("code");code.textContent=match[0];node.append(code);offset=match.index+match[0].length;
 }
 node.append(document.createTextNode(text.slice(offset)));
}


const hintSamples=[
 [/^What does ::/, "// Atto examples\nval cart = Cart::new();\nval p = Point::make(2, 3);\nval d = Point.diagonal(2);\n\nfnc square(int x) -> int ::\n  return x * x\nend\n\n// Atto\nshop.pricing.total(cart);\n\n// Rust\nshop::pricing::total(cart);"],
 [/^You call choose/, "fnc choose(rebind Person p, Person bob): int {\n    set p <- bob;\n    return p.value;\n}\n// choose(alice, bob)"],
 [/What does copy!!/, "let original = new Parcel();\nlet detached = copy!! original;\n// How are the two values related?"],
 [/What does copy!(?!\!)/, "val source = new Point();\nval copied = copy! source;\n// How are the two values related?"],
 [/What does rebind/, "fnc choose(rebind Person p, Person bob, bool change): int {\n    if change do\n        set p <- bob;\n    fi\n    return p.value;\n}"],
 [/define serial actor/, "define serial actor Counter\n    // Message handlers go here.\nend"]
];
function renderHintSample(question){
 const pre=$("hint-code"),code=pre.querySelector("code"),sample=hintSamples.find(([pattern])=>pattern.test(question))?.[1];
 pre.hidden=!sample;code.replaceChildren();if(!sample)return;
 const tokens=/(\/\/[^\n]*|\b(?:let|val|new|fnc|if|do|fi|return|set|rebind|define|serial|actor|end)\b|\bcopy!!?|\b\d+\b|\b(?:Person|Counter|Parcel|Point|int|bool)\b)/g;
 let offset=0;for(const m of sample.matchAll(tokens)){
 code.append(document.createTextNode(sample.slice(offset,m.index)));
 const span=document.createElement("span");span.className=m[0].startsWith("//")?"syntax-comment":/^\d/.test(m[0])?"syntax-number":/^[A-Z]/.test(m[0])?"syntax-type":"syntax-keyword";span.textContent=m[0];code.append(span);offset=m.index+m[0].length;
 }code.append(document.createTextNode(sample.slice(offset)));
}

// Only the authored Markdown list, bold label and emphasis are supported.
// Keep all content as text, including Atto operators such as "<-".
function renderDiagram(id, markdown, reveal) {
  const list = $(id);
  list.replaceChildren();
  for (const line of markdown.split("\n")) {
    const [, source, step, result] = line.match(/^- \*\*(.+?)\*\* → _(.+?)_ → (.+)$/);
    const row = document.createElement("li");
    for (const [tag, value] of [["strong", source], ["em", step], ["span", reveal ? result : "?"]]) {
      if (row.childElementCount) row.append(" → ");
      const cell = document.createElement(tag);
      cell.textContent = value;
      if (!reveal && tag === "span") cell.setAttribute("aria-label", "Predict the outcome");
      row.append(cell);
    }
    list.append(row);
  }
}

function renderMarkdownDiagram(markdown){
 const pre=$("text-diagram");
 $("placement-tables")?.remove();
 $("supervision-tree")?.remove();
 if(markdown?.startsWith("- ")){

  const root=document.createElement("ul");
  root.id="supervision-tree";
  root.setAttribute("aria-label","Example supervision tree");
  const levels=[root];
  for(const line of markdown.split("\n")){
   const depth=line.indexOf("- ")/2;
   if(depth>=levels.length){
    const children=document.createElement("ul");
    levels[depth-1].lastElementChild.append(children);
    levels.push(children);
   }
   levels.length=depth+1;
   const item=document.createElement("li"),label=document.createElement("span");
   label.textContent=line.trim().slice(2);
   item.append(label);
   levels[depth].append(item);
  }
  pre.after(root);
  return;
 }
 if(!markdown?.startsWith("| "))return;

 const figure=document.createElement("figure");
 figure.id="placement-tables";
 for(const block of markdown.split("\n\n")){
  const table=document.createElement("table");
  const [head,,...rows]=block.split("\n");
  for(const line of [head,...rows]){
   const row=table.insertRow();
   line.slice(1,-1).split("|").forEach((value,index)=>{
    const cell=document.createElement(line===head||index===0?"th":"td");
    if(line===head)cell.scope="col";
    else if(index===0)cell.scope="row";
    cell.textContent=value.trim();
    if (cell.tagName === "TD") {
      cell.className = index === 1 ? "purple" : "green";
      if (["Must wait", "Conflict", "No"].includes(cell.textContent)) cell.className = "conflict";
    }
    row.append(cell);
   });
  }
  table.setAttribute("aria-label",table.rows[0].cells[0].textContent);
  figure.append(table);
 }
 pre.after(figure);
}
function show() {
  const state = current();
  const {prompt, level, correct, hint, figure} = questions[i];
  $("progress").textContent = "Question " + (i + 1) + " of " + questions.length;
  $("bar").max = questions.length;
  $("bar").value = [...history.values()].filter(s => s.graded).length;
  formatCode($("question"), prompt);
  const label = document.createElement("span");
  label.className = "level-" + level.toLowerCase();
  label.textContent = difficultyLabels[level];
  $("difficulty").replaceChildren("Level: ", label);
  $("hint").textContent = correct.length > 1 ? "Select all that apply." : "Select one answer.";
  formatCode($("clue"), hint);
  renderHintSample(prompt);
  renderDiagram("hint-diagram", questions[i].diagram, false);
  $("hint-box").open = state.hint;
  $("actor-diagram").hidden = figure !== "actor";
  $("rebind-diagram").hidden = figure !== "rebind";
  for (const id of ["tenant-security-diagram", "pillar-map", "spawn-map"]) {
    $(id).hidden = questions[i].graphic !== id;
  }
  renderMarkdownDiagram(null);
  $("explanation").replaceChildren();
  $("text-diagram").replaceChildren();
  $("explanation-box").hidden = true;
  const field = $("options");
  field.replaceChildren();
  const legend = document.createElement("legend");
  legend.textContent = correct.length > 1 ? "Choose all correct answers" : "Choose your answer";
  field.append(legend);
  for (const [n, option] of state.choices.entries()) {
    const label = document.createElement("label"), input = document.createElement("input");
    input.type = correct.length > 1 ? "checkbox" : "radio";
    input.name = "answer";
    input.value = n;
    input.checked = state.selected.includes(option);
    const choice = document.createElement("span");
    choice.className = "choice-text";
    formatCode(choice, option);
    label.append(input, choice);
    field.append(label);
  }
  $("feedback").textContent = "";
  $("feedback").className = "";
  $("check").disabled = false;
  $("edit").hidden = true;
  $("next").hidden = true;
  $("back").disabled = i === 0;
  if (state.graded) renderFeedback();
  $("explanation-box").open = state.explanation;
  $("question").focus();
}

function renderFeedback() {
  const {choices, selected} = current();
  const {correct, explanation, diagram} = questions[i];
  const hits = selected.filter(choice => correct.includes(choice)).length;
  const wrong = selected.length - hits;
  const missing = correct.length - hits;
  const ok = !wrong && !missing;
  const feedback = $("feedback");
  feedback.className = ok ? "feedback-correct" : hits ? "feedback-partial" : "feedback-wrong";
  feedback.textContent = ok ? "Correct!" :
    (hits ? "Not quite. " : "Incorrect. ") +
    hits + " of " + correct.length + " correct choices selected. " + wrong + " incorrect, " + missing + " missed.";

  for (const input of $("options").querySelectorAll("input")) {
    input.disabled = true;
    const right = correct.includes(choices[input.value]);
    if (!right && !input.checked) continue;
    const marker = document.createElement("span");
    marker.className = right ? (input.checked ? "right" : "missed") : "wrong";
    marker.textContent = right ? (input.checked ? "Correct choice" : "Missed correct choice") : "Incorrect choice";
    input.parentElement.classList.add("choice-" + marker.className);
    input.parentElement.append(marker);
  }
  formatCode($("explanation"), explanation);
  renderDiagram("text-diagram", diagram, true);
  renderMarkdownDiagram(questions[i].example);
  $("bar").value = [...history.values()].filter(s => s.graded).length;
  $("check").disabled = true;
  $("edit").hidden = false;
  $("explanation-box").hidden = false;
  $("next").hidden = false;
  $("next").textContent = i === questions.length - 1 ? "See results" : "Next question";
}

$("check").addEventListener("click", () => {
  const state = current();
  if (state.graded) return;
  saveView();
  if (!state.selected.length) {
    $("feedback").textContent = "Choose an answer first.";
    return;
  }
  state.graded = true;
  renderFeedback();
});

$("edit").addEventListener("click", () => {
  const state = current();
  if (!state.graded) return;
  saveView();
  state.graded = false;
  state.explanation = false;
  show();
});

$("back").addEventListener("click", () => {
  if (i === 0) return;
  saveView();
  i--;
  show();
});

$("next").addEventListener("click", () => {
  if (!current().graded) return;
  saveView();
  if (++i < questions.length) return show();
  const score = questions.filter(({correct}, index) => {
    const {selected} = history.get(index);
    return selected.length === correct.length && correct.every(choice => selected.includes(choice));
  }).length;
  $("game").hidden = true;
  $("result").hidden = false;
  $("score").textContent = score + " / " + questions.length + " (" + Math.round(score / questions.length * 100) + "%)";
  $("score").focus();
});

$("retry").addEventListener("click", () => {
  i = 0;
  history.clear();
  shuffleQuestions();
  $("result").hidden = true;
  $("welcome").hidden = false;
  $("start").focus();
});

$("start").addEventListener("click", () => {
  $("welcome").hidden = true;
  $("game").hidden = false;
  show();
});
