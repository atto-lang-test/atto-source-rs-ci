//! Trusted host adapter and checks for resolved execution contracts.
//! The embedding supplies authenticated profiles and complete summaries.
//! No source inference, artifact authentication or guest ABI is implied.
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    TenantVm,
    SingleThread,
    Unsupported,
    TrustedNative,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Denial {
    NativeThread,
    Blocking,
    Quota,
    Spawn,
    Panic,
    Unknown,
    Send,
    Sync,
    Scope,
    Suspension,
    Heap,
    Authority,
    Representation,
}

/// Capability for a single host budget. The embedding retains one instance per
/// budget across requests and never exposes construction through a guest ABI.
pub struct Threads {
    profile: Profile,
    available: AtomicUsize,
}
struct Permit<'a>(&'a AtomicUsize);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}
impl Threads {
    pub fn new(profile: Profile, limit: usize) -> Self {
        Self {
            profile,
            available: AtomicUsize::new(limit),
        }
    }
    /// Blocking scoped bridge for callers outside scheduler carriers.
    /// No join handle escapes. Rust verifies closure and result Send and
    /// requires Sync for borrowed shared data. The quota covers physical join.
    pub fn spawn_join_blocking<T: Send>(
        &self,
        blocking_allowed: bool,
        job: impl FnOnce() -> T + Send,
    ) -> Result<T, Denial> {
        if self.profile != Profile::TrustedNative {
            return Err(Denial::NativeThread);
        }
        if !blocking_allowed {
            return Err(Denial::Blocking);
        }
        let mut n = self.available.load(Ordering::Acquire);
        loop {
            let next = n.checked_sub(1).ok_or(Denial::Quota)?;
            match self
                .available
                .compare_exchange_weak(n, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => break,
                Err(actual) => n = actual,
            }
        }
        let _permit = Permit(&self.available);
        std::thread::scope(|scope| {
            let thread = std::thread::Builder::new()
                .spawn_scoped(scope, job)
                .map_err(|_| Denial::Spawn)?;
            thread.join().map_err(|_| Denial::Panic)
        })
    }
}

/// Direct effects include host calls, callbacks and destructors. An unresolved
/// indirect target or absent imported summary must be represented as Unknown.
pub enum Effect {
    Pure,
    Blocking,
    NativeThread,
    Unknown,
}
pub struct Callable<'a> {
    pub effects: &'a [Effect],
    pub callees: &'a [usize],
}
pub fn check_calls(
    graph: &[Callable<'_>],
    root: usize,
    profile: Profile,
    blocking_allowed: bool,
) -> Result<(), Denial> {
    let mut pending = vec![root];
    let mut seen = vec![false; graph.len()];
    while let Some(id) = pending.pop() {
        let node = graph.get(id).ok_or(Denial::Unknown)?;
        if seen[id] {
            continue;
        }
        seen[id] = true;
        if node.effects.is_empty() {
            return Err(Denial::Unknown);
        }
        for effect in node.effects {
            match effect {
                Effect::Unknown => return Err(Denial::Unknown),
                Effect::NativeThread if profile != Profile::TrustedNative => {
                    return Err(Denial::NativeThread)
                }
                Effect::Blocking if !blocking_allowed => return Err(Denial::Blocking),
                _ => {}
            }
        }
        pending.extend_from_slice(node.callees);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Boundary {
    Inline { suspends: bool },
    OwnedTask { suspends: bool },
    SharedTask { scoped: bool, suspends: bool },
    Actor { authorized: bool },
}
/// Derive from the actual representation that crosses the boundary. A codec
/// submits the independently validated decoded representation, never its source.
pub struct Value<'a> {
    pub children: &'a [usize],
    pub send: bool,
    pub sync: bool,
    pub loan: bool,
    pub private_heap_ref: bool,
    pub suspend_safe: bool,
    pub actor_representation: bool,
}
/// Check every reachable field and closure capture, including cyclic graphs.
/// SharedTask covers immutable captures only. Exclusive captures require a
/// separate proof. Actor authority must already bind destination and mode.
pub fn check_value(values: &[Value<'_>], root: usize, boundary: Boundary) -> Result<(), Denial> {
    let mut pending = vec![root];
    let mut seen = vec![false; values.len()];
    while let Some(id) = pending.pop() {
        let v = values.get(id).ok_or(Denial::Unknown)?;
        if seen[id] {
            continue;
        }
        seen[id] = true;
        match boundary {
            Boundary::Actor { authorized } => {
                if !authorized {
                    return Err(Denial::Authority);
                }
                if v.loan || v.private_heap_ref {
                    return Err(Denial::Heap);
                }
                if !v.actor_representation {
                    return Err(Denial::Representation);
                }
            }
            Boundary::Inline { suspends } => {
                if suspends && !v.suspend_safe {
                    return Err(Denial::Suspension);
                }
            }
            Boundary::OwnedTask { suspends } | Boundary::SharedTask { suspends, .. } => {
                if v.private_heap_ref {
                    return Err(Denial::Heap);
                }
                if suspends && !v.suspend_safe {
                    return Err(Denial::Suspension);
                }
                if let Boundary::SharedTask { scoped, .. } = boundary {
                    if !scoped {
                        return Err(Denial::Scope);
                    }
                    if !v.sync {
                        return Err(Denial::Sync);
                    }
                } else {
                    if v.loan {
                        return Err(Denial::Scope);
                    }
                    if !v.send {
                        return Err(Denial::Send);
                    }
                }
            }
        }
        pending.extend_from_slice(v.children);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_profiles_never_start_job() {
        for profile in [
            Profile::TenantVm,
            Profile::SingleThread,
            Profile::Unsupported,
        ] {
            let g = Threads::new(profile, 8);
            let calls = AtomicUsize::new(0);
            assert_eq!(
                g.spawn_join_blocking(true, || calls.fetch_add(1, Ordering::Relaxed)),
                Err(Denial::NativeThread)
            );
            assert_eq!(calls.load(Ordering::Relaxed), 0);
        }
    }
    #[test]
    fn real_thread_joins_and_restores_budget_after_panic() {
        let g = Threads::new(Profile::TrustedNative, 1);
        let parent = std::thread::current().id();
        let input = String::from("atto");
        assert_eq!(g.spawn_join_blocking(false, || ()), Err(Denial::Blocking));
        let result = g.spawn_join_blocking(true, || {
            assert_ne!(parent, std::thread::current().id());
            assert_eq!(g.spawn_join_blocking(true, || ()), Err(Denial::Quota));
            input.len()
        });
        assert_eq!(result, Ok(4));
        assert_eq!(
            g.spawn_join_blocking(true, || -> () { panic!("test") }),
            Err(Denial::Panic)
        );
        assert_eq!(g.spawn_join_blocking(true, || 42), Ok(42));
    }
    #[test]
    fn indirect_calls_cycles_and_missing_summaries() {
        let mut graph = [
            Callable {
                effects: &[Effect::Pure],
                callees: &[1],
            },
            Callable {
                effects: &[Effect::Pure],
                callees: &[0, 2],
            },
            Callable {
                effects: &[Effect::NativeThread],
                callees: &[],
            },
        ];
        assert_eq!(
            check_calls(&graph, 0, Profile::TenantVm, true),
            Err(Denial::NativeThread)
        );
        assert_eq!(check_calls(&graph, 0, Profile::TrustedNative, true), Ok(()));
        graph[2].effects = &[Effect::Blocking];
        assert_eq!(
            check_calls(&graph, 0, Profile::TrustedNative, false),
            Err(Denial::Blocking)
        );
        graph[2].effects = &[Effect::Unknown];
        assert_eq!(
            check_calls(&graph, 0, Profile::TrustedNative, true),
            Err(Denial::Unknown)
        );
        assert_eq!(
            check_calls(&graph[..2], 0, Profile::TenantVm, true),
            Err(Denial::Unknown)
        );
    }
    fn value(children: &'static [usize]) -> Value<'static> {
        Value {
            children,
            send: true,
            sync: true,
            loan: false,
            private_heap_ref: false,
            suspend_safe: true,
            actor_representation: true,
        }
    }
    #[test]
    fn nested_captures_and_private_aliases() {
        let mut graph = [value(&[1]), value(&[0, 2]), value(&[])];
        let actor = Boundary::Actor { authorized: true };
        let task = Boundary::OwnedTask { suspends: true };
        assert_eq!(check_value(&graph, 0, actor), Ok(()));
        graph[2].private_heap_ref = true;
        assert_eq!(check_value(&graph, 0, actor), Err(Denial::Heap));
        assert_eq!(check_value(&graph, 0, task), Err(Denial::Heap));
        graph[2].private_heap_ref = false;
        graph[2].actor_representation = false;
        assert_eq!(check_value(&graph, 0, task), Ok(()));
        assert_eq!(check_value(&graph, 0, actor), Err(Denial::Representation));
        graph[2].send = false;
        assert_eq!(check_value(&graph, 0, task), Err(Denial::Send));
        assert_eq!(check_value(&graph[..2], 0, task), Err(Denial::Unknown));
        assert_eq!(
            check_value(&graph, 0, Boundary::Actor { authorized: false }),
            Err(Denial::Authority)
        );
    }
    #[test]
    fn inline_and_independent_borrowing() {
        let mut graph = [value(&[])];
        graph[0].loan = true;
        let shared = Boundary::SharedTask {
            scoped: true,
            suspends: false,
        };
        assert_eq!(check_value(&graph, 0, shared), Ok(()));
        assert_eq!(
            check_value(&graph, 0, Boundary::OwnedTask { suspends: false }),
            Err(Denial::Scope)
        );
        assert_eq!(
            check_value(
                &graph,
                0,
                Boundary::SharedTask {
                    scoped: false,
                    suspends: false
                }
            ),
            Err(Denial::Scope)
        );
        graph[0].sync = false;
        assert_eq!(check_value(&graph, 0, shared), Err(Denial::Sync));
        graph[0].suspend_safe = false;
        assert_eq!(
            check_value(&graph, 0, Boundary::Inline { suspends: false }),
            Ok(())
        );
        assert_eq!(
            check_value(&graph, 0, Boundary::Inline { suspends: true }),
            Err(Denial::Suspension)
        );
    }
}
