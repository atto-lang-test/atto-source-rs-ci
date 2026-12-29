//! Local process qualification. Only the trusted supervisor runs these
//! commands. The command line is a test driver, not a capability boundary.
use super::*;
use durable_inbox::{local::Recovery, Inbox, Offer};
use lifecycle::{Authority, Change};
use std::io::ErrorKind::InvalidData;
type Q = Inbox<i64, i64, 8>;

fn empty() -> Q {
    Q::restore(0, vec![], vec![]).unwrap()
}

struct Record {
    owner: Authority,
    count: i64,
    inbox: Q,
}
impl Record {
    fn schema() -> ActorStateSchema {
        let mut names = [
            "actor",
            "supervisor",
            "revision",
            "asleep",
            "op",
            "count",
            "committed",
            "pending",
        ]
        .map(String::from)
        .to_vec();
        for i in 0..8 {
            names.extend([
                format!("payload{i}"),
                format!("input{i}"),
                format!("reply{i}"),
            ]);
        }
        scalar_schema("LifecycleCounterV1", names)
    }
    fn encode(&self, op: i64) -> io::Result<Vec<u8>> {
        let a = self.owner;
        let mut fields = vec![
            a.actor() as i64,
            a.supervisor() as i64,
            a.revision() as i64,
            i64::from(a.asleep()),
            op,
            self.count,
            self.inbox.committed() as i64,
            self.inbox.pending().len() as i64,
        ];
        for i in 0..8 {
            let (m, r) = self.inbox.history().get(i).copied().unwrap_or_default();
            fields.extend([
                self.inbox.pending().get(i).copied().unwrap_or_default(),
                m,
                r,
            ]);
        }
        Self::schema()
            .encode(&fields.into_iter().map(Int).collect::<Vec<_>>())
            .map_err(|_| InvalidData.into())
    }
    fn load(g: &Recovery, id: u64, op: i64) -> io::Result<Self> {
        let words = Self::schema()
            .decode(g.bytes())
            .map_err(|_| InvalidData)?
            .into_iter()
            .map(|v| {
                if let Int(i) = v {
                    Ok(i)
                } else {
                    Err(InvalidData)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let [actor, supervisor, revision, asleep, operation, count, seq, n, rest @ ..] =
            words.as_slice()
        else {
            return Err(InvalidData.into());
        };
        if *actor as u64 != id
            || *revision as u64 != g.sequence()
            || *operation != op
            || !matches!(asleep, 0 | 1)
            || !(0..=8).contains(n)
            || *seq as u64 >= g.sequence()
            || rest.len() != 24
        {
            return Err(InvalidData.into());
        }
        let owner = Authority::restore(id, *supervisor as u64, g.sequence(), *asleep == 1)
            .map_err(|_| InvalidData)?;
        let mut pending = vec![];
        let mut history = vec![];
        for (i, entry) in rest.chunks_exact(3).enumerate() {
            if i < *n as usize {
                pending.push(entry[0])
            }
            if (i as u64) < *seq as u64 {
                history.push((entry[1], entry[2]))
            }
        }
        if history.last().is_some_and(|v| v.1 != *count) {
            return Err(InvalidData.into());
        }
        let inbox = Q::restore(*seq as u64, pending, history).map_err(|_| InvalidData)?;
        let r = Self {
            owner,
            count: *count,
            inbox,
        };
        if r.encode(op)? != g.bytes() {
            return Err(InvalidData.into());
        }
        Ok(r)
    }
    fn publish(&self, path: &Path, op: i64) -> io::Result<()> {
        let rev = self.owner.revision();
        checkpoint::persist_local(
            path,
            checkpoint::Key {
                actor: self.owner.actor(),
                incarnation: rev,
                version: rev,
            },
            &self.encode(op)?,
        )
    }
}

fn number(s: &str) -> io::Result<u64> {
    s.parse().map_err(|_| InvalidData.into())
}
pub(super) fn run(root: &Path, op: i64, args: &[String]) -> io::Result<()> {
    let [actor, supervisor, rev, action, rest @ ..] = args else {
        return Err(InvalidData.into());
    };
    let (id, who, expected) = (number(actor)?, number(supervisor)?, number(rev)?);
    let dir = root.join(id.to_string());
    let guard = Recovery::open(&dir, id, 4096)?;
    if guard.sequence() != expected {
        return Err(InvalidData.into());
    }
    if action == "create" && expected == 0 && rest.is_empty() {
        let owner = Authority::restore(id, who, 1, false).map_err(|_| InvalidData)?;
        return Record {
            owner,
            count: 0,
            inbox: empty(),
        }
        .publish(&dir, op);
    }
    let mut r = Record::load(&guard, id, op)?;
    r.owner.check(who, expected).map_err(|_| InvalidData)?;
    if action == "fork" {
        let [child, to] = rest else {
            return Err(InvalidData.into());
        };
        let owner = r
            .owner
            .child(who, expected, number(child)?, number(to)?)
            .map_err(|_| InvalidData)?;
        let target = root.join(owner.actor().to_string());
        let child_guard = Recovery::open(&target, owner.actor(), 4096)?;
        if child_guard.sequence() != 0 {
            return Err(InvalidData.into());
        }
        return Record {
            owner,
            count: r.count,
            inbox: empty(),
        }
        .publish(&target, op);
    }
    if action == "inspect" && rest.is_empty() {
        println!(
            "{} {} {} {}",
            r.count,
            r.inbox.committed(),
            r.inbox.pending().len(),
            r.owner.asleep()
        );
        return Ok(());
    }
    let change = match (action.as_str(), rest) {
        ("hibernate", []) => Change::Hibernate,
        ("handoff", [to]) => Change::Handoff(number(to)?),
        ("turn", _) => Change::Turn,
        _ => return Err(InvalidData.into()),
    };
    r.owner = r
        .owner
        .stage(who, expected, change)
        .map_err(|_| InvalidData)?;
    // Between turns the journal guard is the sole activation lease. No frame
    // can be live while this process owns the guard.
    if change != Change::Turn {
        return r.publish(&dir, op);
    }
    let d = FrameDispatcher::<Frame, 1>::new(id, r.owner.revision(), Mode::Concurrent, 1, 0)
        .map_err(|_| InvalidData)?;
    for pair in rest {
        let (seq, value) = pair.split_once(':').ok_or(InvalidData)?;
        if !matches!(
            r.inbox
                .offer(number(seq)?, value.parse().map_err(|_| InvalidData)?),
            Ok(Offer::Staged | Offer::Pending)
        ) {
            return Err(InvalidData.into());
        }
    }
    let (seq, &mail) = r.inbox.front().ok_or(InvalidData)?;
    let t = d
        .submit(
            Kind::Data,
            Frame {
                mail,
                value: r.count,
            },
        )
        .unwrap();
    let outcome = d
        .dispatch(t, |f| {
            let (status, value) = step(0, f.value, f.mail);
            if status != 1 {
                return false;
            }
            r.count = value;
            f.value = value;
            true
        })
        .unwrap();
    let Outcome::Suspended(wait) = outcome else {
        d.retire(t).unwrap();
        return Err(InvalidData.into());
    };
    r.inbox.settle(seq, r.count).map_err(|_| InvalidData)?;
    let (queue, worker) = checkpoint::queue(1)?;
    let handle =
        std::thread::spawn(move || worker.run(|k, b| checkpoint::persist_local(&dir, k, b)));
    let result = drive(d.checkpoint(&queue, Some(wait), || {
        Ok((r.owner.revision(), r.encode(op)?))
    }));
    drop(queue);
    handle.join().unwrap();
    if result.is_err() {
        d.stop();
        d.retire(t).unwrap();
        return Err(io::Error::other("unconfirmed checkpoint"));
    }
    d.wake(wait).unwrap();
    d.dispatch(t, |f| {
        let (status, value) = step(1, f.value, f.mail);
        assert_eq!((status, value), (0, r.count));
        println!("{value}");
        false
    })
    .unwrap();
    d.retire(t).unwrap();
    Ok(())
}

// Each invocation runs under the test supervisor. The directories are
// pre-provisioned by this test, never shared with non-cooperating writers.
pub(super) fn fleet(root: &Path, op: i64, phase: &str) -> io::Result<()> {
    const N: usize = 1000;
    let first = match phase {
        "start" => true,
        "resume" => false,
        _ => return Err(InvalidData.into()),
    };
    let supervisor = if first { 5 } else { 6 };
    let mut active = Vec::with_capacity(N);
    for i in 1..=N as u64 {
        let path = root.join(i.to_string());
        if first {
            std::fs::create_dir(&path)?;
            let initial = Recovery::open(&path, i, 4096)?;
            assert_eq!(initial.sequence(), 0);
            let mut r = Record {
                owner: Authority::restore(i, 5, 1, false).unwrap(),
                count: 0,
                inbox: empty(),
            };
            assert_eq!(r.inbox.offer(1, i as i64), Ok(Offer::Staged));
            assert_eq!(r.inbox.offer(2, 1), Ok(Offer::Staged));
            r.publish(&path, op)?;
        }
        let lease = Recovery::open(&path, i, 4096)?;
        let mut r = Record::load(&lease, i, op)?;
        if first {
            assert_eq!(r.owner, Authority::restore(i, 5, 1, false).unwrap());
        } else {
            assert_eq!(r.owner, Authority::restore(i, 6, 4, true).unwrap());
            assert!(r.owner.check(5, 4).is_err());
            let child = i + N as u64;
            let child_guard = Recovery::open(&root.join(child.to_string()), child, 4096)?;
            let copy = Record::load(&child_guard, child, op)?;
            assert_eq!(copy.owner, Authority::restore(child, 7, 1, true).unwrap());
            assert_eq!(copy.count, i as i64 * op);
            assert_eq!(copy.inbox, empty());
        };
        r.owner = r
            .owner
            .stage(supervisor, lease.sequence(), Change::Turn)
            .unwrap();
        let (seq, &mail) = r.inbox.front().unwrap();
        let d = FrameDispatcher::<Frame, 1>::new(i, r.owner.revision(), Mode::Concurrent, 1, 0)
            .unwrap();
        let t = d
            .submit(
                Kind::Data,
                Frame {
                    mail,
                    value: r.count,
                },
            )
            .unwrap();
        let Outcome::Suspended(wait) = d
            .dispatch(t, |f| {
                let (status, value) = step(0, f.value, f.mail);
                assert_eq!(status, 1);
                r.count = value;
                f.value = value;
                true
            })
            .unwrap()
        else {
            panic!("turn did not suspend")
        };
        assert_eq!(r.count, (i as i64 + i64::from(!first)) * op);
        r.inbox.settle(seq, r.count).unwrap();
        active.push((lease, d, t, wait, r));
    }

    // One bounded storage queue. Poll all callers once before waiting for
    // receipts. The test coordinator drives wakes outside actor dispatch.
    let (q, worker) = checkpoint::queue(N)?;
    let base = root.to_owned();
    let thread = std::thread::spawn(move || {
        worker.run(|key, data| {
            checkpoint::persist_local(&base.join(key.actor.to_string()), key, data)
        })
    });
    struct Ready(usize, mpsc::Sender<usize>);
    impl Wake for Ready {
        fn wake(self: Arc<Self>) {
            let _ = self.1.send(self.0);
        }
    }
    let (tx, rx) = mpsc::channel();
    let mut tasks = Vec::with_capacity(N);
    for (index, (_, d, _, wait, r)) in active.iter().enumerate() {
        let w = Arc::new(Ready(index, tx.clone())).into();
        let mut f =
            Box::pin(d.checkpoint(&q, Some(*wait), || Ok((r.owner.revision(), r.encode(op)?))));
        match f.as_mut().poll(&mut Context::from_waker(&w)) {
            Poll::Ready(result) => {
                result.unwrap();
                tasks.push(None);
            }
            Poll::Pending => tasks.push(Some((w, f))),
        }
    }
    let mut pending = tasks.iter().flatten().count();
    while pending > 0 {
        let i = rx.recv_timeout(Duration::from_secs(30)).unwrap();
        if let Some((w, f)) = &mut tasks[i] {
            if let Poll::Ready(result) = f.as_mut().poll(&mut Context::from_waker(w)) {
                result.unwrap();
                tasks[i] = None;
                pending -= 1;
            }
        }
    }
    drop(tasks);
    drop(q);
    thread.join().unwrap();
    for (_lease, d, t, w, mut r) in active {
        d.wake(w).unwrap();
        d.dispatch(t, |f| {
            assert_eq!(step(1, f.value, f.mail), (0, r.count));
            false
        })
        .unwrap();
        d.retire(t).unwrap();
        let i = r.owner.actor();
        if first {
            let child = i + N as u64;
            let dest = root.join(child.to_string());
            std::fs::create_dir(&dest)?;
            let _child_guard = Recovery::open(&dest, child, 4096)?;
            let fork = Record {
                owner: r.owner.child(5, 2, child, 7).unwrap(),
                count: r.count,
                inbox: empty(),
            };
            fork.publish(&dest, op)?;
            drive(d.snapshot_window(None))
                .unwrap()
                .seal_source()
                .unwrap();
            assert!(d.checkpoint_ready());
            drop(d);
            let path = root.join(i.to_string());
            r.owner = r.owner.stage(5, 2, Change::Hibernate).unwrap();
            r.publish(&path, op)?;
            r.owner = r.owner.stage(5, 3, Change::Handoff(6)).unwrap();
            r.publish(&path, op)?;
        } else {
            assert_eq!(r.inbox.committed(), 2);
            assert!(r.inbox.pending().is_empty());
            assert!(!r.owner.asleep());
        }
    }
    println!("PASS {N} durable actors {phase}");
    Ok(())
}
