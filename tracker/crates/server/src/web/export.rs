//! Streamed, so millions of events never sit in memory. Rows come from one repeatable-read snapshot.
//! Token hashes, sessions and keys are never selected.

use std::{future::Future, io, time::Duration};

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_util::{pin_mut, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use tokio_postgres::types::ToSql;
use tokio_postgres::IsolationLevel;

use crate::auth::SignedIn;
use crate::limits::{self, Bucket};
use crate::util::{now, Res};
use crate::St;

const CHUNK: usize = 64 * 1024;
/// Exports run at once, server-wide. Each holds one of the pool's connections until it is downloaded.
pub const EXPORTS: usize = 4;
/// A download slower than this is cut off, so a place and its connection always come back.
const WITHIN: Duration = Duration::from_secs(30 * 60);
const CLIENT_WRITE_TIMEOUT: Duration = Duration::from_secs(30);

struct Out {
    buf: String,
    tx: mpsc::Sender<Bytes>,
}

impl Out {
    async fn push(&mut self, s: &str) -> Result<()> {
        self.buf.push_str(s);
        if self.buf.len() >= CHUNK {
            self.flush().await?;
        }
        Ok(())
    }

    async fn flush(&mut self) -> Result<()> {
        if !self.buf.is_empty() {
            let b = Bytes::from(std::mem::take(&mut self.buf));
            tokio::time::timeout(CLIENT_WRITE_TIMEOUT, self.tx.send(b))
                .await
                .map_err(|_| anyhow::anyhow!("export client stopped reading"))?
                .map_err(|_| anyhow::anyhow!("client went away"))?;
        }
        Ok(())
    }
}

/// Each section: (key, query returning one json column, ordered).
const SECTIONS: &[(&str, &str)] = &[
    (
        "devices",
        "SELECT json_build_object('id', id, 'name', name, 'os', os, 'client_version', client_version, 'backends', backends,
            'anchor', anchor, 'head', head, 'clock_ahead_s', clock_ahead_s, 'event_count', event_count, 'created_at', created_at, 'last_seen_at', last_seen_at,
            'revoked_at', revoked_at) FROM devices WHERE user_id = $1 ORDER BY id",
    ),
    (
        "projects",
        "SELECT json_build_object('id', id, 'repo_url', repo_url, 'hidden', hidden, 'archived', archived, 'private_repo_url', private_repo_url, 'first_seen', first_seen, 'last_seen', last_seen)
         FROM projects WHERE user_id = $1 ORDER BY id",
    ),
    (
        "project_labels",
        "SELECT json_build_object('project', project, 'color', color, 'description', description, 'tags', tags, 'updated_at', updated_at)
         FROM project_labels WHERE user_id = $1 ORDER BY project",
    ),
    (
        "project_shares",
        // The address is left out, as a badge's is.
        "SELECT json_build_object('project', project, 'created_at', created_at) FROM project_shares WHERE user_id = $1 ORDER BY project",
    ),
    (
        "project_links",
        "SELECT json_build_object('from', from_id, 'to', to_id, 'source', source, 'at', at)
         FROM project_links WHERE user_id = $1 ORDER BY at, from_id, to_id",
    ),
    (
        "commits",
        "SELECT json_build_object('project', project, 'sha', sha, 'ts', ts, 'files', files, 'added', added, 'removed', removed, 'verified', verified)
         FROM commits WHERE user_id = $1 ORDER BY ts",
    ),
    (
        "days",
        "SELECT json_build_object('day', day, 'project', project, 'class', class, 'seconds', seconds)
         FROM user_days WHERE user_id = $1 ORDER BY day, project, class",
    ),
    (
        "spans",
        "SELECT json_build_object('device_id', device_id, 'start', start_ts, 'end', end_ts, 'project', project, 'class', class, 'rule', rule)
         FROM spans WHERE user_id = $1 ORDER BY start_ts",
    ),
    (
        "agent_runtime",
        "SELECT json_build_object('device_id', device_id, 'start', start_ts, 'end', end_ts, 'project', project)
         FROM agent_spans WHERE user_id = $1 ORDER BY start_ts",
    ),
    (
        "heartbeats",
        "SELECT json_build_object('time', time, 'project', project, 'language', language, 'editor', editor, 'branch', branch,
            'category', category, 'is_write', is_write) FROM heartbeats WHERE user_id = $1 ORDER BY time",
    ),
    (
        "token_hours",
        "SELECT json_build_object('device_id', device_id, 'hour', hour, 'harness', harness, 'model', model, 'project', project,
            'input', input, 'output', output, 'cache_read', cache_read, 'cache_write', cache_write, 'self_reported', self_reported)
         FROM token_hours WHERE user_id = $1 ORDER BY hour, device_id, harness, model, project",
    ),
    (
        "proof_requests",
        "SELECT json_build_object('id', id, 'device_id', device_id, 'reason', reason, 'start', start_ts, 'end', end_ts,
            'created_at', created_at, 'sent_at', sent_at, 'decision', decision, 'note', note, 'decided_at', decided_at)
         FROM proof_requests WHERE user_id = $1 ORDER BY id",
    ),
    (
        "submissions",
        // What a program sent in about the person, and what was decided. A held decision, reviewers, notes, picture
        // answers and checks nobody cited stay out.
        "SELECT json_build_object('program', p.name, 'title', s.title, 'description', s.description, 'repo_url', s.repo_url,
            'demo_url', s.demo_url, 'projects', s.projects, 'from', s.from_day, 'to', s.to_day,
            'status', CASE WHEN s.status IN ('second_look', 'ban_proposed') THEN 'waiting' ELSE s.status END,
            'claimed_secs', s.claimed_secs, 'counted_secs', s.counted_secs, 'approved_secs', s.approved_secs,
            'submitted_at', s.submitted_at,
            'decisions', (SELECT COALESCE(json_agg(json_build_object('at', d.decided_at, 'outcome', CASE WHEN d.outcome = 'ban' THEN 'rejected' ELSE d.outcome END,
                              'approved_secs', d.approved_secs, 'reasons', d.reasons, 'message', d.message, 'cuts', d.cuts,
                              'checks', (SELECT COALESCE(jsonb_agg(jsonb_build_object('title', c->'title', 'explanation', c->'explanation',
                                             'honest', c->'honest')), '[]') FROM jsonb_array_elements(d.checks) c)) ORDER BY d.id), '[]')
                          FROM submission_decisions d WHERE d.submission_id = s.id AND d.state IN ('final', 'reopened')),
            'appeals', (SELECT COALESCE(json_agg(json_build_object('at', a.at, 'text', a.body, 'answered_at', a.answered_at) ORDER BY a.id), '[]')
                        FROM submission_appeals a WHERE a.submission_id = s.id))
         FROM submissions s JOIN programs p ON p.id = s.program_id WHERE s.user_id = $1 ORDER BY s.id",
    ),
    (
        "program_bans",
        "SELECT json_build_object('program', p.name, 'message', b.message, 'at', b.at, 'until', b.until, 'lifted_at', b.lifted_at)
         FROM program_bans b JOIN programs p ON p.id = b.program_id WHERE b.user_id = $1 ORDER BY b.id",
    ),
    (
        "program_claims",
        // Each `file` is what `parallax verify-claim` reads. Claims for submissions to the old review desk are here too.
        "SELECT json_build_object('program', p.name, 'file', json_build_object('claim', c.body, 'hash', c.hash,
            'key_id', c.key_id, 'signature', c.sig, 'chains', c.chains))
         FROM claims c LEFT JOIN submissions s ON s.id = c.submission_id
         JOIN programs p ON p.id = COALESCE(c.program_id, s.program_id)
         WHERE COALESCE(c.user_id, s.user_id) = $1 ORDER BY c.id",
    ),
    (
        "connected_apps",
        "SELECT json_build_object('app', p.name, 'allowed', g.scopes,
            'connected_at', g.created_at, 'expires_at', g.expires_at, 'last_read_at', g.last_read_at, 'ended_at', g.revoked_at,
            'record_open', p.verified AND 'review' = ANY(g.scopes) AND g.review_terms >= 1)
         FROM app_grants g JOIN programs p ON p.id = g.program_id WHERE g.user_id = $1 ORDER BY g.id",
    ),
    (
        "goals",
        "SELECT json_build_object('period', period, 'project', project, 'languages', languages, 'days_off', days_off, 'target_seconds', target_secs, 'created_at', created_at)
         FROM goals WHERE user_id = $1 ORDER BY id",
    ),
    (
        "badges",
        "SELECT json_build_object('project', project, 'label', label, 'created_at', created_at) FROM badges WHERE user_id = $1 ORDER BY project",
    ),
    (
        "boards",
        // Friend boards the person is on. The invite code is left out, as other secrets are.
        "SELECT json_build_object('name', b.name, 'made_by_you', b.owner_id = $1, 'made_at', b.created_at, 'joined_at', m.joined_at)
         FROM board_members m JOIN boards b ON b.id = m.board_id WHERE m.user_id = $1 ORDER BY b.id",
    ),
    (
        "hackatime_imports",
        "SELECT json_build_object('day', day, 'project', project, 'seconds', seconds, 'source', source)
         FROM hackatime_days WHERE user_id = $1 ORDER BY day, project",
    ),
    (
        "slack_link",
        "SELECT json_build_object('team_id', team_id, 'slack_user_id', slack_user_id, 'daily_summary', daily, 'linked_at', linked_at)
         FROM slack_links WHERE user_id = $1",
    ),
    (
        "deleted_history",
        "SELECT json_build_object('kind', kind, 'project', project, 'start', start_ts, 'end', end_ts, 'deleted_at', at)
         FROM deleted_history WHERE user_id = $1 ORDER BY id",
    ),
    (
        "events",
        "SELECT json_build_object('device_id', e.device_id, 'seq', e.seq, 'received_at', e.received_at, 'event', e.body)
         FROM events e JOIN devices d ON d.id = e.device_id WHERE d.user_id = $1 ORDER BY e.device_id, e.seq",
    ),
];

async fn write(st: &St, user_id: i64, out: &mut Out) -> Result<()> {
    let mut c = st.pool.get().await?;
    let tx = c.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().await?;
    let profile: Value = tx
        .query_one(
            "SELECT json_build_object('id', id, 'username', username, 'display_name', display_name, 'email', email,
                'slack_id', slack_id, 'hca_id', hca_sub, 'verification_status', verification_status, 'ysws_eligible', ysws_eligible,
                'role', role, 'is_public', is_public, 'show_ai_tools', show_ai_tools, 'hide_projects', hide_projects, 'profile_project_details', profile_project_details, 'profile_projects', profile_projects, 'profile_languages', profile_languages, 'profile_activity', profile_activity, 'profile_streak', profile_streak, 'profile_links', profile_links, 'tokens_on', tokens_on, 'tokens_public', tokens_public, 'ai_plan_month_cents', ai_plan_month_cents, 'timezone', timezone, 'proof_since', proof_since, 'created_at', created_at)
             FROM users WHERE id = $1",
            &[&user_id],
        )
        .await?
        .get(0);
    out.push(&format!(
        "{{\"format\":\"parallax-export\",\"version\":1,\"exported_at\":{},\"profile\":{}",
        json!(now()),
        profile
    ))
    .await?;
    let params: [&(dyn ToSql + Sync); 1] = [&user_id];
    for (key, sql) in SECTIONS {
        out.push(&format!(",\"{key}\":[")).await?;
        let rows = tx.query_raw(*sql, params.iter().map(|p| *p as &dyn ToSql)).await?;
        pin_mut!(rows);
        let mut first = true;
        while let Some(row) = rows.next().await {
            let v: Value = row?.get(0);
            if !first {
                out.push(",").await?;
            }
            first = false;
            out.push(&v.to_string()).await?;
        }
        out.push("]").await?;
    }
    tx.commit().await?;
    out.push("}\n").await?;
    out.flush().await?;
    Ok(())
}

fn response_body(rx: mpsc::Receiver<Bytes>, status: oneshot::Receiver<io::Result<()>>) -> Body {
    let data = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|b| (Ok::<_, io::Error>(b), rx))
    });
    let end = futures_util::stream::once(status).filter_map(|result| async move {
        match result {
            Ok(Ok(())) => None,
            Ok(Err(err)) => Some(Err(err)),
            Err(_) => Some(Err(io::Error::other("export stopped"))),
        }
    });
    Body::from_stream(data.chain(end))
}

async fn within(deadline: Duration, work: impl Future<Output = Result<()>>) -> Result<()> {
    tokio::time::timeout(deadline, work).await.unwrap_or_else(|_| Err(anyhow::anyhow!("export took too long")))
}

pub async fn export(State(st): State<St>, SignedIn(s): SignedIn) -> Res<Response> {
    // Before the rate limit, so being told to wait doesn't use up one of the few exports allowed.
    let Some(slot) = st.exports.try_enter(s.user.id) else {
        return Err(limits::too_many(60));
    };
    limits::check(&st, Bucket::Export, &s.user.id.to_string())?;
    let (tx, rx) = mpsc::channel::<Bytes>(8);
    let (done, status) = oneshot::channel();
    let user_id = s.user.id;
    let task_st = st.clone();
    tokio::spawn(async move {
        let mut out = Out { buf: String::new(), tx };
        let result = within(WITHIN, write(&task_st, user_id, &mut out)).await.map_err(|e| {
            tracing::warn!(error = format!("{e:#}"), "export stopped");
            io::Error::other("export stopped")
        });
        drop(slot);
        let _ = done.send(result);
    });
    let filename = format!("attachment; filename=\"parallax-{}.json\"", s.user.username);
    Ok((
        [
            (header::CONTENT_TYPE, "application/json".to_string()),
            (header::CONTENT_DISPOSITION, filename),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        response_body(rx, status),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_export_past_its_deadline_is_stopped() {
        assert!(within(Duration::from_millis(10), std::future::pending()).await.is_err());
        assert!(within(Duration::from_secs(5), async { Ok(()) }).await.is_ok());
    }

    #[tokio::test]
    async fn a_producer_error_is_not_a_clean_end_of_stream() {
        let (tx, rx) = mpsc::channel(1);
        let (done, status) = oneshot::channel();
        tx.send(Bytes::from_static(b"{")).await.unwrap();
        drop(tx);
        done.send(Err(io::Error::other("writer failed"))).unwrap();
        assert!(axum::body::to_bytes(response_body(rx, status), 16).await.is_err());
    }

    #[tokio::test]
    async fn a_complete_export_finishes_normally() {
        let (tx, rx) = mpsc::channel(1);
        let (done, status) = oneshot::channel();
        tx.send(Bytes::from_static(b"{}")).await.unwrap();
        drop(tx);
        done.send(Ok(())).unwrap();
        assert_eq!(
            axum::body::to_bytes(response_body(rx, status), 16).await.unwrap(),
            Bytes::from_static(b"{}")
        );
    }
}
