//! What trackers reported of the computers behind some time: virtual machine, remote session. Context for a reviewer,
//! not a check: it flags nothing and changes no counted time.

use parallax_core::event::{Remote, Vm};
use serde_json::{json, Value};
use tokio_postgres::GenericClient;

use crate::signals::BACKENDS_LOOKBACK;
use crate::util::Res;

/// The state each device was in at the start, and every change up to the end.
const REPORTED: &str = "
    SELECT body->>'vm', body->>'remote' FROM events WHERE device_id = ANY($1) AND kind = 'environment' AND ts >= $2 AND ts < $3
    UNION
    SELECT b.vm, b.remote FROM unnest($1::int8[]) AS d(id) CROSS JOIN LATERAL (
        SELECT body->>'vm' AS vm, body->>'remote' AS remote FROM events
        WHERE device_id = d.id AND kind = 'environment' AND ts < $2 AND ts >= $4 ORDER BY ts DESC, seq DESC LIMIT 1) b";

/// The virtual machines and remote sessions seen, without repeats. Empty where none was, also from older trackers.
pub async fn seen(c: &impl GenericClient, devices: &[i64], (start, end): (f64, f64)) -> Res<Value> {
    let (mut machines, mut sessions) = (Vec::<Vm>::new(), Vec::<Remote>::new());
    for r in c.query(REPORTED, &[&devices, &start, &end, &(start - BACKENDS_LOOKBACK)]).await? {
        // Only words of the list: whatever else an upload says reads as unknown and is not shown.
        let word = |i: usize| json!(r.get::<_, Option<String>>(i));
        let vm: Vm = serde_json::from_value(word(0)).unwrap_or(Vm::Unknown);
        let remote: Remote = serde_json::from_value(word(1)).unwrap_or(Remote::Unknown);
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
