//! Link with a trusted oresc one-message application object. This runtime
//! owns up to eight synchronous actors with one slot each.
//! The caller consumes its only output before observing physical termination.
#[allow(dead_code)]
#[path = "../src/receive_admission_v1.rs"]
mod admission;
use admission::{FrameDispatcher, Kind, Mode, Outcome};

// This example is linked directly with rustc, without Cargo dependencies.
// Per-call MSG_DONTWAIT | MSG_NOSIGNAL from the platform socket ABI. Do
// not toggle O_NONBLOCK on an inherited file description shared by aliases.
#[cfg(target_os = "linux")]
const SEND_FLAGS: i32 = 0x40 | 0x4000;
#[cfg(target_os = "macos")]
const SEND_FLAGS: i32 = 0x80 | 0x80000;
const F_GETFL: i32 = 3;
#[cfg(target_os = "linux")]
const O_NONBLOCK: i32 = 0x800;
#[cfg(target_os = "macos")]
const O_NONBLOCK: i32 = 0x4;
#[cfg(not(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
compile_error!("the one-message runtime needs a nonblocking socket ABI");

extern "C" {
    fn atto_receive_one_v1(mail: i64) -> i64;
    fn send(fd: i32, data: *const u8, len: usize, flags: i32) -> isize;
    fn fcntl(fd: i32, command: i32, ...) -> i32;
}

// The closed profile has no continuation for a pending output. Fail the
// turn on would-block, disconnect or an unsupported descriptor. Never
// replay a prefix or spin on a stalled peer. At most 20 bytes per record.
fn try_record(fd: i32, text: &str) -> Result<(), ()> {
    // A saturated Darwin AF_UNIX stream can still wait in sendto with
    // MSG_DONTWAIT alone. Require the host to own and maintain O_NONBLOCK.
    // SAFETY: F_GETFL takes no third argument and never mutates the fd.
    let flags = unsafe { fcntl(fd, F_GETFL) };
    if flags < 0 || flags & O_NONBLOCK == 0 {
        return Err(());
    }
    let mut bytes = text.as_bytes();
    while !bytes.is_empty() {
        // SAFETY: send only reads this live slice during the call.
        let n = unsafe { send(fd, bytes.as_ptr(), bytes.len(), SEND_FLAGS) };
        if n <= 0 {
            return Err(());
        }
        bytes = &bytes[n as usize..];
    }
    Ok(())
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
    let mut trace = std::env::var_os("ATTO_TRACE_ONE").is_some();
    let mut event = |record| {
        // Stop the trace on its first incomplete record. A slow diagnostic
        // consumer must never delay a child or corrupt subsequent records.
        if trace && try_record(2, record).is_err() {
            trace = false;
        }
    };
    let mut children = Vec::with_capacity(count as usize);
    for id in 1..=count {
        children.push(FrameDispatcher::<i64, 1>::new(id as u64, 1, mode, 1, 0).map_err(|_| ())?);
    }
    // One terminal receipt per child, reserved before publishing readiness.
    let mut tickets = Vec::with_capacity(children.len());
    for _ in &children {
        event(match mode {
            Mode::Concurrent => "ready Concurrent\n",
            Mode::Serial => "ready Serial\n",
        });
    }
    let mut value = input;
    for actor in &children {
        let ticket = actor.submit(Kind::Data, value).map_err(|_| ())?;
        event("sent\n");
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
    let result = try_record(1, &value.to_string());
    if result.is_ok() {
        event("output\n");
    }
    for (actor, ticket) in children.into_iter().zip(tickets) {
        actor.retire(ticket).map_err(|_| ())?;
        if !actor.checkpoint_ready() {
            return Err(());
        }
        event(if result.is_ok() { "done\n" } else { "failed\n" });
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
