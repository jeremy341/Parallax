//! The reviewers' side: the queue, claiming, one submission with everything about it, notes, and the proof pictures of
//! its dates. A submission the viewer may not see reads as not there, their own included.

use std::collections::HashMap;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio_postgres::GenericClient;

use super::checks::{self, RepoFacts};
use super::decide::{had_part, hold, taken};
use super::{
    body, claim_view, conflict, ms, needed, not_found, record, refuse, reply, run, time, viewed, Decision, Event, Sub, Viewer,
    select, CLAIM_MINUTES, NOTE_MAX,
};
use crate::aliases::{self, canon_commits, canon_projects};
use crate::auth::MaybeSignedIn;
use crate::util::{err, now, Res};
use crate::{audit, proof, web, St};

const QUEUE_LISTED: i64 = 200;
const DONE_LISTED: i64 = 50;
const STRETCHES_SHOWN: usize = 500;
const COMMITS_SHOWN: i64 = 200;
const REQUESTS_SHOWN: i64 = 100;
const OTHERS_SHOWN: i64 = 30;

const OPEN_APPEAL: &str = "EXISTS (SELECT 1 FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL)";

/// The rows one tab of the queue holds. `$1` is the viewer.
fn tab(show: &str) -> Res<String> {
    Ok(match show {
        "waiting" => "s.status = 'waiting'".into(),
        "second_look" => "s.status = 'second_look'".into(),
        "appeal" => OPEN_APPEAL.into(),
        "mine" => "s.claimed_by = $1 AND s.claim_until > now()".into(),
        "done" => format!("s.status IN ('approved', 'rejected', 'changes', 'withdrawn') AND NOT {OPEN_APPEAL}"),
        _ => return Err(refuse("There is no such list.")),
    })
}

/// What the viewer may see. `$1` viewer, `$2` whether they see every program, `$3` their programs, `$4` a filter.
const VISIBLE: &str = "s.user_id <> $1 AND ($2 OR s.program_id = ANY($3)) AND ($4::text IS NULL OR p.slug = $4)";

#[derive(Deserialize)]
pub struct QueueQ {
    program: Option<String>,
    show: Option<String>,
}

async fn queue_body(st: &St, viewer: Viewer, q: QueueQ) -> Res<Value> {
    let show = q.show.as_deref().unwrap_or("waiting");
    let wanted = tab(show)?;
    let program = q.program.filter(|p| !p.is_empty());
    let c = st.pool.get().await?;
    let programs: Vec<Value> = c
        .query(
            "SELECT slug, name FROM programs p WHERE CASE WHEN $1 THEN p.open OR EXISTS (SELECT 1 FROM submissions s WHERE s.program_id = p.id)
                 ELSE p.id = ANY($2) END ORDER BY name, slug",
            &[&viewer.staff, &viewer.programs],
        )
        .await?
        .iter()
        .map(|r| json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1) }))
        .collect();
    let count = |show: &str| tab(show).map(|t| format!("count(*) FILTER (WHERE {t})"));
    let counts = c
        .query_one(
            &format!(
                "SELECT {}, {}, {}, {} FROM submissions s JOIN programs p ON p.id = s.program_id WHERE {VISIBLE}",
                count("waiting")?, count("second_look")?, count("appeal")?, count("mine")?
            ),
            &[&viewer.id, &viewer.staff, &viewer.programs, &program],
        )
        .await?;
    let (order, limit) = match show {
        "done" => ("updated DESC", DONE_LISTED),
        "appeal" => ("appeal_at, s.id", QUEUE_LISTED),
        _ => ("submitted_at, s.id", QUEUE_LISTED),
    };
    // `$1` is in VISIBLE as well as in the "mine" tab.
    let found: Vec<Sub> = c
        .query(
            &format!("{} WHERE {VISIBLE} AND {wanted} ORDER BY {order} LIMIT $5", select(false)),
            &[&viewer.id, &viewer.staff, &viewer.programs, &program, &limit],
        )
        .await?
        .iter()
        .map(Sub::read)
        .collect();
    let oldest = found.iter().map(|s| s.appeal.as_ref().map_or(s.submitted_at, |a| a.at)).min_by(f64::total_cmp);
    let rows: Vec<Value> = found
        .iter()
        .map(|sub| {
            let mut row = sub.row(true);
            row["username"] = json!(sub.username);
            row["name"] = json!(sub.name);
            row["round"] = json!(sub.round);
            let shown = |level: &str| sub.checks.iter().filter(|c| c.level == level).filter_map(|c| c.limited(viewer.limit())).count();
            row["notices"] = json!(shown("notice"));
            row["infos"] = json!(shown("info"));
            row["claim"] = claim_view(sub, viewer.id);
            row["appeal"] = json!(sub.appeal.is_some());
            row
        })
        .collect();
    Ok(json!({
        "programs": programs,
        "counts": { "waiting": counts.get::<_, i64>(0), "second_look": counts.get::<_, i64>(1),
                    "appeal": counts.get::<_, i64>(2), "mine": counts.get::<_, i64>(3) },
        "oldest_ms": if show == "done" { None } else { oldest.map(ms) },
        "rows": rows,
    }))
}

pub async fn queue(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<QueueQ>) -> Response {
    reply(async { queue_body(&st, Viewer::of(&st, s).await?, q).await }.await)
}

#[derive(Deserialize)]
struct NextForm {
    program: Option<String>,
    show: Option<String>,
}

async fn next_body(st: &St, viewer: Viewer, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: NextForm = body(&viewer.session, form)?;
    let show = f.show.as_deref().unwrap_or("waiting");
    // Only what this viewer could decide: not their own first opinion again.
    let able = match show {
        "waiting" => "TRUE",
        "second_look" => "NOT EXISTS (SELECT 1 FROM submission_decisions d WHERE d.submission_id = s.id AND d.state = 'held' AND d.decided_by = $1)",
        "appeal" => "NOT EXISTS (SELECT 1 FROM submission_decisions d
                     WHERE d.submission_id = s.id AND d.round = s.round AND (d.decided_by = $1 OR d.confirmed_by = $1))",
        "mine" => "TRUE",
        _ => return Err(refuse("There is no such list.")),
    };
    let wanted = tab(show)?;
    let program = f.program.filter(|p| !p.is_empty());
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let row = tx
        .query_opt(
            &format!(
                "SELECT s.id FROM submissions s JOIN programs p ON p.id = s.program_id
                 WHERE {VISIBLE} AND {wanted} AND {able} AND (s.claim_until IS NULL OR s.claim_until <= now() OR s.claimed_by IS NULL OR s.claimed_by = $1)
                 ORDER BY s.submitted_at, s.id LIMIT 1 FOR UPDATE OF s SKIP LOCKED"
            ),
            &[&viewer.id, &viewer.staff, &viewer.programs, &program],
        )
        .await?;
    let id: Option<i64> = row.map(|r| r.get(0));
    if let Some(id) = id {
        set_claim(&tx, id, viewer.id).await?;
    }
    tx.commit().await?;
    Ok(json!({ "id": id }))
}

pub async fn next(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, form: Result<Json<Value>, JsonRejection>) -> Response {
    reply(async { next_body(&st, Viewer::of(&st, s).await?, form).await }.await)
}

async fn set_claim(tx: &tokio_postgres::Transaction<'_>, id: i64, viewer: i64) -> Res<()> {
    tx.execute(
        "UPDATE submissions SET claimed_by = $2, claim_until = now() + make_interval(mins => $3) WHERE id = $1",
        &[&id, &viewer, &CLAIM_MINUTES],
    )
    .await?;
    Ok(())
}

/// Whether there is something for this viewer to decide or confirm.
async fn actionable(c: &impl GenericClient, sub: &Sub, viewer: i64) -> Res<bool> {
    if sub.appeal.is_some() {
        return Ok(!had_part(c, sub, viewer).await?);
    }
    Ok(match sub.status.as_str() {
        "waiting" => true,
        "second_look" => Decision::latest(c, sub.id, sub.round, &["held"]).await?.is_some_and(|d| d.decided_by != Some(viewer)),
        _ => false,
    })
}

#[derive(Deserialize)]
struct ClaimForm {
    #[serde(default)]
    take_over: bool,
}

async fn claim_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: ClaimForm = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = Sub::lock(&tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    if !actionable(&*tx, &sub, viewer.id).await? {
        return Err(conflict("There is nothing for you to decide here."));
    }
    if viewer.claimed_by_another(&sub) {
        if !f.take_over {
            return Err(taken(&sub));
        }
        let text = format!("Took over from {}", sub.claimed_name.as_deref().unwrap_or("another reviewer"));
        record(&tx, id, Some(viewer.id), Event { by: "reviewer", text, mine: None, detail: None }).await?;
        audit::log(&tx, Some(viewer.id), "submission.take_over", Some(sub.user_id), json!({ "submission": id })).await?;
    }
    set_claim(&tx, id, viewer.id).await?;
    let sub = Sub::load(&*tx, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(json!({ "claim": claim_view(&sub, viewer.id) }))
}

pub async fn claim(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { claim_body(&st, Viewer::of(&st, s).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct Nothing {}

async fn release_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let _: Nothing = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    Sub::lock(&tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    tx.execute("UPDATE submissions SET claimed_by = NULL, claim_until = NULL WHERE id = $1 AND claimed_by = $2", &[&id, &viewer.id]).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn release(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { release_body(&st, Viewer::of(&st, s).await?, id, form).await }.await)
}

/// The `Workspace` shape.
async fn workspace_body(st: &St, viewer: Viewer, id: i64) -> Res<Value> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = Sub::load(&*tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    viewed(&tx, viewer.id, &sub).await?;
    tx.commit().await?;

    let map = aliases::map(&c, sub.user_id).await?;
    let sub = sub.merged(&map);
    let person = c
        .query_one(
            "SELECT extract(epoch FROM created_at)::float8, proof_since IS NOT NULL,
                    (SELECT count(*) FROM devices d WHERE d.user_id = u.id AND d.revoked_at IS NULL)
             FROM users u WHERE id = $1",
            &[&sub.user_id],
        )
        .await?;

    let (_, sent_end) = sub.until_sent();
    let counted = time::counted(&**c, sub.user_id, &sub.projects, sub.until_sent()).await?;
    let counted_now = time::secs(&time::without(&counted, &time::taken(&**c, sub.user_id, sub.id).await?));
    let days = time::by_day(sub.tz, &sub.stretches);
    let mut kinds: std::collections::BTreeMap<&str, f64> = Default::default();
    for s in &sub.stretches {
        *kinds.entry(&s.kind).or_default() += s.end - s.start;
    }
    let kind_list = |kinds: &mut dyn Iterator<Item = (&str, f64)>| {
        kinds.map(|(kind, secs)| json!({ "kind": kind, "secs": secs.floor() as i64 })).collect::<Vec<_>>()
    };
    let day_list: Vec<Value> = days
        .iter()
        .map(|(day, (secs, kinds))| {
            json!({ "day": day.to_string(), "secs": secs.floor() as i64, "kinds": kind_list(&mut kinds.iter().map(|k| (k.0.as_str(), *k.1))) })
        })
        .collect();
    let stretches: Vec<Value> = sub
        .stretches
        .iter()
        .take(STRETCHES_SHOWN)
        .map(|s| json!({ "start_ms": ms(s.start), "end_ms": ms(s.end), "kind": s.kind, "project": s.project }))
        .collect();

    let urls: HashMap<String, String> = c
        .query(
            concat!("SELECT id, repo_url FROM ", canon_projects!(), " p WHERE id = ANY($2) AND repo_url IS NOT NULL"),
            &[&sub.user_id, &sub.projects],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let on_github: Map<String, Value> = sub.github["commits"].as_object().cloned().unwrap_or_default();
    let rows = c
        .query(
            concat!("SELECT sha, ts, project, files, added, removed, count(*) OVER () FROM ", canon_commits!(),
                    " c WHERE ts >= $2 AND ts < $3 AND project = ANY($4) ORDER BY ts DESC, sha LIMIT $5"),
            &[&sub.user_id, &sub.start, &sent_end, &sub.projects, &COMMITS_SHOWN],
        )
        .await?;
    let commits_more = rows.first().map_or(0, |r| r.get::<_, i64>(6) - rows.len() as i64);
    let commits: Vec<Value> = rows
        .iter()
        .map(|r| {
            let (sha, project): (&str, &str) = (r.get(0), r.get(2));
            let url = urls.get(project).filter(|u| u.starts_with("https://github.com/")).map(|u| format!("{u}/commit/{sha}"));
            json!({
                "sha": sha, "at_ms": ms(r.get(1)), "project": project, "files": r.get::<_, i32>(3),
                "added": r.get::<_, i32>(4), "removed": r.get::<_, i32>(5), "url": url,
                "github": on_github.get(&format!("{project} {sha}")),
            })
        })
        .collect();

    let repos: Vec<RepoFacts> = serde_json::from_value(sub.github["repos"].clone()).unwrap_or_default();
    let repos: Vec<Value> = repos
        .iter()
        .map(|r| {
            json!({ "url": r.url, "error": r.error, "fork_of": r.fork_of, "created_ms": r.created_ms, "readme": r.readme,
                    "matched": r.matched, "differ": r.differ, "missing": r.missing, "unseen": r.unseen })
        })
        .collect();

    let clock = now();
    let requests: Vec<Value> = c
        .query(
            "SELECT r.id, r.reason, r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, r.decision, r.note, r.purged_at IS NOT NULL,
                    CASE WHEN r.sent_at IS NOT NULL AND r.purged_at IS NULL THEN
                        (SELECT array_agg(p.at_ms ORDER BY p.at_ms) FROM proof_pictures p WHERE p.request_id = r.id) END
             FROM proof_requests r WHERE r.user_id = $1 AND r.start_ts < $3 AND r.end_ts > $2 ORDER BY r.start_ts LIMIT $4",
            &[&sub.user_id, &sub.start, &sent_end, &REQUESTS_SHOWN],
        )
        .await?
        .iter()
        .map(|r| {
            let mut pictures: Vec<i64> = r.get::<_, Option<Vec<i64>>>(9).unwrap_or_default();
            if sub.status == "withdrawn" {
                pictures.clear();
            }
            json!({
                "id": r.get::<_, i64>(0), "why": proof::explain(r.get(1)), "start_ms": ms(r.get(2)), "end_ms": ms(r.get(3)),
                "status": proof::status(r.get(5), r.get(6), r.get(8), r.get(4), clock), "note": r.get::<_, Option<&str>>(7),
                "covered_secs": web::proof::covered_secs(&pictures), "pictures": pictures,
            })
        })
        .collect();

    let others: Vec<Value> = c
        .query(
            "SELECT s.id, p.slug, p.name, s.title, s.status, extract(epoch FROM s.submitted_at)::float8, s.approved_secs,
                    s.repo_key = $5, u.username
             FROM submissions s JOIN programs p ON p.id = s.program_id JOIN users u ON u.id = s.user_id
             WHERE s.id <> $4 AND s.user_id <> $1 AND ($2 OR s.program_id = ANY($3)) AND (s.user_id = $6 OR s.repo_key = $5)
             ORDER BY s.id DESC LIMIT $7",
            &[&viewer.id, &viewer.staff, &viewer.programs, &sub.id, &sub.repo_key, &sub.user_id, &OTHERS_SHOWN],
        )
        .await?
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, i64>(0), "program": { "slug": r.get::<_, &str>(1), "name": r.get::<_, &str>(2) },
                "title": r.get::<_, &str>(3), "status": r.get::<_, &str>(4), "submitted_ms": ms(r.get(5)),
                "approved_secs": r.get::<_, Option<i64>>(6), "same_repo": r.get::<_, bool>(7), "username": r.get::<_, &str>(8),
            })
        })
        .collect();

    let notes: Vec<Value> = c
        .query(
            "SELECT extract(epoch FROM n.created_at)::float8, u.username, n.body FROM submission_notes n
             LEFT JOIN users u ON u.id = n.author_id WHERE n.submission_id = $1 ORDER BY n.id",
            &[&id],
        )
        .await?
        .iter()
        .map(|r| json!({ "at_ms": ms(r.get(0)), "by": r.get::<_, Option<&str>>(1).unwrap_or("deleted account"), "text": r.get::<_, &str>(2) }))
        .collect();
    let history: Vec<Value> = c
        .query(
            "SELECT extract(epoch FROM e.at)::float8, e.by_role, u.username, e.text, e.detail FROM submission_events e
             LEFT JOIN users u ON u.id = e.actor_id WHERE e.submission_id = $1 ORDER BY e.id",
            &[&id],
        )
        .await?
        .iter()
        .map(|r| {
            let by = r.get::<_, Option<&str>>(2).unwrap_or(r.get(1));
            json!({ "at_ms": ms(r.get(0)), "by": by, "text": r.get::<_, &str>(3), "detail": r.get::<_, Option<&str>>(4) })
        })
        .collect();

    let checks: Vec<checks::Check> = sub.checks.iter().filter_map(|c| c.limited(viewer.limit())).collect();
    // A check this viewer is shown nothing of reads as clear, so it does not say that there is something elsewhere.
    let mut clear: Vec<&str> = sub.clear.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    clear.extend(sub.checks.iter().filter(|c| c.limited(viewer.limit()).is_none()).map(|c| c.id.as_str()));
    clear.sort_by_key(|id| checks::place(id));
    let names: Option<HashMap<i64, String>> = if viewer.staff {
        let others: Vec<i64> = checks.iter().flat_map(|c| &c.evidence).filter_map(|e| e.who).collect();
        let found = c.query("SELECT id, username FROM users WHERE id = ANY($1)", &[&others]).await?;
        Some(found.iter().map(|r| (r.get(0), r.get(1))).collect())
    } else {
        None
    };

    let decision = Decision::latest(&**c, id, sub.round, &["final"]).await?;
    let held = match sub.status.as_str() {
        "second_look" => Decision::latest(&**c, id, sub.round, &["held"]).await?,
        _ => None,
    };
    let held = held.map(|d| {
        let mut view = d.view(viewer.limit());
        view["by"] = json!(d.decided_name);
        view["note"] = json!(d.note);
        view
    });

    let able = actionable(&**c, &sub, viewer.id).await?;
    let free = able && !viewer.claimed_by_another(&sub);
    let second = sub.status == "second_look";
    let can = json!({
        "claim": able,
        "decide": free && !second,
        "second": free && second,
        "reopen": viewer.admin && matches!(sub.status.as_str(), "approved" | "rejected" | "changes"),
    });

    let mut out = sub.row(true);
    let Value::Object(more) = json!({
        "description": sub.description, "repo_url": sub.repo_url, "demo_url": sub.demo_url, "projects": sub.projects,
        "from": sub.from.to_string(), "to": sub.to.to_string(), "start_ms": ms(sub.start), "end_ms": ms(sub.end),
        "round": sub.round, "version": sub.version,
        "person": {
            "username": sub.username, "name": sub.name, "trust": viewer.staff.then_some(&sub.trust), "timezone": sub.tz.name(),
            "joined_ms": ms(person.get(0)), "computers": person.get::<_, i64>(2), "site_reviewer_link": viewer.staff,
        },
        "claim": claim_view(&sub, viewer.id),
        "counted_secs": sub.counted, "counted_now_secs": counted_now, "agent_secs": sub.agent, "input_secs": sub.input,
        "kinds": kind_list(&mut kinds.iter().map(|k| (*k.0, *k.1))),
        "days": day_list,
        "stretches": stretches, "stretches_more": sub.stretches.len().saturating_sub(STRETCHES_SHOWN),
        "commits": commits, "commits_more": commits_more,
        "github": { "state": sub.github_state, "repos": repos },
        "checks": checks.iter().map(|c| c.shown(names.as_ref())).collect::<Vec<_>>(),
        "clear": clear.iter().map(|id| json!({ "id": id, "title": checks::title(id) })).collect::<Vec<_>>(),
        "checked_ms": sub.checked_at.map(ms),
        "proof": { "on": st.config.proof_dir.is_some() && person.get::<_, bool>(1), "requests": requests },
        "others": others, "notes": notes, "history": history,
        "decision": decision.as_ref().map(|d| d.view(viewer.limit())),
        "held": held,
        "appeal": sub.appeal.as_ref().map(|a| json!({ "at_ms": ms(a.at), "text": a.text })),
        "second_look": sub.second_look,
        "can": can,
    }) else {
        return Ok(out);
    };
    if let Value::Object(row) = &mut out {
        row.extend(more);
    }
    Ok(out)
}

pub async fn workspace(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<i64>) -> Response {
    reply(async { workspace_body(&st, Viewer::of(&st, s).await?, id).await }.await)
}

#[derive(Deserialize)]
struct NoteForm {
    body: String,
}

async fn note_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: NoteForm = body(&viewer.session, form)?;
    let words = needed(&f.body, NOTE_MAX, "note")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = Sub::lock(&tx, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    tx.execute("INSERT INTO submission_notes (submission_id, author_id, body) VALUES ($1, $2, $3)", &[&id, &viewer.id, &words]).await?;
    audit::log(&tx, Some(viewer.id), "submission.note", Some(sub.user_id), json!({ "submission": id })).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn note(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { note_body(&st, Viewer::of(&st, s).await?, id, form).await }.await)
}

async fn recheck_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let _: Nothing = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = hold(&tx, &viewer, id, None).await?;
    if !sub.live() {
        return Err(conflict("A decided submission keeps the checks it was decided on."));
    }
    let github = if st.config.github_token.is_some() { "waiting" } else { "off" };
    tx.execute("UPDATE submissions SET github_state = $2, github_tries = 0, github_next = now() WHERE id = $1", &[&id, &github]).await?;
    record(&tx, id, Some(viewer.id), Event { by: "reviewer", text: "Ran the checks again".into(), mine: None, detail: None }).await?;
    tx.commit().await?;
    drop(c);
    run::run(st, id).await?;
    Ok(json!({ "saved": true }))
}

pub async fn recheck(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(id): Path<i64>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { recheck_body(&st, Viewer::of(&st, s).await?, id, form).await }.await)
}

/// The submission, as long as this proof request is about minutes inside its dates that start before it was sent.
async fn covering(st: &St, viewer: &Viewer, id: i64, request: i64) -> Res<Sub> {
    let c = st.pool.get().await?;
    let sub = Sub::load(&**c, id).await?.filter(|s| viewer.may(s)).ok_or_else(not_found)?;
    c.query_opt(
        "SELECT 1 FROM proof_requests WHERE id = $1 AND user_id = $2 AND start_ts < $4 AND end_ts > $3",
        &[&request, &sub.user_id, &sub.start, &sub.until_sent().1],
    )
    .await?
    .ok_or_else(not_found)?;
    Ok(sub)
}

async fn picture_body(st: &St, viewer: Viewer, id: i64, request: i64, at_ms: i64) -> Res<Response> {
    let sub = covering(st, &viewer, id, request).await?;
    if sub.status == "withdrawn" {
        return Err(not_found());
    }
    let picture = web::proof::serve(st, viewer.id, request, at_ms).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    viewed(&tx, viewer.id, &sub).await?;
    tx.commit().await?;
    Ok(picture)
}

pub async fn picture(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((id, request, at_ms)): Path<(i64, i64, i64)>,
) -> Response {
    match async { picture_body(&st, Viewer::of(&st, s).await?, id, request, at_ms).await }.await {
        Ok(picture) => picture,
        Err(e) => (e.status, Json(e.body)).into_response(),
    }
}

#[derive(Deserialize)]
struct ProofForm {
    decision: String,
    #[serde(default)]
    note: String,
}

async fn answer_body(st: &St, viewer: Viewer, id: i64, request: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: ProofForm = body(&viewer.session, form)?;
    if !covering(st, &viewer, id, request).await?.live() {
        return Err(conflict("This submission is no longer waiting for an answer."));
    }
    web::proof::answer(st, viewer.id, request, &f.decision, &f.note, false).await.map_err(|e| match e.body["error"].as_str() {
        Some("internal") | None => e,
        Some(message) => err(e.status, &format!("{}.", capitalised(message))),
    })?;
    // The answer is saved; checks that fail to run here can be run again from the page.
    if let Err(e) = run::run(st, id).await {
        tracing::warn!(id, error = %e.body, "submission checks failed");
    }
    Ok(json!({ "saved": true }))
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

pub async fn answer_proof(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((id, request)): Path<(i64, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { answer_body(&st, Viewer::of(&st, s).await?, id, request, form).await }.await)
}
