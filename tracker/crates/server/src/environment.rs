//! What trackers reported of the computers behind some time: virtual machine, remote session. Context for a reviewer,
//! not a check: it flags nothing and changes no counted time.

use parallax_core::event::{Remote, Vm};
use serde_json::{json, Value};
use tokio_postgres::GenericClient;

use crate::signals::BACKENDS_LOOKBACK;
use crate::util::Res;

/// The state each device was in at the start, and every change up to the end, oldest first.
const REPORTED: &str = "
    SELECT * FROM (
        SELECT device_id, ts, seq, body->>'vm', body->>'remote' FROM events
        WHERE device_id = ANY($1) AND kind = 'environment' AND ts >= $2 AND ts < $3
        UNION ALL
        SELECT d.id, b.ts, b.seq, b.vm, b.remote FROM (SELECT DISTINCT unnest($1::int8[]) AS id) d CROSS JOIN LATERAL (
            SELECT ts, seq, body->>'vm' AS vm, body->>'remote' AS remote FROM events
            WHERE device_id = d.id AND kind = 'environment' AND ts < $2 AND ts >= $4 ORDER BY ts DESC, seq DESC LIMIT 1) b
    ) r ORDER BY 1, 2, 3";

/// One computer in use: its id, from, to.
pub type Used = (i64, f64, f64);

/// The virtual machines and remote sessions of the computers while they were in use, without repeats. What a computer
/// reported at any other time is not said. Empty where none was, also from older trackers.
pub async fn seen(c: &impl GenericClient, used: &[Used]) -> Res<Value> {
    let (mut machines, mut sessions) = (Vec::<Vm>::new(), Vec::<Remote>::new());
    let (start, end) = used.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), u| (a.min(u.1), b.max(u.2)));
    let devices: Vec<i64> = used.iter().map(|u| u.0).collect();
    let rows = match used.is_empty() {
        true => Vec::new(),
        false => c.query(REPORTED, &[&devices, &start, &end, &(start - BACKENDS_LOOKBACK)]).await?,
    };
    let reported: Vec<(i64, f64)> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
    for (r, _) in rows.iter().zip(in_use(&reported, used)).filter(|(_, held)| *held) {
        // Only words of the list: whatever else an upload says reads as unknown and is not shown.
        let word = |i: usize| json!(r.get::<_, Option<String>>(i));
        let vm: Vm = serde_json::from_value(word(3)).unwrap_or(Vm::Unknown);
        let remote: Remote = serde_json::from_value(word(4)).unwrap_or(Remote::Unknown);
        if !matches!(vm, Vm::None | Vm::Unknown) && !machines.contains(&vm) {
            machines.push(vm);
        }
        if !matches!(remote, Remote::NotSeen | Remote::Unknown) && !sessions.contains(&remote) {
            sessions.push(remote);
        }
    }
    machines.sort();
    sessions.sort();
    Ok(json!({ "virtual_machines": machines, "remote_sessions": sessions }))
}

/// For each report (computer, time; in that order), whether its computer was in use before the next one replaced it.
fn in_use(reported: &[(i64, f64)], used: &[Used]) -> Vec<bool> {
    let until = |i: usize| reported.get(i + 1).filter(|next| next.0 == reported[i].0).map_or(f64::INFINITY, |next| next.1);
    (0..reported.len())
        .map(|i| used.iter().any(|&(id, from, to)| id == reported[i].0 && reported[i].1 < to && from < until(i)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_held_while_the_computer_was_in_use_is_said() {
        // Computer 1 reports at 0, 100 and 200, computer 2 at 50.
        let reported = [(1, 0.0), (1, 100.0), (1, 200.0), (2, 50.0)];
        assert_eq!(in_use(&reported, &[(1, 110.0, 190.0)]), [false, true, false, false]);
        assert_eq!(in_use(&reported, &[(1, 90.0, 110.0)]), [true, true, false, false], "a change in the middle");
        assert_eq!(in_use(&reported, &[(1, 500.0, 600.0), (2, 10.0, 40.0)]), [false, false, true, false]);
        assert_eq!(in_use(&reported, &[(2, 60.0, 70.0)]), [false, false, false, true]);
        assert!(in_use(&[], &[(1, 0.0, 1.0)]).is_empty());
    }
}
