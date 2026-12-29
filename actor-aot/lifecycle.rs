//! One trusted host supervisor with one bounded integer mailbox.
#[path = "../src/actor_placement.rs"]
pub mod actor_placement;
#[path = "../src/actor_slab_heap.rs"]
pub mod actor_slab_heap;
#[path = "../src/actor_slab_temporal_heap.rs"]
pub mod actor_slab_temporal_heap;
#[path = "../src/receive_admission_v1.rs"]
pub mod receive_admission_v1;
use actor_placement::{Actor, Broker, Dispatch, Grant, Placement, Trust};
use actor_slab_heap::{Config, ScopedHandle32};
use actor_slab_temporal_heap::Mode as Loan;
use receive_admission_v1::{Invocation, Kind, Mode};
use std::io::Write;
include!(env!("ATTO_ENTRY"));
#[cfg(native_object)]
unsafe extern "C" {
    fn oreslang_scalar_entry(payload: i64) -> i64;
}
fn receive(payload: i64) -> i64 {
    #[cfg(native_object)]
    {
        // SAFETY: only link the trusted one-i64 receive object produced for this plan.
        let reply = unsafe { oreslang_scalar_entry(payload) };
        assert_eq!(Some(reply), payload.checked_add(DELTA));
        reply
    }
    #[cfg(not(native_object))]
    {
        payload.checked_add(DELTA).expect("validated addition")
    }
}
const CAP: usize = 1 << 20;
struct Worker {
    actor: Actor,
    grant: Grant,
    mail: ScopedHandle32,
    pending: Option<Invocation>,
}
struct Supervisor {
    broker: Broker,
    child: Option<Worker>,
}
impl Supervisor {
    fn spawn(&mut self) {
        self.spawn_direct(Dispatch::Shared);
    }
    fn spawn_direct(&mut self, dispatch: Dispatch) {
        assert!(self.child.is_none());
        let mut cfg = Config::new(65536, 65536);
        cfg.commit_granule = 4096;
        cfg.handle_capacity = 2;
        cfg.handle_generation_bits = 2;
        let a = self
            .broker
            .spawn(Trust::Trusted, Placement::Direct(dispatch), cfg, 2, 2, CAP)
            .unwrap();
        let mode = if SERIAL {
            Mode::Serial
        } else {
            Mode::Concurrent
        };
        let grant = self
            .broker
            .attach(a, mode, if SERIAL { 1 } else { 2 }, 0)
            .unwrap();
        let mail = self.broker.allocate(a, 8).unwrap();
        self.child = Some(Worker {
            actor: a,
            grant,
            mail,
            pending: None,
        });
        eprintln!("ready {mode:?}");
    }
    fn send(&mut self, value: i64) {
        let w = self.child.as_mut().unwrap();
        assert!(w.pending.is_none());
        self.broker
            .with_loan(w.actor, &w.mail, Loan::Write, |mut cell| {
                for (i, b) in value.to_le_bytes().iter().enumerate() {
                    cell.write(i, *b).unwrap()
                }
            })
            .unwrap();
        w.pending = Some(self.broker.enqueue(w.grant, Kind::Data).unwrap());
        eprintln!("sent");
    }
    fn dispatch(&mut self) -> i64 {
        let w = self.child.as_mut().unwrap();
        let id = w.pending.take().unwrap();
        let turn = self.broker.begin(w.grant, id).unwrap();
        let value = self
            .broker
            .with_loan(w.actor, &w.mail, Loan::Read, |cell| {
                i64::from_le_bytes(std::array::from_fn(|i| cell.read(i).unwrap()))
            })
            .unwrap();
        let reply = receive(value);
        self.broker.returned(w.grant, turn).unwrap();
        let cleanup = self.broker.cleanup(w.grant, id).unwrap();
        self.broker.destroy(w.actor, &w.mail).unwrap();
        self.broker.cleaned(w.grant, id, cleanup, true).unwrap();
        reply
    }
    fn stop(&mut self) {
        let w = self.child.take().unwrap();
        self.broker.retire(w.actor).unwrap();
        assert!(self.broker.enqueue(w.grant, Kind::Data).is_err());
        eprintln!("done");
    }
}
fn main() {
    let mut workers = Supervisor {
        broker: Broker::new(CAP),
        child: None,
    };
    workers.spawn();
    workers.send(INPUT);
    let output = workers.dispatch();
    print!("{output}");
    std::io::stdout().flush().unwrap();
    eprintln!("output");
    workers.stop();
}

#[test]
fn suspended_cancel_fences_wake_and_preserves_other_child() {
    use actor_slab_temporal_heap::Error;
    let mut host = Supervisor {
        broker: Broker::new(2 * CAP),
        child: None,
    };
    host.spawn();
    host.send(INPUT);
    let old = host.child.take().unwrap();
    let id = old.pending.unwrap();
    let t = host.broker.begin(old.grant, id).unwrap();
    let w = host.broker.park(old.grant, t).unwrap();
    host.broker.returned_parked(old.grant, t).unwrap();
    assert_eq!(host.broker.retire(old.actor), Err(Error::Draining));
    assert!(host.broker.wake(old.grant, w).is_err());
    host.spawn();
    host.send(INPUT);
    let next = host.child.as_ref().unwrap();
    assert_ne!(old.actor, next.actor);
    assert!(
        host.broker
            .with_loan(next.actor, &old.mail, Loan::Read, |_| ())
            .is_err()
    );
    let clean = host.broker.cleanup(old.grant, id).unwrap();
    host.broker.cleaned(old.grant, id, clean, true).unwrap();
    host.broker.retire(old.actor).unwrap();
    assert!(host.broker.wake(old.grant, w).is_err());
    assert_eq!(host.dispatch(), INPUT + DELTA);
    host.stop();
}

#[test]
fn direct_mail_survives_tenant_revocation() {
    use actor_slab_temporal_heap::Error;
    for dispatch in [Dispatch::Shared, Dispatch::Isolated] {
        let mut host = Supervisor {
            broker: Broker::new(3 * CAP),
            child: None,
        };
        host.spawn_direct(dispatch);
        host.send(INPUT);
        let direct = host.child.as_ref().unwrap();
        assert_eq!(
            host.broker.placement(direct.actor).unwrap(),
            Placement::Direct(dispatch)
        );
        let tenant = host.broker.tenant(2 * CAP).unwrap();
        let hosted = Placement::Hosted(tenant);
        let spawn = |broker: &mut Broker, trust, placement| {
            let mut cfg = Config::new(65536, 65536);
            cfg.commit_granule = 4096;
            cfg.handle_capacity = 2;
            cfg.handle_generation_bits = 2;
            broker.spawn(trust, placement, cfg, 2, 2, CAP)
        };
        for place in [Placement::Direct(dispatch), hosted] {
            assert_eq!(
                spawn(&mut host.broker, Trust::Untrusted, place),
                Err(Error::Authority)
            );
        }
        let a = spawn(&mut host.broker, Trust::Trusted, hosted).unwrap();
        let b = spawn(&mut host.broker, Trust::Trusted, hosted).unwrap();
        let first = host.broker.allocate(a, 8).unwrap();
        let second = host.broker.allocate(b, 8).unwrap();
        assert_eq!(first.word(), second.word());
        assert!(
            host.broker
                .with_loan(b, &first, Loan::Read, |_| ())
                .is_err()
        );
        assert!(
            host.broker
                .with_loan(a, &direct.mail, Loan::Write, |_| ())
                .is_err()
        );
        host.broker.revoke(tenant).unwrap();
        for actor in [a, b] {
            assert!(host.broker.allocate(actor, 8).is_err());
        }
        assert_eq!(
            spawn(&mut host.broker, Trust::Trusted, hosted),
            Err(Error::Authority)
        );
        assert_eq!(host.dispatch(), INPUT + DELTA);
        host.stop();
    }
}
