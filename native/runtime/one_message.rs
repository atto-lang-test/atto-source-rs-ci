//! Link with a trusted oresc one-message application object. This runtime
//! owns up to eight synchronous actors with one slot each.
//! The caller consumes its only output before observing physical termination.
#[allow(dead_code)]
#[path = "../src/receive_admission_v1.rs"]
mod admission;
use admission::{FrameDispatcher, Kind, Mode, Outcome};
use std::io::Write;

extern "C" {
    fn atto_receive_one_v1(mail: i64) -> i64;
}

fn run(serial: i64, input: i64, count: i64) -> Result<(), ()> {
    let mode = match serial {
        0 => Mode::Concurrent,
        1 => Mode::Serial,
        _ => return Err(()),
    };
    if !(1..=8).contains(&count) {
        return Err(());
    }
    let trace = std::env::var_os("ATTO_TRACE_ONE").is_some();
    let mut children = Vec::with_capacity(count as usize);
    for id in 1..=count {
        children.push(FrameDispatcher::<i64, 1>::new(id as u64, 1, mode, 1, 0).map_err(|_| ())?);
    }
    // One terminal receipt per child, reserved before publishing readiness.
    let mut tickets = Vec::with_capacity(children.len());
    if trace {
        for _ in &children {
            let _ = writeln!(std::io::stderr(), "ready {mode:?}");
        }
    }
    let mut value = input;
    for actor in &children {
        let ticket = actor.submit(Kind::Data, value).map_err(|_| ())?;
        if trace {
            let _ = writeln!(std::io::stderr(), "sent");
        }
        let outcome = actor
            .dispatch(ticket, |frame| {
                // SAFETY: the trusted companion object exports this exact scalar ABI.
                value = unsafe { atto_receive_one_v1(*frame) };
                false
            })
            .map_err(|_| ())?;
        if outcome != Outcome::CleanupReady {
            return Err(());
        }
        actor.fence();
        tickets.push(ticket);
    }
    let result = {
        let mut out = std::io::stdout().lock();
        write!(out, "{value}")
            .and_then(|_| out.flush())
            .map_err(|_| ())
    };
    if trace && result.is_ok() {
        let _ = writeln!(std::io::stderr(), "output");
    }
    for (actor, ticket) in children.into_iter().zip(tickets) {
        actor.retire(ticket).map_err(|_| ())?;
        if !actor.checkpoint_ready() {
            return Err(());
        }
        if trace {
            let _ = writeln!(
                std::io::stderr(),
                "{}",
                if result.is_ok() { "done" } else { "failed" }
            );
        }
    }
    result
}

#[no_mangle]
// Static binding for the sole workers supervisor. There is one root call,
// one local edge and one terminal result per child. No actor reference escapes
// and no revocation or replacement can race this synchronous scope.
pub extern "C" fn atto_workers_run_one_v1(serial: i64, input: i64, count: i64) -> i32 {
    if run(serial, input, count).is_ok() {
        0
    } else {
        1
    }
}
