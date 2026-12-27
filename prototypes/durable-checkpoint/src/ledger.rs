//! Local SQLite publication authority. No distributed fencing claim.
use crate::{chunks::ChunkStore,manifest::Manifest};
use rusqlite::{Connection,TransactionBehavior,params,OptionalExtension};
use std::path::Path;
pub type Result<T> = std::result::Result<T,Box<dyn std::error::Error>>;
pub struct Ledger { db:Connection }
impl Ledger {
 pub fn open(path:&Path)->Result<Self>{
 let db=Connection::open(path)?;
 db.busy_timeout(std::time::Duration::from_secs(5))?;
 db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS actors(id BLOB PRIMARY KEY, epoch INTEGER NOT NULL, generation INTEGER NOT NULL, manifest BLOB);")?;
 Ok(Self{db})
 }
 /// Local authority advances epoch, invalidating prior publishers.
 pub fn acquire(&mut self,id:[u8;16])->Result<u64>{
 let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
 tx.execute("INSERT OR IGNORE INTO actors VALUES (?1,0,0,NULL)",params![&id[..]])?;
 let old:i64=tx.query_row("SELECT epoch FROM actors WHERE id=?1",params![&id[..]],|r|r.get(0))?;
 let next=old.checked_add(1).ok_or("epoch overflow")?;
 tx.execute("UPDATE actors SET epoch=?2 WHERE id=?1",params![&id[..],next])?;
 tx.commit()?; Ok(next as u64)
 }
 /// Caller supplies expected generation; chunks must already be durable.
 /// Assumes trusted store with no concurrent chunk deletion.
 pub fn publish(&mut self,store:&impl ChunkStore,m:&Manifest,expected:u64)->Result<bool>{
 let bytes=m.encode()?;
 let epoch=i64::try_from(m.epoch)?; let generation=i64::try_from(expected)?;
 let next=generation.checked_add(1).ok_or("generation overflow")?;
 for c in &m.chunks {let id=c.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");store.get_verified(&id)?;}
 let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
 let n=tx.execute("UPDATE actors SET generation=?4,manifest=?5 WHERE id=?1 AND epoch=?2 AND generation=?3",params![&m.actor[..],epoch,generation,next,bytes])?;
 tx.commit()?; Ok(n==1)
 }
 pub fn load(&self,id:[u8;16])->Result<Option<(u64,Manifest)>>{
 let row:Option<(i64,Option<Vec<u8>>)>=self.db.query_row("SELECT generation,manifest FROM actors WHERE id=?1",params![&id[..]],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
 match row {Some((g,Some(b)))=>Ok(Some((u64::try_from(g)?,Manifest::decode(&b)?))),_=>Ok(None)}
 }
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::Store;
 #[test] fn stale_epoch_and_generation_and_reopen()->Result<()>{
 let d=tempfile::tempdir()?;let s=Store::open(&d.path().join("chunks"))?;let p=d.path().join("ledger.db");
 let mut l=Ledger::open(&p)?;let id=[1;16];let e=l.acquire(id)?;
 let mut m=Manifest{actor:id,schema:[2;32],code:[3;32],epoch:e,mailbox_cursor:0,chunks:vec![]};
 assert!(l.publish(&s,&m,0)?);assert!(!l.publish(&s,&m,0)?);
 let e2=l.acquire(id)?;assert!(!l.publish(&s,&m,1)?);m.epoch=e2;
 m.chunks.push([9;32]);assert!(l.publish(&s,&m,1).is_err());m.chunks.clear();
 assert!(l.publish(&s,&m,1)?);drop(l);assert_eq!(Ledger::open(&p)?.load(id)?,Some((2,m)));Ok(())
 }
}
