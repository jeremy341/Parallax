//! The signed-in person's computers: how much time each one counted. Only the owner reads it.

use std::collections::BTreeMap;

use axum::extract::{Query, State};
use axum::response::Response;
use chrono::NaiveDate;
use parallax_core::{total_secs, union, Interval};
use serde::Deserialize;
use serde_json::{json, Value};

use super::app::{date_range, reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::credit::{day_start, local_day, MAX_SPAN};
use crate::totals::each_day;
use crate::util::{now, Res};
use crate::St;

#[derive(Deserialize)]
pub struct RangeQ {
    from: Option<String>,
    to: Option<String>,
}

/// Counted time per computer. Each computer's own time is what it saw itself, so two working at once both have it; the
/// total counts such time once, as every other figure does.
async fn time_body(st: &St, s: Option<Session>, q: RangeQ) -> Res<Value> {
    let u = signed(s)?.user;
    let tz = u.tz();
    let t = now();
    let today = local_day(tz, t);
    let (from, to) = date_range(&q.from, &q.to, today)?;
    let lo = day_start(tz, from);
    let hi = (t + 60.0).min(to.succ_opt().map_or(t + 60.0, |next| day_start(tz, next)));
    let c = st.pool.get().await?;
    let rows = c
        .query(
            "SELECT device_id, start_ts, end_ts FROM spans
             WHERE user_id = $1 AND start_ts >= $4 AND start_ts < $3 AND end_ts > $2 AND class <> 'agent'",
            &[&u.id, &lo, &hi, &(lo - MAX_SPAN)],
        )
        .await?;
    let mut by: BTreeMap<i64, Vec<Interval>> = BTreeMap::new();
    for r in &rows {
        let (a, b): (f64, f64) = (r.get::<_, f64>(1).max(lo), r.get::<_, f64>(2).min(hi));
        if b > a {
            by.entry(r.get(0)).or_default().push((a, b));
        }
    }
    let names: BTreeMap<i64, (String, String)> = c
        .query("SELECT id, name, os FROM devices WHERE user_id = $1", &[&u.id])
        .await?
        .iter()
        .map(|r| (r.get(0), (r.get(1), r.get(2))))
        .collect();
    drop(c);

    let all = union(by.values().flatten().copied().collect());
    let by: Vec<(i64, Vec<Interval>)> = by.into_iter().map(|(id, list)| (id, union(list))).collect();
    // By day: the total, then each computer in the order of `by`.
    let mut days: BTreeMap<NaiveDate, (f64, Vec<f64>)> = BTreeMap::new();
    for (i, list) in std::iter::once(&all).chain(by.iter().map(|d| &d.1)).enumerate() {
        for &(a, b) in list {
            each_day(tz, a, b, |date, a, b| {
                let day = days.entry(date).or_insert_with(|| (0.0, vec![0.0; by.len()]));
                match i.checked_sub(1) {
                    None => day.0 += b - a,
                    Some(at) => day.1[at] += b - a,
                }
            });
        }
    }
    let total = total_secs(&all);
    let mut order: Vec<(usize, f64)> = by.iter().enumerate().map(|(i, (_, list))| (i, total_secs(list))).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let shown: Vec<NaiveDate> = from.iter_days().take_while(|d| *d <= to.min(today)).collect();
    Ok(json!({
        "from": from.to_string(), "to": to.to_string(), "today": today.to_string(), "timezone": tz.name(),
        "total_s": total,
        // How much of the computers' own time was time another computer counted too.
        "overlap_s": (order.iter().map(|o| o.1).sum::<f64>() - total).max(0.0),
        "computers": order.iter().map(|&(i, secs)| {
            let (name, os) = names.get(&by[i].0).cloned().unwrap_or_default();
            json!({ "id": by[i].0, "name": name, "os": os, "counted_s": secs })
        }).collect::<Vec<_>>(),
        "days": shown.iter().map(|date| {
            let day = days.get(date);
            json!({ "date": date.to_string(), "total_s": day.map_or(0.0, |d| d.0),
                "computers_s": order.iter().map(|&(i, _)| day.map_or(0.0, |d| d.1[i])).collect::<Vec<_>>() })
        }).collect::<Vec<_>>(),
    }))
}

pub async fn time(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<RangeQ>) -> Response {
    reply(time_body(&st, s, q).await)
}
