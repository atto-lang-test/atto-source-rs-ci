//! Trusted v3 ABI test host. Timers are advanced deterministically.
#[allow(dead_code)]
#[path = "../../src/receive_admission_v1.rs"]
mod admission;
use admission::{Error, FrameDispatcher, Kind, Mode, Outcome, StateAccess};
use std::sync::Mutex;

extern "C" {
    fn atto_counter_serial_v3() -> i64;
    fn atto_counter_initial_v3() -> i64;
    fn atto_counter_write_pc_v3() -> i64;
    fn atto_counter_step_v3(pc: i64, payload: i64, total: i64, out: *mut i64) -> i64;
}

fn step(pc: i64, payload: i64, total: i64) -> (i64, i64) {
    let mut out = -123;
    // Only compiler-created v3 objects are linked. The pointer is valid
    // for one call and is never part of the parked frame.
    let result = unsafe { atto_counter_step_v3(pc, payload, total, &mut out) };
    (result, out)
}

const N: usize = 1000;
#[derive(Debug)]
struct Frame {
    pc: i64,
    payload: i64,
}

fn main() {
    let (mode, initial, write_pc) = unsafe {
        (atto_counter_serial_v3(), atto_counter_initial_v3(), atto_counter_write_pc_v3())
    };
    assert_eq!((initial, write_pc), (0, 2));
    assert_eq!(mode.to_string(), std::env::args().nth(1).unwrap());
    assert_eq!(step(-1, 1, 0), (-1, -123));
    assert_eq!(step(3, 1, 0), (-1, -123));
    assert_eq!(step(2, 1, i64::MAX), (-2, -123));
    assert_eq!(step(2, -1, i64::MIN), (-2, -123));
    assert_eq!(step(0, 1, i64::MAX), (1, 3_000_000));
    let (mode, width) = match mode {
        0 => (Mode::Concurrent, N),
        1 => (Mode::Serial, 1),
        _ => panic!(),
    };
    let d = FrameDispatcher::<Frame, N>::with_limits(1, 1, mode, width, 0, 0, 1).unwrap();
    let state = Mutex::new(initial);
    let mut committed = 0;
    let mut cancelled = 0;
    let mut peak = 0;
    for base in (0..N).step_by(width) {
        let mut batch = Vec::new();
        for id in base..base + width {
            let f = Frame { pc: 0, payload: id as i64 + 1 };
            // Conservative upper bound. The actual state loan is shorter.
            let t = d.submit_with_access(Kind::Data, f, StateAccess::Groups { reads: 1, writes: 1 }).unwrap();
            let Outcome::Suspended(first) = d.dispatch(t, |f| {
                let (pc, delay) = step(f.pc, f.payload, 0);
                assert_eq!((pc, delay), (1, 3_000_000));
                f.pc = pc;
                true
            }).unwrap() else { panic!() };
            batch.push((id, t, first));
        }
        peak = peak.max(batch.len());
        assert!(state.try_lock().is_ok());
        assert!(matches!(d.submit(Kind::Data, Frame { pc: 0, payload: -1 }), Err((Error::Capacity, _))));
        for (id, t, first) in batch.into_iter().rev() {
            d.wake(first).unwrap();
            let Outcome::Suspended(second) = d.dispatch(t, |f| {
                let (pc, delay) = step(f.pc, f.payload, 0);
                assert_eq!((pc, delay), (write_pc, 1_000_000));
                f.pc = pc;
                true
            }).unwrap() else { panic!() };
            assert_eq!(d.wake(first), Err(Error::WrongPhase));
            if id % 7 == 0 {
                d.cancel(t).unwrap();
                assert_eq!(d.wake(second), Err(Error::WrongPhase));
                assert_eq!(d.dispatch(t, |_| panic!()), Err(Error::WrongPhase));
                cancelled += 1;
            } else {
                d.wake(second).unwrap();
                d.dispatch(t, |f| {
                    assert_eq!(f.pc, write_pc);
                    let mut current = state.try_lock().unwrap();
                    let (status, candidate) = step(f.pc, f.payload, *current);
                    assert_eq!(status, 0);
                    assert_eq!(candidate, *current + id as i64 + 1);
                    *current = candidate;
                    false
                }).unwrap();
                committed += 1;
            }
            d.retire(t).unwrap();
            assert_eq!(d.wake(second), Err(Error::Stale));
        }
    }
    d.fence();
    assert!(d.checkpoint_ready());
    let total = *state.lock().unwrap();
    assert_eq!(total, (0..N).filter(|i| i % 7 != 0).map(|i| i as i64 + 1).sum::<i64>());
    assert_eq!((committed, cancelled, peak), (857, 143, width));
    println!("PASS {mode:?} peak={peak} committed={committed} cancelled={cancelled} total={total}");
}
