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

/// A gate belongs to one authenticated local incarnation. The external owner
/// must enforce unique durable incarnation authority across processes/restore.
pub struct Admission<const N: usize> {
    gate: u64, actor: u64, incarnation: u64, mode: Mode,
    data_limit: usize, method_limit: usize, next: u64, fenced: bool,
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
            next: 0, fenced: false, slots: [None; N] })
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
        if self.fenced { return Err(Error::Fenced); }
        let limit = match kind { Kind::Data => self.data_limit, Kind::Method => self.method_limit };
        if self.live(kind) >= limit { return Err(Error::Capacity); }
        let slot = self.slots.iter().position(Option::is_none).ok_or(Error::Capacity)?;
        let t = Invocation { gate: self.gate, actor: self.actor, incarnation: self.incarnation,
            id: self.issue()?, slot };
        self.set(t, Entry { ticket: t, kind, phase: Phase::Ready, cancelled: false });
        Ok(t)
    }
    // D4 counts physical execution across lanes, including the unwind
    // between wait publication and return. Suspended frames retain only quota.
    fn check_carrier(&self) -> Result<(), Error> {
        if self.mode == Mode::Serial && self.slots.iter().flatten().any(|e|
            matches!(e.phase, Phase::Running(_) | Phase::Parking(..) | Phase::Cleaning(_))) {
            return Err(Error::Capacity);
        }
        Ok(())
    }
    /// Caller separately acquires a physical worker and any required state loans.
    pub fn begin(&mut self, t: Invocation) -> Result<Turn, Error> {
        let mut e = self.entry(t)?;
        if e.phase != Phase::Ready { return Err(Error::WrongPhase); }
        self.check_carrier()?;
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
        if e.phase != Phase::CleanupReady { return Err(Error::WrongPhase); }
        self.check_carrier()?;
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
    /// Fence new work; existing invocations may drain. STOP must separately cancel
    /// live work and revoke external ingress. This is not a durable fence.
    pub fn fence(&mut self) { self.fenced = true; }
    /// Necessary, never sufficient, condition for quiescent durable checkpoint.
    pub fn checkpoint_ready(&self) -> bool {
        self.fenced && self.slots.iter().all(Option::is_none)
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
        assert_eq!(g.begin(m), Err(Error::Capacity));
        g.wake(w).unwrap(); // early signal cannot enter before physical return
        assert_eq!(g.wake(w), Err(Error::WrongPhase));
        assert_eq!(g.begin(t), Err(Error::WrongPhase));
        g.confirm_park_returned(turn).unwrap();
        let mt = g.begin(m).unwrap();
        assert_eq!(g.begin(t), Err(Error::Capacity));
        g.finish_turn(mt).unwrap();
        let cleanup = g.begin_cleanup(m).unwrap();
        assert_eq!(g.begin(t), Err(Error::Capacity));
        g.finish_cleanup(cleanup, true).unwrap();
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
}


/// Host adapter for an externally scheduled, bounded set of owned frames.
/// The caller supplies workers, ingress authentication and state-loan arbitration.
/// A callback executes outside the ledger lock. A panic retains the outstanding
/// turn and prevents reuse or checkpoint, requiring supervisor intervention.
pub struct FrameDispatcher<F, const N: usize> {
    state: std::sync::Mutex<FrameState<F, N>>,
}
struct FrameState<F, const N: usize> {
    gate: Admission<N>,
    frames: [Option<F>; N],
}
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Suspended(Wait),
    CleanupReady,
}
impl<F, const N: usize> FrameDispatcher<F, N> {
    pub fn new(actor: u64, incarnation: u64, mode: Mode, data: usize, methods: usize)
        -> Result<Self, Error> {
        Ok(Self { state: std::sync::Mutex::new(FrameState {
            gate: Admission::new(actor, incarnation, mode, data, methods)?,
            frames: std::array::from_fn(|_| None),
        }) })
    }
    /// On backpressure the caller retains ownership of the original frame.
    pub fn submit(&self, kind: Kind, frame: F) -> Result<Invocation, (Error, F)> {
        let mut s = self.state.lock().expect("frame ledger poisoned");
        match s.gate.admit(kind) {
            Err(e) => Err((e, frame)),
            Ok(t) => {
                s.frames[t.slot] = Some(frame);
                Ok(t)
            }
        }
    }
    /// Return true to park. Publish the returned wait to a producer only
    /// after this function returns. Producer registration must observe readiness
    /// that predates registration (e.g. a settled future).
    pub fn dispatch(&self, t: Invocation, run: impl FnOnce(&mut F) -> bool)
        -> Result<Outcome, Error> {
        let (turn, mut frame) = {
            let mut s = self.state.lock().expect("frame ledger poisoned");
            let turn = s.gate.begin(t)?;
            (turn, s.frames[t.slot].take().expect("admitted frame"))
        };
        let park = run(&mut frame);
        let mut s = self.state.lock().expect("frame ledger poisoned");
        s.frames[t.slot] = Some(frame);
        if park && !s.gate.entry(t)?.cancelled {
            let wait = match s.gate.prepare_wait(turn) {
                Ok(wait) => wait,
                Err(error) => {
                    s.gate.finish_turn(turn)?;
                    return Err(error);
                }
            };
            s.gate.confirm_park_returned(turn)?;
            Ok(Outcome::Suspended(wait))
        } else {
            s.gate.finish_turn(turn)?;
            Ok(Outcome::CleanupReady)
        }
    }
    pub fn wake(&self, wait: Wait) -> Result<(), Error> {
        self.state.lock().expect("frame ledger poisoned").gate.wake(wait)
    }
    pub fn cancel(&self, t: Invocation) -> Result<(), Error> {
        self.state.lock().expect("frame ledger poisoned").gate.cancel(t)
    }
    /// Retire only after the owned frame's synchronous destructor returns.
    /// External resources require separate authenticated retirement barriers.
    pub fn retire(&self, t: Invocation) -> Result<(), Error> {
        let (cleanup, frame) = {
            let mut s = self.state.lock().expect("frame ledger poisoned");
            let cleanup = s.gate.begin_cleanup(t)?;
            (cleanup, s.frames[t.slot].take().expect("cleanup frame"))
        };
        drop(frame);
        self.state.lock().expect("frame ledger poisoned").gate.finish_cleanup(cleanup, true)
    }
    pub fn fence(&self) {
        self.state.lock().expect("frame ledger poisoned").gate.fence();
    }
    pub fn checkpoint_ready(&self) -> bool {
        self.state.lock().expect("frame ledger poisoned").gate.checkpoint_ready()
    }
}

#[cfg(test)]
mod dispatch_tests {
    use super::*;
    use std::sync::{mpsc, Barrier};
    use std::time::Duration;
    #[test]
    fn real_workers_overlap_with_distinct_frames() {
        let d = FrameDispatcher::<u32, 2>::new(1, 1, Mode::Concurrent, 2, 0).unwrap();
        let a = d.submit(Kind::Data, 11).unwrap();
        let b = d.submit(Kind::Data, 22).unwrap();
        let (tx1, rx1) = mpsc::channel();
        let (tx2, rx2) = mpsc::channel();
        std::thread::scope(|scope| {
            let d = &d;
            for (ticket, expected, tx, rx) in [(a,11,tx1,rx2),(b,22,tx2,rx1)] {
                scope.spawn(move || {
                    let result = d.dispatch(ticket, |frame| {
                        assert_eq!(*frame, expected);
                        tx.send(()).unwrap();
                        rx.recv_timeout(Duration::from_secs(5)).unwrap();
                        false
                    });
                    assert_eq!(result, Ok(Outcome::CleanupReady));
                    d.retire(ticket).unwrap();
                });
            }
        });
        d.fence();
        assert!(d.checkpoint_ready());
    }
    #[test]
    fn parked_serial_frame_survives_method_and_stale_wake() {
        let d = FrameDispatcher::<u32, 2>::new(1, 1, Mode::Serial, 1, 1).unwrap();
        let a = d.submit(Kind::Data, 40).unwrap();
        let Outcome::Suspended(first) = d.dispatch(a, |f| { *f += 1; true }).unwrap()
            else { panic!() };
        assert_eq!(d.submit(Kind::Data, 99), Err((Error::Capacity, 99)));
        let m = d.submit(Kind::Method, 10).unwrap();
        d.dispatch(m, |f| { assert_eq!(*f, 10); false }).unwrap();
        d.retire(m).unwrap();
        d.wake(first).unwrap();
        let Outcome::Suspended(second) = d.dispatch(a, |f| { *f += 1; true }).unwrap()
            else { panic!() };
        assert_eq!(d.wake(first), Err(Error::WrongPhase));
        d.wake(second).unwrap();
        d.dispatch(a, |f| { assert_eq!(*f, 42); false }).unwrap();
        d.retire(a).unwrap();
        assert_eq!(d.retire(a), Err(Error::Stale));
    }
    #[test]
    fn cancellation_racing_worker_and_destructor_holds_capacity() {
        #[derive(Debug)]
        struct Frame<'a>(&'a Barrier);
        impl Drop for Frame<'_> {
            fn drop(&mut self) { self.0.wait(); self.0.wait(); }
        }
        let sync = Barrier::new(2);
        let d = FrameDispatcher::<Frame, 1>::new(1, 1, Mode::Serial, 1, 0).unwrap();
        let a = d.submit(Kind::Data, Frame(&sync)).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                assert_eq!(d.dispatch(a, |_| { sync.wait(); sync.wait(); true }),
                    Ok(Outcome::CleanupReady));
                d.retire(a).unwrap();
            });
            sync.wait();
            d.cancel(a).unwrap();
            d.fence();
            assert_eq!(d.retire(a), Err(Error::WrongPhase));
            assert!(!d.checkpoint_ready());
            sync.wait();
            sync.wait();
            assert!(!d.checkpoint_ready());
            assert_eq!(d.retire(a), Err(Error::WrongPhase));
            sync.wait();
        });
        assert!(d.checkpoint_ready());
    }
}

