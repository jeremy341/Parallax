//! Synthetic, sealed upload batches for the bounded HTTP load runner. Never real activity.
use std::fs;
use std::path::PathBuf;

use anyhow::{bail, ensure, Context, Result};
use parallax_core::event::{Class, Event, Kind, GENESIS};
use serde_json::json;

fn main() -> Result<()> {
    let mut output = PathBuf::from("load-fixture");
    let mut minutes = 60usize;
    let mut devices = 4usize;
    let mut batch_size = 240usize;
    let mut start = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .with_context(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--output" => output = value.into(),
            "--minutes" => minutes = value.parse()?,
            "--devices" => devices = value.parse()?,
            "--batch-size" => batch_size = value.parse()?,
            "--start" => start = Some(value.parse::<i64>()?),
            _ => bail!("unknown flag {flag}; use --output DIR --minutes N --devices N --batch-size N [--start UNIX_SECONDS]"),
        }
    }
    ensure!((1..=10080).contains(&minutes), "minutes must be 1..10080");
    ensure!((1..=1000).contains(&devices), "devices must be 1..1000");
    ensure!(
        (1..=5000).contains(&batch_size),
        "batch-size must be 1..5000"
    );
    ensure!(
        !output.exists() || output.read_dir()?.next().is_none(),
        "output must be empty"
    );
    fs::create_dir_all(&output)?;
    let now = chrono::Utc::now().timestamp();
    let start = start.unwrap_or(now - minutes as i64 * 60 - 60);
    ensure!(
        start > 0 && start + minutes as i64 * 60 <= now,
        "use a completed historical range"
    );
    let mut sessions = Vec::new();
    let mut total_events = 0;
    for device in 0..devices {
        let mut events = Vec::new();
        let project = |minute: usize| {
            // These are synthetic labels, not real paths. The actual recorder
            // uses a per-install secret; deterministic IDs make this fixture reproducible.
            let seed = format!("synthetic-load/device-{device}-project-{}", minute / 15);
            Some(format!(
                "project:v1:{}",
                blake3::hash(seed.as_bytes()).to_hex()
            ))
        };
        events.push(Event::new(
            start as f64,
            None,
            Kind::Start {
                version: env!("CARGO_PKG_VERSION").into(),
                os: "synthetic".into(),
            },
        ));
        for minute in 0..minutes {
            let ts = (start + minute as i64 * 60) as f64;
            events.push(Event::new(
                ts,
                project(minute),
                Kind::Focus {
                    class: Class::Editor,
                },
            ));
            if minute % 10 == 0 {
                let session = format!("synthetic-{device}-{minute}");
                events.push(Event::new(
                    ts + 20.,
                    project(minute),
                    Kind::AgentStart {
                        session: session.clone(),
                    },
                ));
                events.push(Event::new(
                    ts + 45.,
                    project(minute),
                    Kind::ReplyDone {
                        session,
                        reply_words: 0,
                        tools: 1,
                        files_changed: 0,
                        model: None,
                    },
                ));
            }
            events.push(Event::new(
                ts + 60.,
                project(minute),
                Kind::Present {
                    input: Some("fffffffffffffff".into()),
                },
            ));
        }
        events.push(Event::new(
            (start + minutes as i64 * 60) as f64,
            project(minutes - 1),
            Kind::Idle {},
        ));
        events.sort_by(|a, b| a.ts.total_cmp(&b.ts));
        let mut head = GENESIS.to_string();
        for event in &mut events {
            event.seal(&head);
            head = event.hash.clone();
        }
        let mut requests = Vec::new();
        for (batch, rows) in events.chunks(batch_size).enumerate() {
            let filename = format!("device-{device}-batch-{batch}.json");
            fs::write(
                output.join(&filename),
                serde_json::to_vec(&json!({"events": rows}))?,
            )?;
            requests.push(json!({
                "name": "ingest", "method": "POST", "path": "/api/v1/events",
                "headers": {"Authorization": {"env": format!("PARALLAX_LOAD_TOKEN_{device}"), "prefix": "Bearer "}},
                "body_file": filename, "expected_status": [200]
            }));
        }
        total_events += events.len();
        sessions.push(json!({"id": format!("device-{device}"), "requests": requests}));
    }
    fs::write(
        output.join("workload.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": 1,
            "description": "Synthetic completed activity, fresh device tokens required. Not real user effort or accepted hours.",
            "sessions": sessions
        }))?,
    )?;
    fs::write(
        output.join("fixture.json"),
        serde_json::to_vec_pretty(&json!({
            "synthetic": true, "start": start, "minutes_per_device": minutes, "devices": devices,
            "events": total_events, "batch_size": batch_size,
            "device_hours": minutes as f64 * devices as f64 / 60.,
            "warning": "These are device-hours of synthetic observations, not credited human hours or bounty progress."
        }))?,
    )?;
    println!(
        "generated {total_events} synthetic events for {devices} devices in {}",
        output.display()
    );
    Ok(())
}
