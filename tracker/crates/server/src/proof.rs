//! Proof: now and then an account that asked to be checked is asked for the pictures of a short stretch of its counted
//! time. A stretch is asked for where a review signal covers it, and about two a week are drawn at random. The server
//! chooses the minutes, so nobody can send only their best ones. Nothing here changes counted time or trust, and it all
//! does nothing unless `PARALLAX_PROOF_DIR` is set.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use parallax_core::{total_secs, union, Interval};

use crate::api::stats::{load_pieces, Span};
use crate::credit::{day_start, local_day};
use crate::signals::{self, Facts};
use crate::util::{random_bytes, Res};
use crate::St;

/// The most time one request asks for.
pub const WINDOW: f64 = 30.0 * 60.0;
/// Less counted time than this is not worth asking about.
pub const SHORTEST: f64 = 5.0 * 60.0;
/// The recorder keeps a session of project work for a week, so an answer is due by then.
pub const KEPT_ON_DEVICE: f64 = 7.0 * 86_400.0;
/// Older time than this is not asked about: too little of the week would be left to answer in.
const TOO_OLD: f64 = 5.0 * 86_400.0;
const LOOK_BACK: f64 = 4.0 * 86_400.0;
const LOOK_EVERY: f64 = 3600.0;
const USERS_PER_TICK: i64 = 200;
const FLAGS_PER_DAY: i64 = 2;
const RANDOM_PER_WEEK: i64 = 2;
/// A random check is drawn on about one day in three, so nobody can tell which days are safe.
const RANDOM_ONE_IN: u64 = 3;
const RANDOM_DAYS: u64 = 3;
const OPEN_AT_ONCE: i64 = 6;

pub fn explain(reason: &str) -> &'static str {
    match reason {
        "unbroken_input" => "4 hours or more of input without a break",
        "dense_input" => "input in nearly every second for 20 minutes or more",
        "regular_input" => "an hour or more of input at an even beat",
        "overlap" => "time counted on two computers at once",
        "no_output" => "5 hours or more on a project with no commits or saved files",
        _ => "a random check",
    }
}

/// Where a request stands, in one word.
pub fn status(sent: bool, decision: Option<&str>, purged: bool, due: f64, now: f64) -> &str {
    match decision {
        Some(decision) => decision,
        None if sent && purged => "not_reviewed",
        None if sent => "sent",
        None if purged || due <= now => "missed",
        None => "open",
    }
}

/// A stretch a signal points at, on one device. The minutes asked for are chosen inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub reason: &'static str,
    pub device: i64,
    pub within: Interval,
}

fn parts(counted: &[Interval], within: Interval) -> Vec<Interval> {
    union(counted.iter().map(|c| (c.0.max(within.0), c.1.min(within.1))).filter(|c| c.1 > c.0).collect())
}

/// The second that is `pick` seconds into these stretches, counted round.
fn second_of(parts: &[Interval], pick: u64) -> Option<f64> {
    let total = total_secs(parts) as u64;
    let mut into = pick.checked_rem(total)? as f64;
    for p in parts {
        if into < p.1 - p.0 {
            return Some(p.0 + into);
        }
        into -= p.1 - p.0;
    }
    None
}

/// Up to `WINDOW` of one device's time around a counted second inside `within`, or `None` when less than `SHORTEST` of
/// what it would ask about was counted.
pub fn window(counted: &[Interval], within: Interval, pick: u64) -> Option<Interval> {
    let parts = parts(counted, within);
    let at = second_of(&parts, pick)?;
    let (first, last) = (parts.first()?.0, parts.last()?.1);
    let start = (at - WINDOW / 2.0).min(last - WINDOW).max(first).floor();
    let end = (start + WINDOW).min(last).ceil();
    (total_secs(&self::parts(&parts, (start, end))) >= SHORTEST).then_some((start, end))
}

fn by_device(spans: &[&Span]) -> BTreeMap<i64, Vec<Interval>> {
    let mut out: BTreeMap<i64, Vec<Interval>> = BTreeMap::new();
    for s in spans {
        out.entry(s.device_id).or_default().push((s.start, s.end));
    }
    out
}

/// What in these spans and facts is worth asking about.
pub fn found(tz: Tz, spans: &[&Span], facts: &Facts) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for run in facts.presence.iter().filter(|p| p.end - p.start >= signals::UNBROKEN_INPUT) {
        out.push(Found { reason: "unbroken_input", device: run.device_id, within: (run.start, run.end) });
    }
    for run in &facts.regular_input {
        out.push(Found { reason: "regular_input", device: run.device_id, within: (run.start, run.end) });
    }
    for run in &facts.dense_input {
        out.push(Found { reason: "dense_input", device: run.device_id, within: (run.start, run.end) });
    }

    // Two computers at once: the longer of a day's overlaps decide, one request a day.
    let mut days: BTreeMap<NaiveDate, (f64, f64, i64, Interval)> = BTreeMap::new();
    for (start, end, devices) in signals::overlaps(spans, &facts.device_input) {
        let Some(&device) = devices.iter().next() else { continue };
        let entry = days.entry(local_day(tz, start)).or_insert((0.0, 0.0, device, (start, end)));
        entry.0 += end - start;
        if end - start > entry.1 {
            (entry.1, entry.2, entry.3) = (end - start, device, (start, end));
        }
    }
    for (total, _, device, within) in days.into_values() {
        if total > signals::OVERLAP_PER_DAY {
            out.push(Found { reason: "overlap", device, within });
        }
    }

    // Long work on a project that shows nothing for it: the computer with most of that work.
    let mut projects: BTreeMap<&str, Vec<&Span>> = BTreeMap::new();
    for &s in spans {
        if let Some(p) = s.project.as_deref() {
            projects.entry(p).or_default().push(s);
        }
    }
    for (project, spans) in projects {
        let total = total_secs(&union(spans.iter().map(|s| (s.start, s.end)).collect()));
        let shown = |counts: &HashMap<String, i64>| counts.get(project).copied().unwrap_or(0) > 0;
        if total < signals::NO_OUTPUT || shown(&facts.commits) || shown(&facts.saves) {
            continue;
        }
        let most = by_device(&spans).into_iter().max_by(|a, b| total_secs(&union(a.1.clone())).total_cmp(&total_secs(&union(b.1.clone()))));
        if let Some((device, counted)) = most {
            let counted = union(counted);
            if let (Some(first), Some(last)) = (counted.first(), counted.last()) {
                out.push(Found { reason: "no_output", device, within: (first.0, last.1) });
            }
        }
    }
    out
}

struct Request<'a> {
    reason: &'a str,
    day: NaiveDate,
    device: i64,
    window: Interval,
}

/// Makes the request unless these minutes are already asked about or the account has been asked enough for now.
async fn ask(st: &St, user_id: i64, r: Request<'_>) -> Res<bool> {
    let c = st.pool.get().await?;
    let n = c
        .execute(
            "INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
             SELECT $1, $2, $3, $4, $5, $6, $7
             WHERE NOT EXISTS (SELECT 1 FROM proof_requests WHERE user_id = $1 AND start_ts < $6 AND end_ts > $5)
               -- This signal looks at several days together, so it would find the same work again each day.
               AND ($3 <> 'no_output' OR NOT EXISTS (SELECT 1 FROM proof_requests WHERE user_id = $1 AND reason = $3
                    AND created_at > now() - interval '7 days'))
               AND (SELECT count(*) FROM proof_requests WHERE user_id = $1 AND sent_at IS NULL AND purged_at IS NULL) < $8
               AND CASE WHEN $3 = 'random'
                   THEN (SELECT count(*) FROM proof_requests WHERE user_id = $1 AND reason = 'random'
                         AND created_at > now() - interval '7 days') < $9
                   ELSE (SELECT count(*) FROM proof_requests WHERE user_id = $1 AND reason <> 'random' AND day = $4) < $10 END
             ON CONFLICT (user_id, reason, day) DO NOTHING",
            &[&user_id, &r.device, &r.reason, &r.day, &r.window.0, &r.window.1, &(r.window.1 + KEPT_ON_DEVICE),
              &OPEN_AT_ONCE, &RANDOM_PER_WEEK, &FLAGS_PER_DAY],
        )
        .await?;
    Ok(n > 0)
}

/// Looks at one account that has checks on, and asks about what it finds. `roll` gives the random numbers.
pub async fn look(st: &St, user_id: i64, now: f64, roll: &mut (dyn FnMut() -> u64 + Send)) -> Res<()> {
    let (tz, since, drawn) = {
        let c = st.pool.get().await?;
        let Some(r) = c
            .query_opt(
                "UPDATE users SET proof_checked = $2 WHERE id = $1 AND proof_since IS NOT NULL AND trust <> 'banned'
                 RETURNING timezone, proof_since, proof_drawn",
                &[&user_id, &now],
            )
            .await?
        else {
            return Ok(());
        };
        let tz: Tz = r.get::<_, String>(0).parse().unwrap_or(chrono_tz::UTC);
        (tz, r.get::<_, f64>(1), r.get::<_, Option<NaiveDate>>(2))
    };
    // Only time after the account turned checks on is asked about.
    let from = since.max(now - LOOK_BACK);
    let devices: Vec<i64> = {
        let c = st.pool.get().await?;
        c.query("SELECT id FROM devices WHERE user_id = $1 AND revoked_at IS NULL", &[&user_id]).await?.iter().map(|r| r.get(0)).collect()
    };
    let (pieces, facts) = tokio::try_join!(load_pieces(st, user_id, from, now), signals::load(st, user_id, &devices, (from, now)))?;
    let spans: Vec<&Span> = pieces.iter().map(|p| &p.span).filter(|s| devices.contains(&s.device_id)).collect();
    let counted = by_device(&spans);
    let askable = (since.max(now - TOO_OLD), now);

    for f in found(tz, &spans, &facts) {
        let Some(device) = counted.get(&f.device) else { continue };
        let within = (f.within.0.max(askable.0), f.within.1.min(askable.1));
        let Some(window) = window(device, within, roll()) else { continue };
        ask(st, user_id, Request { reason: f.reason, day: local_day(tz, f.within.0.max(from)), device: f.device, window }).await?;
    }

    // Once a day, maybe one random stretch of the last few full days, so late uploads are still in the draw.
    let today = local_day(tz, now);
    let Some(yesterday) = today.checked_sub_days(Days::new(1)) else { return Ok(()) };
    if drawn.is_some_and(|d| d >= yesterday) {
        return Ok(());
    }
    st.pool.get().await?.execute("UPDATE users SET proof_drawn = $2 WHERE id = $1", &[&user_id, &yesterday]).await?;
    if !roll().is_multiple_of(RANDOM_ONE_IN) {
        return Ok(());
    }
    let first = today.checked_sub_days(Days::new(RANDOM_DAYS)).unwrap_or(yesterday);
    let range = (day_start(tz, first).max(askable.0), day_start(tz, today));
    // Every counted second of every computer is as likely as any other to be drawn.
    let totals: Vec<(i64, Vec<Interval>)> = counted.iter().map(|(&d, c)| (d, parts(c, range))).collect();
    let total: u64 = totals.iter().map(|(_, p)| total_secs(p) as u64).sum();
    let Some(mut pick) = roll().checked_rem(total) else { return Ok(()) };
    for (device, p) in totals {
        let here = total_secs(&p) as u64;
        if pick >= here {
            pick -= here;
            continue;
        }
        if let Some(window) = window(&p, range, pick) {
            ask(st, user_id, Request { reason: "random", day: local_day(tz, window.0), device, window }).await?;
        }
        break;
    }
    Ok(())
}

/// The folder of one request's pictures.
pub fn folder(dir: &Path, request: i64) -> PathBuf {
    dir.join(request.to_string())
}

pub fn file(dir: &Path, request: i64, at_ms: i64) -> PathBuf {
    folder(dir, request).join(at_ms.to_string())
}

/// Forgets pictures whose time is up: 30 days after a decision, 60 days after sending if nobody decided, and at the
/// due time if they were never sent. Then removes every folder that no live request owns, which also covers deleted
/// accounts.
pub async fn purge(st: &St, dir: &Path, now: f64) -> Result<()> {
    let c = st.pool.get().await?;
    c.execute(
        "UPDATE proof_requests SET purged_at = now() WHERE purged_at IS NULL AND (
             decided_at < now() - interval '30 days'
             OR EXISTS (SELECT 1 FROM proof_answers a WHERE a.request_id = proof_requests.id AND a.answered_at < now() - interval '30 days')
             OR (decided_at IS NULL AND sent_at < now() - interval '60 days'
                 AND NOT EXISTS (SELECT 1 FROM proof_answers a WHERE a.request_id = proof_requests.id))
             OR (sent_at IS NULL AND due_ts < $1))",
        &[&now],
    )
    .await?;
    c.execute("DELETE FROM proof_pictures p USING proof_requests r WHERE r.id = p.request_id AND r.purged_at IS NOT NULL", &[])
        .await?;
    let mut on_disk: Vec<i64> = Vec::new();
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    while let Some(entry) = entries.next_entry().await? {
        if let Some(id) = entry.file_name().to_str().and_then(|n| n.parse().ok()) {
            on_disk.push(id);
        }
    }
    let live: Vec<i64> = c
        .query("SELECT id FROM proof_requests WHERE id = ANY($1) AND purged_at IS NULL", &[&on_disk])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for id in on_disk.into_iter().filter(|id| !live.contains(id)) {
        tokio::fs::remove_dir_all(folder(dir, id)).await?;
    }
    Ok(())
}

fn roll() -> u64 {
    // Without random numbers nothing is drawn: 1 is not a multiple of `RANDOM_ONE_IN`.
    random_bytes::<8>().map_or(1, u64::from_le_bytes)
}

/// Run by the server every few minutes. An account is looked at about once an hour.
pub async fn tick(st: &St, now: f64) -> Result<()> {
    let Some(dir) = st.config.proof_dir.as_deref() else { return Ok(()) };
    purge(st, dir, now).await?;
    let users: Vec<i64> = st
        .pool
        .get()
        .await?
        .query(
            "SELECT id FROM users WHERE proof_since IS NOT NULL AND trust <> 'banned'
             AND (proof_checked IS NULL OR proof_checked < $1) ORDER BY proof_checked NULLS FIRST LIMIT $2",
            &[&(now - LOOK_EVERY), &USERS_PER_TICK],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    for user_id in users {
        if let Err(e) = look(st, user_id, now, &mut roll).await {
            tracing::warn!(user_id, error = %e.body, "proof check failed");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f64 = 3600.0;

    #[test]
    fn a_window_holds_the_picked_second_and_stays_inside_counted_time() {
        let counted = [(0.0, 4.0 * H)];
        assert_eq!(window(&counted, (0.0, 4.0 * H), 0), Some((0.0, WINDOW)));
        assert_eq!(window(&counted, (0.0, 4.0 * H), 2 * 3600), Some((2.0 * H - WINDOW / 2.0, 2.0 * H + WINDOW / 2.0)));
        assert_eq!(window(&counted, (0.0, 4.0 * H), 4 * 3600 - 1), Some((4.0 * H - WINDOW, 4.0 * H)));
        // Any number picks some second.
        for pick in [u64::MAX, 12_345, 7 * 3600] {
            let (start, end) = window(&counted, (H, 2.0 * H), pick).unwrap();
            assert!(start >= H && end <= 2.0 * H && end - start == WINDOW, "{start} {end}");
        }
    }

    #[test]
    fn little_counted_time_is_not_asked_about() {
        assert_eq!(window(&[(0.0, SHORTEST - 1.0)], (0.0, H), 0), None);
        assert_eq!(window(&[(0.0, H)], (H, 2.0 * H), 0), None);
        // A short stretch is asked about whole.
        assert_eq!(window(&[(100.0, 700.0)], (0.0, H), 99), Some((100.0, 700.0)));
        // A second in a tiny piece far from the rest would ask for half an hour of almost nothing.
        assert_eq!(window(&[(0.0, 60.0), (10.0 * H, 11.0 * H)], (0.0, 12.0 * H), 5), None);
    }
}
