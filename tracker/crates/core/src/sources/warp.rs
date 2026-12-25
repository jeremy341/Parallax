use std::path::PathBuf;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};

use super::{Found, Source};
use super::quiet::Quiet;
use crate::event::Kind;
use crate::{prompt_shape, prompt_stats};

// Warp keeps its agent queries in one SQLite table. Each row is one prompt the person sent: `input` is a JSON list of items,
// and the text of each `{"Query": {"text": ...}}` item is what they typed. `start_ts` is UTC (checked against the database's
// file times on Windows). Only the prompts are read: the table has no file paths for edits, and the conversation's own record
// only counts files changed.
// Verified on Windows only (AppDataocal); the other systems use other data folders and are not checked.
pub fn default_db() -> PathBuf {
    dirs::data_local_dir().unwrap_or_default().join("warp").join("Warp").join("data").join("warp.sqlite")
}

fn prompt_text(input: &str) -> Option<String> {
    let items: Vec<Value> = serde_json::from_str(input).ok()?;
    let parts: Vec<&str> = items.iter().filter_map(|i| i.pointer("/Query/text").and_then(Value::as_str)).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn seconds(start: &str) -> Option<f64> {
    let t = chrono::NaiveDateTime::parse_from_str(start, "%Y-%m-%d %H:%M:%S%.f").ok()?;
    Some(t.and_utc().timestamp_millis() as f64 / 1000.0)
}

pub struct Warp {
    db: PathBuf,
    // The last row id read. None until the first successful poll, which only records where the table ends.
    last: Option<i64>,
    quiet: Quiet,
}

impl Warp {
    pub fn new(db: PathBuf) -> Warp {
        Warp { db, last: None, quiet: Quiet::default() }
    }

    fn open(&self) -> Option<Connection> {
        if !self.db.exists() {
            return None;
        }
        let conn = Connection::open_with_flags(&self.db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
        conn.busy_timeout(Duration::from_millis(250)).ok()?;
        Some(conn)
    }
}

impl Source for Warp {
    fn name(&self) -> &'static str {
        "warp"
    }

    fn poll(&mut self) -> Vec<Found> {
        let Some(pending) = self.quiet.check(&self.db) else { return Vec::new() };
        let Some(conn) = self.open() else { return Vec::new() };
        let Some(last) = self.last else {
            if let Ok(max) = conn.query_row("SELECT COALESCE(MAX(id), 0) FROM ai_queries", [], |r| r.get::<_, i64>(0)) {
                self.last = Some(max);
            }
            return Vec::new();
        };
        let Ok(mut stmt) = conn
            .prepare("SELECT id, conversation_id, start_ts, input, working_directory, model_id FROM ai_queries WHERE id > ?1 ORDER BY id")
        else {
            return Vec::new();
        };
        let rows = stmt.query_map([last], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
            ))
        });
        let Ok(rows) = rows else { return Vec::new() };
        let mut out = Vec::new();
        let mut newest = last;
        let mut all = true;
        for row in rows {
            let Ok((id, session, start, input, cwd, model)) = row else {
                all = false;
                continue;
            };
            newest = newest.max(id);
            let (Some(text), Some(ts)) = (prompt_text(&input), seconds(&start)) else { continue };
            let (words, pasted) = prompt_stats(&text);
            if words == 0 {
                continue;
            }
            out.push(Found {
                ts,
                cwd: cwd.filter(|c| !c.is_empty()).map(PathBuf::from),
                kind: Kind::Prompt {
                    words,
                    pasted,
                    model: (!model.is_empty()).then_some(model),
                    session,
                    shape: Some(prompt_shape(&text)),
                    version: None,
                    via: None,
                },
            });
        }
        self.last = Some(newest);
        if all {
            self.quiet.done(pending);
        }
        out
    }

    fn state(&self) -> Value {
        json!({ "last": self.last })
    }

    fn restore(&mut self, state: &Value) {
        self.last = state.get("last").and_then(Value::as_i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HISTORY: &str = include_str!("../../tests/fixtures/warp/ai_queries_history.sql");
    const NEW_ROWS: &str = include_str!("../../tests/fixtures/warp/ai_queries_new.sql");

    #[test]
    fn fixture_input_gives_the_typed_text_and_the_utc_time() {
        assert_eq!(prompt_text(r#"[{"Query":{"text":"one"}},{"Query":{"text":"two"}}]"#).as_deref(), Some("one\ntwo"));
        assert_eq!(prompt_text(r#"[{"Other":{}}]"#), None);
        assert_eq!(seconds("2026-09-04 14:20:49.882451500"), Some(1788531649.882));
    }

    #[test]
    fn reads_only_rows_added_after_the_first_poll() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("parallax-warp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let db = dir.join("warp.sqlite");
        fs::create_dir_all(&dir).unwrap();
        Connection::open(&db).unwrap().execute_batch(HISTORY).unwrap();

        let mut src = Warp::new(db.clone());
        assert!(src.poll().is_empty(), "the first poll only records where the table ends");

        Connection::open(&db).unwrap().execute_batch(NEW_ROWS).unwrap();
        let out = src.poll();
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(
            matches!(&out[0].kind, Kind::Prompt { words: 8, session, model: Some(m), .. } if session == "conv-1" && m == "example-model")
        );
        assert_eq!(out[0].cwd.as_deref(), Some(std::path::Path::new("/home/dev/demo")));
        assert!(matches!(&out[1].kind, Kind::Prompt { words: 7, session, model: None, .. } if session == "conv-2"));
        assert_eq!(out[1].cwd, None);
        assert!(src.poll().is_empty());

        let state = src.state();
        let mut again = Warp::new(db.clone());
        again.restore(&state);
        assert!(again.poll().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
