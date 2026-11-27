//! Replay a bounded multi-device JSON fixture with the production accounting function.
//! cargo run -p parallax-core --example replay -- fixture.json
//! Optional `aliases` is the snapshot's resolved {"old/project":"canonical/project"} map.
use anyhow::{bail, Context, Result};
use parallax_core::{
    accounting,
    event::{verify_chain, Event},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Device {
    id: i64,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct Input {
    devices: Vec<Device>,
    start: f64,
    end: f64,
    project: Option<String>,
    device_id: Option<i64>,
    #[serde(default)]
    aliases: std::collections::BTreeMap<String, String>,
}
fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .context("usage: replay INPUT.json")?;
    let input: Input = serde_json::from_reader(std::fs::File::open(path)?)?;
    if !input.start.is_finite() || !input.end.is_finite() || input.start >= input.end {
        bail!("start and end must define a finite half-open interval");
    }
    if input
        .aliases
        .values()
        .any(|target| input.aliases.get(target).is_some_and(|next| next != target))
    {
        bail!("alias targets must be canonical; provide the resolved snapshot map");
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut devices = vec![];
    for d in input.devices {
        if !seen.insert(d.id) {
            bail!("device IDs must be unique");
        }
        let lines: Vec<String> = d
            .events
            .iter()
            .map(serde_json::to_string)
            .collect::<Result<_, _>>()?;
        if let Err(e) = verify_chain(lines.iter().map(String::as_str), None) {
            bail!(
                "device {} has an invalid chain at {}: {}",
                d.id,
                e.line,
                e.reason
            );
        }
        devices.push((d.id, d.events));
    }
    let report = accounting::replay_with_aliases(
        &devices,
        &input.aliases,
        (input.start, input.end),
        input.project.as_deref(),
        input.device_id,
    );
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
