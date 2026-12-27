# Actor admission and durability metadata (TARGET)

AI-assisted by OpenAI ChatGPT. Companion to CRITICAL_SUSPENDS_ACTOR_TURN_V1.md and atto-spec chapter 22 / PR #1124. This extends the existing contract; no new syntax or ABI layout is ratified.

Typed HIR/MIR must preserve declaration execution mode (concurrent or serial DATA receive), invocation kind (DATA or independent method), explicit callable effects, bounded admission policy and actor incarnation. A serial DATA reservation spans suspension; independent methods remain subject to existing critical-loan checks. No physical guard spans suspension. Concurrent mode allows multiple independent frames; single-thread guest profiles need not physically overlap. Do not erase mode or effects during optimization or AOT lowering.

Runtime tickets must bind actor identity, incarnation and unique invocation identity. Retirement is authenticated and idempotent; stale completion cannot retire another invocation. Checkpoint only at proven safe boundaries unless continuation serialization is independently qualified. Restore and migrate preserve mode, fence old authority and reject unknown metadata; fork creates independent identity. Never serialize native pointers or live loans.

Evidence targets AED-01 through AED-09 (atto-platform-conformance #2425). All NOT_EXECUTED. No guest interpreter fallback. Existing critical contract remains authoritative for guards and effects; no parallel competing scheduler is proposed.
