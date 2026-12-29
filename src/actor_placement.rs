//! Host placement and heap lifecycle only. No guest execution or sandbox.
//! Host owns the broker. Recheck placement for every operation, including resume.
//! Actor IDs are opaque host handles. Never deserialize these from guest data.
use crate::actor_slab_heap::{Config, ScopedHandle32};
use crate::actor_slab_temporal_heap::{Error, LoanView, Mode, TemporalHeap};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    Shared,
    Isolated,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Trusted,
    Untrusted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Actor(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tenant(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Direct(Dispatch),
    Hosted(Tenant),
}

fn fresh() -> Result<u64, Error> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut current = NEXT.load(Ordering::Relaxed);
    loop {
        let next = current.checked_add(1).ok_or(Error::Closed)?;
        match NEXT.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(id) => return Ok(id),
            Err(actual) => current = actual,
        }
    }
}
struct Domain {
    remaining: usize,
    live: bool,
}
struct Entry {
    placement: Placement,
    heap: TemporalHeap,
    cap: usize,
    live: bool,
}
pub struct Broker {
    remaining: usize,
    actors: BTreeMap<Actor, Entry>,
    tenants: BTreeMap<Tenant, Domain>,
}
impl Broker {
    /// Budget counts slab peak reservations. Host records and loan tables are separate.
    pub fn new(slab_budget: usize) -> Self {
        Self {
            remaining: slab_budget,
            actors: BTreeMap::new(),
            tenants: BTreeMap::new(),
        }
    }
    pub fn tenant(&mut self, budget: usize) -> Result<Tenant, Error> {
        let t = Tenant(fresh()?);
        self.tenants.insert(
            t,
            Domain {
                remaining: budget,
                live: true,
            },
        );
        Ok(t)
    }
    /// Host supplies authenticated trust. Until qualified confinement is wired,
    /// even hosted untrusted requests fail closed.
    pub fn spawn(
        &mut self,
        trust: Trust,
        placement: Placement,
        config: Config,
        slots: usize,
        loans: usize,
        cap: usize,
    ) -> Result<Actor, Error> {
        if trust != Trust::Trusted {
            return Err(Error::Authority);
        }
        let tenant = match placement {
            Placement::Direct(_) => None,
            Placement::Hosted(t) => Some(
                self.tenants
                    .get_mut(&t)
                    .filter(|d| d.live)
                    .ok_or(Error::Authority)?,
            ),
        };
        if cap == 0 || cap > self.remaining || tenant.as_ref().is_some_and(|d| cap > d.remaining) {
            return Err(Error::Bounds);
        }
        let id = Actor(fresh()?);
        let heap = TemporalHeap::new_with_aggregate_peak_budget(config, slots, loans, cap)?;
        if let Some(d) = tenant {
            d.remaining -= cap
        }
        self.remaining -= cap;
        self.actors.insert(
            id,
            Entry {
                placement,
                heap,
                cap,
                live: true,
            },
        );
        Ok(id)
    }
    fn active(&self, a: Actor) -> Result<&Entry, Error> {
        let e = self
            .actors
            .get(&a)
            .filter(|e| e.live)
            .ok_or(Error::Closed)?;
        if let Placement::Hosted(t) = e.placement {
            self.tenants
                .get(&t)
                .filter(|d| d.live)
                .ok_or(Error::Authority)?;
        }
        Ok(e)
    }
    pub fn placement(&self, a: Actor) -> Result<Placement, Error> {
        Ok(self.active(a)?.placement)
    }
    pub fn allocate(&self, a: Actor, n: usize) -> Result<ScopedHandle32, Error> {
        self.active(a)?.heap.allocate(n)
    }
    pub fn with_loan<R>(
        &self,
        a: Actor,
        h: &ScopedHandle32,
        mode: Mode,
        body: impl for<'a> FnOnce(LoanView<'a>) -> R,
    ) -> Result<R, Error> {
        self.active(a)?.heap.with_loan(h, mode, body)
    }
    pub fn destroy(&self, a: Actor, h: &ScopedHandle32) -> Result<(), Error> {
        self.active(a)?.heap.destroy(h)
    }
    /// Exclusive access waits for scoped loans. Failed stops retain the charge.
    pub fn retire(&mut self, a: Actor) -> Result<(), Error> {
        let e = self.actors.get_mut(&a).ok_or(Error::Closed)?;
        e.live = false;
        e.heap.stop()?;
        if let Placement::Hosted(t) = e.placement {
            self.tenants.get_mut(&t).ok_or(Error::Authority)?.remaining += e.cap;
        }
        self.remaining += e.cap;
        self.actors.remove(&a);
        Ok(())
    }
    pub fn revoke(&mut self, t: Tenant) -> Result<(), Error> {
        self.tenants.get_mut(&t).ok_or(Error::Authority)?.live = false;
        let ids: Vec<_> = self
            .actors
            .iter()
            .filter(|(_, e)| e.placement == Placement::Hosted(t))
            .map(|(&id, _)| id)
            .collect();
        for a in ids {
            self.retire(a)?
        }
        self.tenants.remove(&t);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CAP: usize = 1 << 20;
    fn spawn(b: &mut Broker, p: Placement, trust: Trust) -> Result<Actor, Error> {
        let mut c = Config::new(65536, 65536);
        c.commit_granule = 4096;
        c.handle_capacity = 2;
        c.handle_generation_bits = 2;
        b.spawn(trust, p, c, 2, 2, CAP)
    }
    #[test]
    fn placement_and_retirement() {
        let mut b = Broker::new(4 * CAP);
        let shared = Placement::Direct(Dispatch::Shared);
        let isolated = Placement::Direct(Dispatch::Isolated);
        for p in [shared, isolated] {
            assert_eq!(spawn(&mut b, p, Trust::Untrusted), Err(Error::Authority));
        }
        let a = spawn(&mut b, shared, Trust::Trusted).unwrap();
        let x = spawn(&mut b, isolated, Trust::Trusted).unwrap();
        assert!(b.tenants.is_empty());
        let t = b.tenant(CAP).unwrap();
        let p = Placement::Hosted(t);
        assert_eq!(spawn(&mut b, p, Trust::Untrusted), Err(Error::Authority));
        let y = spawn(&mut b, p, Trust::Trusted).unwrap();
        assert_eq!(spawn(&mut b, p, Trust::Trusted), Err(Error::Bounds));
        let u = b.tenant(CAP).unwrap();
        let z = spawn(&mut b, Placement::Hosted(u), Trust::Trusted).unwrap();
        assert_eq!(spawn(&mut b, shared, Trust::Trusted), Err(Error::Bounds));
        let h = b.allocate(a, 8).unwrap();
        for other in [x, y, z] {
            let local = b.allocate(other, 8).unwrap();
            assert_eq!(local.word(), h.word());
            assert!(b.with_loan(other, &h, Mode::Read, |_| ()).is_err());
        }
        b.revoke(t).unwrap();
        assert!(b.allocate(y, 1).is_err());
        assert_eq!(spawn(&mut b, p, Trust::Trusted), Err(Error::Authority));
        for other in [a, x, z] {
            assert!(b.placement(other).is_ok())
        }
        b.retire(a).unwrap();
        assert!(b.retire(a).is_err());
        let next = spawn(&mut b, shared, Trust::Trusted).unwrap();
        b.allocate(next, 8).unwrap();
        assert!(b.with_loan(next, &h, Mode::Read, |_| ()).is_err());
        b.retire(next).unwrap();
        b.revoke(u).unwrap();
        b.retire(x).unwrap();
        assert_eq!(b.remaining, 4 * CAP);
    }
}
