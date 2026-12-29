//! Trusted same-process host transport for independently allocated byte buffers.
//! A single pending slot, serialized by exclusive access. Each receiver incarnation
//! must own a fresh mailbox. No guest pointers, borrowed slices or tenant imports.
//! The payload charge covers queued bytes only. This is not a process quota.
use super::{ArenaError, ArenaHandle, FixedActorArena};
use std::sync::Arc;

/// The payload uses the global allocator and can outlive its source arena.
/// No Clone implementation. A successful take invalidates the original handle.
#[derive(Debug)]
pub struct Buffer {
    bytes: Box<[u8]>,
    #[cfg(test)]
    witness: Option<Witness>,
}
impl Buffer {
    pub fn new(bytes: Box<[u8]>) -> Self {
        Self {
            bytes,
            #[cfg(test)]
            witness: None,
        }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Closed,
    Full,
    Budget,
    Source(ArenaError),
    Destination(ArenaError),
    Stale,
}

/// Only the matching send may recover its unaccepted payload. Arc identity
/// remains unique while an old receipt exists, even across mailbox replacement.
#[derive(Debug)]
pub struct Receipt(Arc<()>);

pub struct Mailbox {
    limit: usize,
    closed: bool,
    pending: Option<(Arc<()>, Buffer)>,
}
impl Mailbox {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            closed: false,
            pending: None,
        }
    }
    pub fn queued_bytes(&self) -> usize {
        self.pending.as_ref().map_or(0, |(_, b)| b.bytes.len())
    }

    /// Every rejection leaves the source slot and generation untouched.
    pub fn send<const N: usize>(&mut self, from: &mut FixedActorArena<Buffer, N>, key: ArenaHandle) -> Result<Receipt, Error> {
        if self.closed {
            return Err(Error::Closed);
        }
        if self.pending.is_some() {
            return Err(Error::Full);
        }
        if from.get(key).map_err(Error::Source)?.bytes.len() > self.limit {
            return Err(Error::Budget);
        }
        let id = Arc::new(());
        let receipt = Receipt(id.clone());
        let buffer = from.take(key).map_err(Error::Source)?;
        self.pending = Some((id, buffer));
        Ok(receipt)
    }

    /// Called by the trusted receiver. Failed admission keeps the message queued.
    pub fn accept<const N: usize>(&mut self, into: &mut FixedActorArena<Buffer, N>) -> Result<Option<ArenaHandle>, Error> {
        if self.closed {
            return Err(Error::Closed);
        }
        let Some((id, buffer)) = self.pending.take() else { return Ok(None) };
        match into.try_insert(buffer) {
            Ok(handle) => Ok(Some(handle)),
            Err((why, buffer)) => {
                self.pending = Some((id, buffer));
                Err(Error::Destination(why))
            }
        }
    }

    pub fn cancel(&mut self, receipt: Receipt) -> Result<Buffer, Error> {
        match &self.pending {
            Some((id, _)) if Arc::ptr_eq(id, &receipt.0) => Ok(self.pending.take().unwrap().1),
            _ => Err(Error::Stale),
        }
    }

    /// Terminal receiver shutdown consumes any committed, unaccepted payload.
    pub fn close(&mut self) {
        self.closed = true;
        self.pending = None;
    }
}

// Fields drop in declaration order. Observe retirement after the Box is dropped.
#[cfg(test)]
#[derive(Debug)]
struct Witness(Arc<std::sync::atomic::AtomicUsize>);
#[cfg(test)]
impl Drop for Witness {
    fn drop(&mut self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        Barrier, Mutex,
    };
    use std::thread;
    type Arena = FixedActorArena<Buffer, 1>;
    fn source(n: usize) -> (Arena, ArenaHandle, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let mut a = Arena::new(1, 1, 1).unwrap();
        let mut b = Buffer::new(vec![0; n].into_boxed_slice());
        b.witness = Some(Witness(count.clone()));
        for (i, x) in b.bytes_mut().iter_mut().enumerate() {
            *x = pattern(i);
        }
        let h = a.try_insert(b).unwrap();
        (a, h, count)
    }
    fn pattern(i: usize) -> u8 {
        (i as u64).wrapping_mul(0x9e3779b97f4a7c15).to_be_bytes()[0]
    }

    fn relay(n: usize, threaded: bool) {
        let (mut a, key, count) = source(n);
        let address = a.get(key).unwrap().bytes().as_ptr() as usize;
        let mut ab = Mailbox::new(n);
        let ticket = ab.send(&mut a, key).unwrap();
        assert!(a.get(key).is_err());
        drop(a);
        assert_eq!(ab.queued_bytes(), n);
        assert_eq!(count.load(SeqCst), 0);
        let middle = move || {
            let mut b = Arena::new(2, 1, 1).unwrap();
            let k = ab.accept(&mut b).unwrap().unwrap();
            assert_eq!(ab.queued_bytes(), 0);
            assert!(matches!(ab.cancel(ticket), Err(Error::Stale)));
            let payload = b.get_mut(k).unwrap();
            assert_eq!(address, payload.bytes().as_ptr() as usize);
            for (i, x) in payload.bytes_mut().iter_mut().enumerate() {
                assert_eq!(*x, pattern(i));
                *x ^= 0xa5;
            }
            let mut bc = Mailbox::new(n);
            drop(bc.send(&mut b, k).unwrap());
            drop(b);
            bc
        };
        let mut bc = if threaded {
            thread::spawn(middle).join().unwrap()
        } else {
            middle()
        };
        assert_eq!(count.load(SeqCst), 0);
        let mut last = move || {
            let mut c = Arena::new(3, 1, 1).unwrap();
            let k = bc.accept(&mut c).unwrap().unwrap();
            let payload = c.get(k).unwrap();
            assert_eq!(address, payload.bytes().as_ptr() as usize);
            assert_eq!(payload.bytes().len(), n);
            for (i, x) in payload.bytes().iter().enumerate() {
                assert_eq!(*x, pattern(i) ^ 0xa5);
            }
            drop(c);
            assert_eq!(count.load(SeqCst), 1);
        };
        if threaded {
            thread::spawn(last).join().unwrap()
        } else {
            last()
        }
    }
    #[test]
    fn relay_small() {
        relay(4097, false);
        relay(4097, true);
    }
    #[test]
    #[ignore = "explicit large-buffer qualification"]
    fn relay_100_mib() {
        relay(100 * 1024 * 1024, false);
        relay(100 * 1024 * 1024, true);
    }

    #[test]
    fn rejection_retry_and_stale_receipts() {
        let (mut a, h, count) = source(8);
        assert!(matches!(Mailbox::new(7).send(&mut a, h), Err(Error::Budget)));
        let mut m = Mailbox::new(8);
        let old = m.send(&mut a, h).unwrap();
        let mut b = Arena::new(2, 1, 1).unwrap();
        let occupied = b.try_insert(Buffer::new(Box::new([]))).unwrap();
        assert!(matches!(m.send(&mut b, occupied), Err(Error::Full)));
        assert_eq!(m.accept(&mut b), Err(Error::Destination(ArenaError::CapacityExhausted)));
        assert_eq!(m.queued_bytes(), 8);
        drop(b.take(occupied).unwrap());
        let k = m.accept(&mut b).unwrap().unwrap();
        let current = m.send(&mut b, k).unwrap();
        assert!(matches!(m.cancel(old), Err(Error::Stale)));
        let recovered = m.cancel(current).unwrap();
        assert_eq!(m.queued_bytes(), 0);
        assert_eq!(count.load(SeqCst), 0);
        let fresh = a.try_insert(recovered).unwrap();
        assert!(matches!(m.send(&mut a, h), Err(Error::Source(ArenaError::StaleGeneration))));
        m.close();
        assert!(matches!(m.send(&mut a, fresh), Err(Error::Closed)));
        assert!(a.get(fresh).is_ok());
        drop(a);
        assert_eq!(count.load(SeqCst), 1);
    }

    #[test]
    fn shutdown_and_replacement() {
        let (mut a, h, count) = source(1);
        let mut m = Mailbox::new(1);
        let old = m.send(&mut a, h).unwrap();
        m.close();
        m.close();
        assert_eq!(count.load(SeqCst), 1);
        let (mut b, k, other) = source(1);
        let mut next = Mailbox::new(1);
        next.send(&mut b, k).unwrap();
        assert!(matches!(next.cancel(old), Err(Error::Stale)));
        drop(next);
        assert_eq!(other.load(SeqCst), 1);
    }

    #[test]
    fn accept_cancel_close_race() {
        for _ in 0..64 {
            let (mut a, h, count) = source(256);
            let mut m = Mailbox::new(256);
            let ticket = m.send(&mut a, h).unwrap();
            drop(a);
            let lock = Mutex::new(m);
            let gate = Barrier::new(3);
            thread::scope(|s| {
                let accept = s.spawn(|| {
                    let mut b = Arena::new(2, 1, 1).unwrap();
                    gate.wait();
                    let result = lock.lock().unwrap().accept(&mut b);
                    matches!(result, Ok(Some(_)))
                });
                let cancel = s.spawn(|| {
                    gate.wait();
                    lock.lock().unwrap().cancel(ticket).is_ok()
                });
                gate.wait();
                let closed = {
                    let mut m = lock.lock().unwrap();
                    let pending = m.queued_bytes() != 0;
                    m.close();
                    pending
                };
                assert_eq!(
                    usize::from(accept.join().unwrap()) + usize::from(cancel.join().unwrap()) + usize::from(closed),
                    1
                );
            });
            assert_eq!(count.load(SeqCst), 1);
        }
    }
}
