//! Trusted-host receive admission ledger; not guest execution or a carrier scheduler.
//! Caller serializes transitions and independently authenticates physical returns,
//! producer wake authority, and cleanup. Tickets are replay fences, not credentials.
//! Fixed capacity; no memory allocation in admission/transition methods.
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_GATE: AtomicU64 = AtomicU64::new(1);
fn next_gate(counter: &AtomicU64) -> Result<u64, Error> {
    let mut current = counter.load(Ordering::Relaxed);
    loop {
        let next = current.checked_add(1).ok_or(Error::Exhausted)?;
        match counter.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Ok(current),
            Err(actual) => current = actual,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Data, Method }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Concurrent, Serial }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidConfig, Fenced, Capacity, Exhausted, Stale, WrongPhase }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invocation { gate: u64, actor: u64, incarnation: u64, id: u64, slot: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn { invocation: Invocation, sequence: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wait { invocation: Invocation, sequence: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Ready, Running(Turn), Parking(Turn, Wait, bool), Parked(Wait),
    CleanupReady, Cleaning(Turn), Quarantined,
}
#[derive(Clone, Copy, Debug)]
struct Entry { ticket: Invocation, kind: Kind, phase: Phase, cancelled: bool }

/// Opaque, process-local tokens. Only the trusted owner may confirm returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replacement { gate: u64, sequence: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin { invocation: Invocation, sequence: u64 }

/// A gate belongs to one authenticated local incarnation. The external owner
/// must enforce unique durable incarnation authority across processes/restore.
pub struct Admission<const N: usize> {
    gate: u64, actor: u64, incarnation: u64, mode: Mode,
    data_limit: usize, method_limit: usize, next: u64, fenced: bool,
    generation: u64, replacing: Option<Replacement>,
    pins: [Option<Pin>; N],
    slots: [Option<Entry>; N],
}
impl<const N: usize> Admission<N> {
    pub fn new(actor: u64, incarnation: u64, mode: Mode, data_limit: usize,
               method_limit: usize) -> Result<Self, Error> {
        if actor == 0 || incarnation == 0 || data_limit == 0
            || (mode == Mode::Serial && data_limit != 1)
            || data_limit.checked_add(method_limit).filter(|n| *n <= N).is_none() {
            return Err(Error::InvalidConfig);
        }
        let gate = next_gate(&NEXT_GATE)?;
        Ok(Self { gate, actor, incarnation, mode, data_limit, method_limit,
            next: 0, fenced: false, generation: 1, replacing: None, pins: [None; N], slots: [None; N] })
    }
    fn issue(&mut self) -> Result<u64, Error> {
        self.next = self.next.checked_add(1).ok_or(Error::Exhausted)?;
        Ok(self.next)
    }
    fn entry(&self, t: Invocation) -> Result<Entry, Error> {
        self.slots.get(t.slot).copied().flatten().filter(|e| e.ticket == t)
            .ok_or(Error::Stale)
    }
    fn set(&mut self, t: Invocation, e: Entry) { self.slots[t.slot] = Some(e); }
    pub fn mode(&self) -> Mode { self.mode }
    pub fn live(&self, kind: Kind) -> usize {
        self.slots.iter().flatten().filter(|e| e.kind == kind).count()
    }
    pub fn admit(&mut self, kind: Kind) -> Result<Invocation, Error> {
        if self.fenced || self.replacing.is_some() { return Err(Error::Fenced); }
        let limit = match kind { Kind::Data => self.data_limit, Kind::Method => self.method_limit };
        if self.live(kind) >= limit { return Err(Error::Capacity); }
        let slot = self.slots.iter().position(Option::is_none).ok_or(Error::Capacity)?;
        let t = Invocation { gate: self.gate, actor: self.actor, incarnation: self.incarnation,
            id: self.issue()?, slot };
        self.set(t, Entry { ticket: t, kind, phase: Phase::Ready, cancelled: false });
        Ok(t)
    }
    /// Caller separately acquires a physical worker and any required state loans.
    pub fn begin(&mut self, t: Invocation) -> Result<Turn, Error> {
        let mut e = self.entry(t)?;
        if e.phase != Phase::Ready { return Err(Error::WrongPhase); }
        let turn = Turn { invocation: t, sequence: self.issue()? };
        e.phase = Phase::Running(turn);
        self.set(t, e);
        Ok(turn)
    }
    /// Prepare wait before the physical turn returns; a producer may signal early.
    pub fn prepare_wait(&mut self, turn: Turn) -> Result<Wait, Error> {
        let t = turn.invocation;
        let mut e = self.entry(t)?;
        if e.phase != Phase::Running(turn) { return Err(Error::WrongPhase); }
        let wait = Wait { invocation: t, sequence: self.issue()? };
        e.phase = Phase::Parking(turn, wait, false);
        self.set(t, e);
        Ok(wait)
    }
    /// Does not execute guest or return physical capacity.
    pub fn wake(&mut self, wait: Wait) -> Result<(), Error> {
        let t = wait.invocation;
        let mut e = self.entry(t)?;
        if e.cancelled { return Err(Error::WrongPhase); }
        e.phase = match e.phase {
            Phase::Parking(turn, pending, false) if pending == wait => Phase::Parking(turn, wait, true),
            Phase::Parked(pending) if pending == wait => Phase::Ready,
            _ => return Err(Error::WrongPhase),
        };
        self.set(t, e);
        Ok(())
    }
    /// Trusted callback only: exact physical turn has returned.
    pub fn confirm_park_returned(&mut self, turn: Turn) -> Result<(), Error> {
        let t = turn.invocation;
        let mut e = self.entry(t)?;
        let Phase::Parking(active, wait, woken) = e.phase else { return Err(Error::WrongPhase); };
        if active != turn { return Err(Error::WrongPhase); }
        e.phase = if e.cancelled { Phase::CleanupReady }
            else if woken { Phase::Ready } else { Phase::Parked(wait) };
        self.set(t, e);
        Ok(())
    }
    /// Logical request only; running/parking turns still own their physical debt.
    pub fn cancel(&mut self, t: Invocation) -> Result<(), Error> {
        let mut e = self.entry(t)?;
        e.cancelled = true;
        if matches!(e.phase, Phase::Ready | Phase::Parked(_)) { e.phase = Phase::CleanupReady; }
        self.set(t, e);
        Ok(())
    }
    /// Trusted terminal physical return, normal or cancelled. Cleanup remains owed.
    pub fn finish_turn(&mut self, turn: Turn) -> Result<(), Error> {
        let t = turn.invocation;
        let mut e = self.entry(t)?;
        if e.phase != Phase::Running(turn) { return Err(Error::WrongPhase); }
        e.phase = Phase::CleanupReady;
        self.set(t, e);
        Ok(())
    }
    pub fn begin_cleanup(&mut self, t: Invocation) -> Result<Turn, Error> {
        let mut e = self.entry(t)?;
        if self.pins.iter().flatten().any(|p| p.invocation == t) { return Err(Error::WrongPhase); }
        if e.phase != Phase::CleanupReady { return Err(Error::WrongPhase); }
        let turn = Turn { invocation: t, sequence: self.issue()? };
        e.phase = Phase::Cleaning(turn);
        self.set(t, e);
        Ok(turn)
    }
    /// Trusted physical cleanup return. Uncertain/failed destruction quarantines
    /// the slot and retains its debt; never retries an ambiguous destruction.
    pub fn finish_cleanup(&mut self, turn: Turn, proven_retired: bool) -> Result<(), Error> {
        let t = turn.invocation;
        let mut e = self.entry(t)?;
        if e.phase != Phase::Cleaning(turn) { return Err(Error::WrongPhase); }
        if proven_retired { self.slots[t.slot] = None; }
        else { e.phase = Phase::Quarantined; self.set(t, e); }
        Ok(())
    }
    /// Register before publishing a callback, child or foreign job. Existing
    /// turns may acquire pins during drain. Capacity failure forbids dispatch.
    pub fn pin(&mut self, turn: Turn) -> Result<Pin, Error> {
        let invocation = turn.invocation;
        let e = self.entry(invocation)?;
        if self.fenced || e.cancelled || e.phase != Phase::Running(turn) {
            return Err(Error::WrongPhase);
        }
        let slot = self.pins.iter().position(Option::is_none).ok_or(Error::Capacity)?;
        let pin = Pin { invocation, sequence: self.issue()? };
        self.pins[slot] = Some(pin);
        Ok(pin)
    }
    /// Confirm physical return, never merely a cancellation or timeout.
    pub fn unpin_returned(&mut self, pin: Pin) -> Result<(), Error> {
        let slot = self.pins.iter().position(|p| *p == Some(pin)).ok_or(Error::Stale)?;
        self.pins[slot] = None;
        Ok(())
    }
    pub fn generation(&self) -> u64 { self.generation }
    /// Stage only a validated image. The host serializes publication and
    /// checks external authority, CONTROL and image compatibility separately.
    pub fn begin_replacement(&mut self, expected: u64) -> Result<Replacement, Error> {
        if self.fenced { return Err(Error::Fenced); }
        if self.generation != expected { return Err(Error::Stale); }
        if self.replacing.is_some() { return Err(Error::WrongPhase); }
        self.generation.checked_add(1).ok_or(Error::Exhausted)?;
        let op = Replacement { gate: self.gate, sequence: self.issue()? };
        self.replacing = Some(op);
        Ok(op)
    }
    fn validate_op(&self, op: Replacement) -> Result<(), Error> {
        if self.fenced { return Err(Error::Fenced); }
        if self.replacing != Some(op) { return Err(Error::Stale); }
        Ok(())
    }
    pub fn abort_replacement(&mut self, op: Replacement) -> Result<(), Error> {
        self.validate_op(op)?;
        self.replacing = None;
        Ok(())
    }
    fn drained(&self) -> bool {
        self.slots.iter().all(Option::is_none) && self.pins.iter().all(Option::is_none)
    }
    /// Call under the same owner lock as infallible image publication.
    /// Does not authorize unloading other instances' shared image references.
    pub fn commit_replacement(&mut self, op: Replacement) -> Result<u64, Error> {
        self.validate_op(op)?;
        if !self.drained() { return Err(Error::WrongPhase); }
        self.generation = self.generation.checked_add(1).ok_or(Error::Exhausted)?;
        self.replacing = None;
        Ok(self.generation)
    }
    /// Fence new work; existing invocations may drain. STOP must separately cancel
    /// live work and revoke external ingress. This is not a durable fence.
    pub fn fence(&mut self) { self.fenced = true; self.replacing = None; }
    /// Necessary, never sufficient, condition for quiescent durable checkpoint.
    pub fn checkpoint_ready(&self) -> bool {
        self.fenced && self.drained()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drain<const N: usize>(g: &mut Admission<N>, t: Invocation) {
        let c = g.begin_cleanup(t).unwrap();
        g.finish_cleanup(c, true).unwrap();
        assert_eq!(g.finish_cleanup(c, true), Err(Error::Stale));
    }
    #[test]
    fn serial_reserves_data_during_wait_but_not_method_lane() {
        let mut g = Admission::<2>::new(1, 1, Mode::Serial, 1, 1).unwrap();
        let t = g.admit(Kind::Data).unwrap();
        let turn = g.begin(t).unwrap();
        let w = g.prepare_wait(turn).unwrap();
        assert_eq!(g.admit(Kind::Data), Err(Error::Capacity));
        let m = g.admit(Kind::Method).unwrap();
        let mt = g.begin(m).unwrap();
        g.finish_turn(mt).unwrap(); drain(&mut g, m);
        g.wake(w).unwrap(); // early signal cannot enter before physical return
        assert_eq!(g.wake(w), Err(Error::WrongPhase));
        assert_eq!(g.begin(t), Err(Error::WrongPhase));
        g.confirm_park_returned(turn).unwrap();
        let turn2 = g.begin(t).unwrap();
        let w2 = g.prepare_wait(turn2).unwrap();
        assert_ne!(w, w2);
        assert_eq!(g.wake(w), Err(Error::WrongPhase));
        assert_eq!(g.confirm_park_returned(turn), Err(Error::WrongPhase));
        g.confirm_park_returned(turn2).unwrap();
        g.wake(w2).unwrap();
        let turn3 = g.begin(t).unwrap();
        assert_eq!(g.finish_turn(turn2), Err(Error::WrongPhase));
        g.finish_turn(turn3).unwrap(); drain(&mut g, t);
        assert!(g.admit(Kind::Data).is_ok());
    }
    #[test]
    fn concurrent_two_live_and_stale_slot_reuse() {
        let mut g = Admission::<2>::new(1, 1, Mode::Concurrent, 2, 0).unwrap();
        let a = g.admit(Kind::Data).unwrap();
        let b = g.admit(Kind::Data).unwrap();
        let at = g.begin(a).unwrap();
        let bt = g.begin(b).unwrap();
        assert_eq!(g.live(Kind::Data), 2);
        g.finish_turn(at).unwrap(); drain(&mut g, a);
        let c = g.admit(Kind::Data).unwrap();
        assert_eq!(a.slot, c.slot);
        assert_eq!(g.cancel(a), Err(Error::Stale));
        assert_eq!(g.finish_turn(at), Err(Error::Stale));
        assert_eq!(g.live(Kind::Data), 2);
        g.finish_turn(bt).unwrap(); drain(&mut g, b);
        g.cancel(c).unwrap(); drain(&mut g, c);
        g.fence(); assert!(g.checkpoint_ready());
        let mut restored = Admission::<2>::new(1, 2, Mode::Concurrent, 2, 0).unwrap();
        let d = restored.admit(Kind::Data).unwrap();
        assert_eq!(restored.cancel(a), Err(Error::Stale));
        assert_eq!(restored.cancel(c), Err(Error::Stale));
        assert_eq!(restored.live(Kind::Data), 1);
        assert_ne!(d, c);
    }
    #[test]
    fn cancellation_never_frees_live_or_uncertain_cleanup() {
        let mut g = Admission::<1>::new(1, 1, Mode::Serial, 1, 0).unwrap();
        let t = g.admit(Kind::Data).unwrap();
        let turn = g.begin(t).unwrap();
        let w = g.prepare_wait(turn).unwrap();
        g.cancel(t).unwrap();
        assert_eq!(g.wake(w), Err(Error::WrongPhase));
        assert_eq!(g.begin_cleanup(t), Err(Error::WrongPhase));
        g.fence(); assert!(!g.checkpoint_ready());
        g.confirm_park_returned(turn).unwrap();
        let c = g.begin_cleanup(t).unwrap();
        assert_eq!(g.finish_cleanup(turn, true), Err(Error::WrongPhase));
        g.finish_cleanup(c, false).unwrap();
        assert_eq!(g.finish_cleanup(c, true), Err(Error::WrongPhase));
        assert_eq!(g.begin_cleanup(t), Err(Error::WrongPhase));
        assert_eq!(g.live(Kind::Data), 1);
        assert!(!g.checkpoint_ready());
        assert_eq!(g.admit(Kind::Data), Err(Error::Fenced));
    }
    #[test]
    fn cancellation_after_early_wake_and_running_return_drains_once() {
        let mut g = Admission::<1>::new(1, 1, Mode::Serial, 1, 0).unwrap();
        let t = g.admit(Kind::Data).unwrap();
        let turn = g.begin(t).unwrap();
        let w = g.prepare_wait(turn).unwrap();
        g.wake(w).unwrap();
        g.cancel(t).unwrap();
        g.confirm_park_returned(turn).unwrap();
        assert_eq!(g.begin(t), Err(Error::WrongPhase));
        assert_eq!(g.wake(w), Err(Error::WrongPhase));
        assert_eq!(g.admit(Kind::Data), Err(Error::Capacity));
        drain(&mut g, t);
        let t2 = g.admit(Kind::Data).unwrap();
        let turn2 = g.begin(t2).unwrap();
        g.cancel(t2).unwrap();
        assert_eq!(g.begin_cleanup(t2), Err(Error::WrongPhase));
        g.finish_turn(turn2).unwrap();
        drain(&mut g, t2);
        g.fence();
        assert!(g.checkpoint_ready());
    }
    #[test]
    fn gate_counter_exhaustion_is_nonwrapping() {
        let local = AtomicU64::new(u64::MAX - 1);
        assert_eq!(next_gate(&local), Ok(u64::MAX - 1));
        assert_eq!(next_gate(&local), Err(Error::Exhausted));
        assert_eq!(local.load(Ordering::Relaxed), u64::MAX);
    }
    #[test]
    fn checked_exhaustion_and_foreign_gate() {
        assert!(Admission::<2>::new(1, 1, Mode::Serial, 2, 0).is_err());
        let mut a = Admission::<1>::new(1, 1, Mode::Serial, 1, 0).unwrap();
        let mut b = Admission::<1>::new(1, 1, Mode::Serial, 1, 0).unwrap();
        let t = a.admit(Kind::Data).unwrap();
        let _ = b.admit(Kind::Data).unwrap();
        assert_eq!(b.cancel(t), Err(Error::Stale));
        a.next = u64::MAX;
        assert_eq!(a.begin(t), Err(Error::Exhausted));
        assert_eq!(a.live(Kind::Data), 1);
        assert_eq!(a.entry(t).unwrap().phase, Phase::Ready);
    }

    #[test]
    fn replacement_waits_for_both_lanes_and_physical_debt() {
        for mode in [Mode::Serial, Mode::Concurrent] {
            let mut g = Admission::<2>::new(7, 1, mode, 1, 1).unwrap();
            let t = g.admit(Kind::Data).unwrap();
            let m = g.admit(Kind::Method).unwrap();
            let turn = g.begin(t).unwrap();
            let op = g.begin_replacement(1).unwrap();
            assert_eq!(g.admit(Kind::Data), Err(Error::Fenced));
            let a = g.pin(turn).unwrap();
            let b = g.pin(turn).unwrap();
            assert_eq!(g.pin(turn), Err(Error::Capacity));
            let w = g.prepare_wait(turn).unwrap();
            g.cancel(t).unwrap();
            assert!(g.wake(w).is_err());
            g.confirm_park_returned(turn).unwrap();
            g.unpin_returned(a).unwrap();
            assert_eq!(g.unpin_returned(a), Err(Error::Stale));
            assert_eq!(g.begin_cleanup(t), Err(Error::WrongPhase));
            assert_eq!(g.commit_replacement(op), Err(Error::WrongPhase));
            g.unpin_returned(b).unwrap();
            drain(&mut g, t);
            assert_eq!(g.commit_replacement(op), Err(Error::WrongPhase));
            g.cancel(m).unwrap();
            drain(&mut g, m);
            assert_eq!(g.commit_replacement(op), Ok(2));
            assert_eq!(g.commit_replacement(op), Err(Error::Stale));
            assert_eq!(g.begin_replacement(1), Err(Error::Stale));
            assert!(g.admit(Kind::Data).is_ok());
            assert_eq!(g.wake(w), Err(Error::Stale));
        }
    }
    #[test]
    fn stop_dominates_abort_and_replayed_operations() {
        let mut g = Admission::<1>::new(1, 1, Mode::Concurrent, 1, 0).unwrap();
        let mut other = Admission::<1>::new(1, 1, Mode::Concurrent, 1, 0).unwrap();
        let foreign = other.begin_replacement(1).unwrap();
        let old = g.begin_replacement(1).unwrap();
        assert_eq!(g.abort_replacement(foreign), Err(Error::Stale));
        g.abort_replacement(old).unwrap();
        let op = g.begin_replacement(1).unwrap();
        assert_eq!(g.commit_replacement(old), Err(Error::Stale));
        g.fence();
        assert_eq!(g.abort_replacement(op), Err(Error::Fenced));
        assert_eq!(g.commit_replacement(op), Err(Error::Fenced));
        assert_eq!(g.admit(Kind::Data), Err(Error::Fenced));
        assert!(g.checkpoint_ready());
    }
    #[test]
    fn uncertain_cleanup_and_generation_exhaustion_fail_closed() {
        let mut g = Admission::<1>::new(1, 1, Mode::Concurrent, 1, 0).unwrap();
        let t = g.admit(Kind::Data).unwrap();
        g.cancel(t).unwrap();
        let cleanup = g.begin_cleanup(t).unwrap();
        g.finish_cleanup(cleanup, false).unwrap();
        let op = g.begin_replacement(1).unwrap();
        assert_eq!(g.commit_replacement(op), Err(Error::WrongPhase));
        g.abort_replacement(op).unwrap();
        g.generation = u64::MAX;
        assert_eq!(g.begin_replacement(u64::MAX), Err(Error::Exhausted));
        assert_eq!(g.generation(), u64::MAX);
        g.fence();
        assert!(!g.checkpoint_ready());
    }
}

/// Trusted single-owner adapter for one supervisor-actor and its fixed child
/// slots. Slots cannot be reused during this adapter's lifetime. The parent
/// authenticates the stream and assigns contiguous notice IDs starting at 1.
/// This models local decisions only. Dispatch, persistent acknowledgements,
/// schema validation and authority checks belong to the embedding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailurePolicy {
    Escalate,
    RestartWithinBudget,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decision {
    pub notice: u64,
    pub child: usize,
    pub generation: u64,
    pub restart: bool,
}
pub struct SupervisorActor<const N: usize, const C: usize, const Q: usize> {
    gate: Admission<N>,
    remaining: [u32; C],
    pending: std::collections::VecDeque<(u64, usize)>,
    last: u64,
    policy: FailurePolicy,
    staged: Option<(Replacement, FailurePolicy)>,
}
impl<const N: usize, const C: usize, const Q: usize> SupervisorActor<N, C, Q> {
    pub fn new(
        actor: u64,
        incarnation: u64,
        mode: Mode,
        budgets: [u32; C],
        policy: FailurePolicy,
    ) -> Result<Self, Error> {
        if C == 0 || Q == 0 {
            return Err(Error::InvalidConfig);
        }
        let limit = if mode == Mode::Serial { 1 } else { N };
        Ok(Self {
            gate: Admission::new(actor, incarnation, mode, limit, 0)?,
            remaining: budgets,
            pending: std::collections::VecDeque::new(),
            last: 0,
            policy,
            staged: None,
        })
    }
    /// The caller retains an unaccepted notice and must retry on capacity.
    pub fn record_failure(&mut self, notice: u64, child: usize) -> Result<(), Error> {
        if self.gate.fenced {
            return Err(Error::Fenced);
        }
        if child >= C || self.last.checked_add(1) != Some(notice) {
            return Err(Error::Stale);
        }
        if self.pending.len() >= Q {
            return Err(Error::Capacity);
        }
        self.pending.try_reserve(1).map_err(|_| Error::Capacity)?;
        self.pending.push_back((notice, child));
        self.last = notice;
        Ok(())
    }
    pub fn decide(&mut self) -> Result<Option<Decision>, Error> {
        if self.gate.fenced || self.staged.is_some() {
            return Err(Error::Fenced);
        }
        let Some((notice, child)) = self.pending.pop_front() else {
            return Ok(None);
        };
        let restart =
            self.policy == FailurePolicy::RestartWithinBudget && self.remaining[child] > 0;
        if restart {
            self.remaining[child] -= 1;
        }
        Ok(Some(Decision {
            notice,
            child,
            restart,
            generation: self.gate.generation(),
        }))
    }
    pub fn stage(&mut self, expected: u64, policy: FailurePolicy) -> Result<Replacement, Error> {
        let op = self.gate.begin_replacement(expected)?;
        self.staged = Some((op, policy));
        Ok(op)
    }
    pub fn publish(&mut self, op: Replacement) -> Result<u64, Error> {
        let (active, policy) = self.staged.ok_or(Error::Stale)?;
        if active != op {
            return Err(Error::Stale);
        }
        let generation = self.gate.commit_replacement(op)?;
        self.policy = policy;
        self.staged = None;
        Ok(generation)
    }
    pub fn abort(&mut self, op: Replacement) -> Result<(), Error> {
        self.gate.abort_replacement(op)?;
        self.staged = None;
        Ok(())
    }
    pub fn stop(&mut self) {
        self.gate.fence();
        self.staged = None;
    }
    pub fn begin_data(&mut self) -> Result<Invocation, Error> {
        self.gate.admit(Kind::Data)
    }
    pub fn cancel_data(&mut self, t: Invocation) -> Result<(), Error> {
        self.gate.cancel(t)
    }
    pub fn dispatch(&mut self, t: Invocation) -> Result<Turn, Error> {
        self.gate.begin(t)
    }
    pub fn returned(&mut self, turn: Turn) -> Result<(), Error> {
        self.gate.finish_turn(turn)
    }
    pub fn cleanup(&mut self, t: Invocation) -> Result<Turn, Error> {
        self.gate.begin_cleanup(t)
    }
    pub fn retired(&mut self, turn: Turn, proven: bool) -> Result<(), Error> {
        self.gate.finish_cleanup(turn, proven)
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;
    use FailurePolicy::*;
    #[test]
    fn child_runs_across_policy_cutover_and_notices_survive() {
        let mut s = SupervisorActor::<2, 1, 1>::new(1, 1, Mode::Concurrent, [1], Escalate).unwrap();
        let t = s.begin_data().unwrap();
        let turn = s.dispatch(t).unwrap();
        let op = s.stage(1, RestartWithinBudget).unwrap();
        let (send, recv) = std::sync::mpsc::channel();
        let (resume, wait) = std::sync::mpsc::channel();
        let child = std::thread::spawn(move || {
            send.send((1, std::thread::current().id())).unwrap();
            wait.recv().unwrap();
            send.send((2, std::thread::current().id())).unwrap();
        });
        let (id, thread) = recv.recv().unwrap();
        s.record_failure(id, 0).unwrap();
        assert_eq!(s.decide(), Err(Error::Fenced));
        assert_eq!(s.record_failure(2, 0), Err(Error::Capacity));
        assert_eq!(s.publish(op), Err(Error::WrongPhase));
        s.returned(turn).unwrap();
        let cleanup = s.cleanup(t).unwrap();
        assert_eq!(s.publish(op), Err(Error::WrongPhase));
        s.retired(cleanup, true).unwrap();
        assert_eq!(s.publish(op), Ok(2));
        assert_eq!(s.publish(op), Err(Error::Stale));
        assert_eq!(s.record_failure(1, 0), Err(Error::Stale));
        assert_eq!(
            s.decide().unwrap(),
            Some(Decision {
                notice: 1,
                child: 0,
                restart: true,
                generation: 2
            })
        );
        resume.send(()).unwrap();
        assert_eq!(recv.recv().unwrap(), (2, thread));
        child.join().unwrap();
        let op = s.stage(2, RestartWithinBudget).unwrap();
        s.record_failure(2, 0).unwrap();
        s.publish(op).unwrap();
        assert!(!s.decide().unwrap().unwrap().restart);
        assert_eq!(s.decide(), Ok(None));
    }
    #[test]
    fn abort_keeps_old_policy_and_stop_wins() {
        let mut s = SupervisorActor::<1, 1, 2>::new(1, 1, Mode::Serial, [1], Escalate).unwrap();
        let op = s.stage(1, RestartWithinBudget).unwrap();
        assert_eq!(s.record_failure(2, 0), Err(Error::Stale));
        s.record_failure(1, 0).unwrap();
        s.abort(op).unwrap();
        assert_eq!(
            s.decide().unwrap(),
            Some(Decision {
                notice: 1,
                child: 0,
                restart: false,
                generation: 1
            })
        );
        let next = s.stage(1, RestartWithinBudget).unwrap();
        assert_eq!(s.abort(op), Err(Error::Stale));
        s.stop();
        assert!(s.publish(next).is_err());
        assert!(s.abort(next).is_err());
        assert_eq!(s.begin_data(), Err(Error::Fenced));
    }
}
