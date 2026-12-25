//! Skips querying another app's SQLite store while nothing has been written to it. Some are gigabytes, and a query
//! that finds nothing new can still read most of one.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::stat::{self, Stat};

/// A file written this recently may change again within the same clock tick, so its stamp is not relied on.
const SETTLE: f64 = 2.0;
/// Queried this often whatever the stamps say, for file systems that keep poor time.
const ANYWAY: Duration = Duration::from_secs(300);
/// A query slower than this waits ten times its length before the next, however busy the store is.
const SLOW: Duration = Duration::from_millis(100);

// The database and its write-ahead log: every commit writes one of them.
type Stamp = [Option<Stat>; 2];

#[derive(Default)]
pub(crate) struct Quiet {
    seen: Option<(Stamp, Instant)>,
    last: Option<(Instant, Duration)>,
}

pub(crate) struct Pending {
    stamp: Option<Stamp>,
    at: Instant,
}

fn stamp(db: &Path) -> Stamp {
    let mut wal = db.as_os_str().to_owned();
    wal.push("-wal");
    [stat::stat(db), stat::stat(&PathBuf::from(wal))]
}

impl Quiet {
    /// `None` when a query now could find nothing the last good one did not. Otherwise: query, and hand the answer to
    /// [`Quiet::done`] if it worked.
    pub fn check(&mut self, db: &Path) -> Option<Pending> {
        if self.last.is_some_and(|(at, took)| took >= SLOW && at.elapsed() < took * 10) {
            return None;
        }
        // Taken before the query, so a commit landing during it makes the next stamp differ.
        let now = stamp(db);
        if self.seen.is_some_and(|(seen, at)| seen == now && at.elapsed() < ANYWAY) {
            return None;
        }
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let settled = now[0].is_some() && now.iter().flatten().all(|s| clock - s.mtime >= SETTLE);
        Some(Pending { stamp: settled.then_some(now), at: Instant::now() })
    }

    pub fn done(&mut self, pending: Pending) {
        self.seen = pending.stamp.map(|s| (s, pending.at));
        self.last = Some((Instant::now(), pending.at.elapsed()));
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use rusqlite::Connection;

    use super::*;

    fn age(path: &Path) {
        if let Ok(f) = std::fs::File::options().write(true).open(path) {
            f.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        }
    }

    #[test]
    fn every_commit_is_queried_for_and_a_still_store_is_not() {
        for mode in ["wal", "delete"] {
            let dir = std::env::temp_dir().join(format!("parallax-quiet-{mode}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let db = dir.join("store.db");
            let w = Connection::open(&db).unwrap();
            w.query_row(&format!("PRAGMA journal_mode={mode}"), [], |_| Ok(())).unwrap();
            w.execute_batch("CREATE TABLE t(id INTEGER PRIMARY KEY, x TEXT); INSERT INTO t VALUES (1, '');").unwrap();
            let mut quiet = Quiet::default();
            // Just written: asked every time.
            for _ in 0..2 {
                let pending = quiet.check(&db).expect("a fresh store");
                quiet.done(pending);
            }
            let settle = || ["", "-wal"].iter().for_each(|end| age(Path::new(&format!("{}{end}", db.display()))));
            settle();
            let pending = quiet.check(&db).expect("its time moved");
            quiet.done(pending);
            assert!(quiet.check(&db).is_none(), "{mode}: nothing written since");
            // The writer's connection stays open, and the row keeps its size.
            for i in 0..50 {
                w.execute("UPDATE t SET x = ?1", [format!("{:04}", i)]).unwrap();
                let pending = quiet.check(&db).unwrap_or_else(|| panic!("{mode}: commit {i} was not seen"));
                quiet.done(pending);
            }
            settle();
            let pending = quiet.check(&db).unwrap();
            quiet.done(pending);
            assert!(quiet.check(&db).is_none());
            quiet.seen = quiet.seen.map(|(s, _)| (s, Instant::now() - ANYWAY));
            assert!(quiet.check(&db).is_some(), "asked again now and then");
            drop(w);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    // No time is set by hand here: a log reused from its start keeps its size, and only the time the write itself
    // leaves behind shows it.
    #[test]
    fn a_commit_that_reuses_the_log_is_seen() {
        let dir = std::env::temp_dir().join(format!("parallax-quiet-reuse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("store.db");
        let w = Connection::open(&db).unwrap();
        w.query_row("PRAGMA journal_mode=wal", [], |_| Ok(())).unwrap();
        w.execute_batch("CREATE TABLE t(x TEXT); INSERT INTO t VALUES ('a'); UPDATE t SET x = 'b';").unwrap();
        w.query_row("PRAGMA wal_checkpoint(RESTART)", [], |_| Ok(())).unwrap();
        std::thread::sleep(Duration::from_secs_f64(SETTLE + 0.2));
        let mut quiet = Quiet::default();
        let pending = quiet.check(&db).unwrap();
        quiet.done(pending);
        assert!(quiet.check(&db).is_none());
        let before = stamp(&db);
        w.execute("UPDATE t SET x = 'c'", []).unwrap();
        let after = stamp(&db);
        assert_eq!(before.map(|s| s.map(|s| s.len)), after.map(|s| s.map(|s| s.len)), "no size moved");
        assert!(quiet.check(&db).is_some());
        drop(w);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_store_is_always_asked_and_a_slow_one_left_a_while() {
        let mut quiet = Quiet::default();
        let none = Path::new("no-such-store.db");
        for _ in 0..2 {
            let pending = quiet.check(none).unwrap();
            quiet.done(pending);
        }
        quiet.last = Some((Instant::now(), SLOW));
        assert!(quiet.check(none).is_none());
        quiet.last = Some((Instant::now() - SLOW * 10, SLOW));
        assert!(quiet.check(none).is_some());
    }
}
