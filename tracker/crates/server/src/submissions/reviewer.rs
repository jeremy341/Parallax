//! The reviewers' side: the queue, claiming, one submission with everything about it, notes, and the proof pictures of
//! its dates. A submission the viewer may not see reads as not there, their own included.

use std::collections::HashMap;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio_postgres::GenericClient;

use super::checks::{self, RepoFacts};
use super::claims;
use super::decide::{locked, taken, DROPPED_BAN, PROPOSED_BAN, SENT_BACK};
use super::rules::{self, may, Act};
use super::{
    body, claim_view, conflict, ms, needed, not_found, record, refuse, reply, run, select, time, viewed, Decision, Sub, Viewer,
    CLAIM_MINUTES, CONNECTED, LIVE, NOTE_MAX, OVERLAPS,
};
use super::{spans, visible_commits};
use crate::api::stats::carved;
use crate::auth::MaybeSignedIn;
use crate::environment;
use crate::receipts;
use crate::util::{err, now, Res};
use crate::web::forms;
use crate::{audit, connections, proof, web, St};

const PAGE: i64 = 15;
const PAGE_MAX: i64 = 100;
const STRETCHES_SHOWN: usize = 500;
const COMMITS_SHOWN: i64 = 200;
const REQUESTS_SHOWN: i64 = 100;
const OTHERS_SHOWN: i64 = 30;

const OPEN_APPEAL: &str = "EXISTS (SELECT 1 FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL)";

const PROPOSED: &str = "EXISTS (SELECT 1 FROM submission_decisions d
    WHERE d.submission_id = s.id AND d.round = s.round AND d.state = 'held' AND d.outcome = 'ban')";

/// A request for a fraud review of the current round that no score has answered.
const ASKED: &str = "COALESCE((SELECT f.kind = 'ask' AND NOT f.closed FROM submission_fraud f
    WHERE f.submission_id = s.id AND f.round = s.round ORDER BY f.id DESC LIMIT 1), FALSE)";

/// The rows one tab of the queue holds. `$1` is the viewer.
fn tab(show: &str) -> Res<String> {
    Ok(match show {
        "waiting" => "s.status = 'waiting'".into(),
        "second_look" => "s.status = 'second_look'".into(),
        // Also one the program withdrew meanwhile: a lead still has to decide the proposal.
        "ban_proposed" => PROPOSED.into(),
        // Everything still waiting that has a notice to look at, a request for a fraud review or a score.
        "fraud" => format!(
            "{LIVE} AND (EXISTS (SELECT 1 FROM submission_fraud f WHERE f.submission_id = s.id) OR ({CONNECTED} AND {NOTICE}))"
        ),
        "appeal" => OPEN_APPEAL.into(),
        "mine" => "s.claimed_by = $1 AND s.claim_until > now()".into(),
        "done" => format!("s.status IN ('approved', 'rejected', 'changes', 'withdrawn') AND NOT {OPEN_APPEAL} AND NOT {PROPOSED}"),
        _ => return Err(refuse("There is no such list.")),
    })
}

/// What the viewer may see: their program's, never their own. `$1` viewer, `$2` program, `$3` a search.
const VISIBLE: &str = "s.user_id <> $1 AND s.program_id = $2 AND ($3::text IS NULL OR s.title ILIKE $3 OR s.external_id ILIKE $3
    OR EXISTS (SELECT 1 FROM users n WHERE n.id = s.user_id AND n.username ILIKE $3))";

/// The page asked for and its size. A page past the last one is the last one.
pub(super) fn paging(q: &HashMap<String, String>, total: i64, usual: i64) -> (i64, i64) {
    let number = |name: &str| q.get(name).and_then(|v| v.parse::<i64>().ok());
    let size = number("size").unwrap_or(usual).clamp(1, PAGE_MAX);
    let pages = ((total + size - 1) / size).max(1);
    (number("page").unwrap_or(1).clamp(1, pages), size)
}

/// The order a list is in.
fn order(show: &str, sort: Option<&str>) -> Res<&'static str> {
    Ok(match (sort, show) {
        (Some("oldest"), _) => "s.submitted_at, s.id",
        (Some("newest"), _) => "s.submitted_at DESC, s.id DESC",
        (Some("hours"), _) => "s.claimed_secs DESC, s.id",
        (Some(_), _) => return Err(refuse("Sort by oldest, newest or hours.")),
        (None, "done") => "(SELECT max(e.at) FROM submission_events e WHERE e.submission_id = s.id) DESC NULLS LAST, s.id DESC",
        (None, "appeal") => "(SELECT h.at FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL), s.id",
        (None, _) => "s.submitted_at, s.id",
    })
}

/// The rows a filter keeps. Who may not see scores is only filtered by open requests.
fn flagged(viewer: &Viewer, flag: Option<&str>) -> Res<String> {
    Ok(match flag {
        None => "TRUE".into(),
        Some("notice") => format!("{CONNECTED} AND {NOTICE}"),
        Some("fraud") if viewer.can.fraud => "EXISTS (SELECT 1 FROM submission_fraud f WHERE f.submission_id = s.id)".into(),
        Some("fraud") => ASKED.into(),
        Some("held") => "s.held_at IS NOT NULL".into(),
        Some(_) => return Err(refuse("Filter by notice, fraud or held.")),
    })
}

/// A check of level `notice` that the program has not switched off.
const NOTICE: &str = "EXISTS (SELECT 1 FROM programs o, jsonb_array_elements(s.checks) k
    WHERE o.id = s.program_id AND k->>'level' = 'notice' AND NOT (k->>'id') = ANY(o.checks_off))";

/// The rows of one list as its search and filters leave it: a `WHERE` with `$1` the viewer, `$2` the program and `$3` to
/// `$5` the values that come with it.
struct Listed {
    rows: String,
    search: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    order: &'static str,
}

fn listed(viewer: &Viewer, show: &str, q: &HashMap<String, String>) -> Res<Listed> {
    let given = |name: &str| q.get(name).map(String::as_str).filter(|v| !v.is_empty());
    let day = |name: &str| {
        given(name)
            .map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| refuse("Give dates like 2026-12-01.")))
            .transpose()
    };
    let (wanted, flag) = (tab(show)?, flagged(viewer, given("flag"))?);
    // Sent on a day from `$4` to `$5`, both included, in UTC.
    let rows = format!(
        "{VISIBLE} AND {wanted} AND {flag} AND ($4::date IS NULL OR s.submitted_at >= $4::date::timestamp AT TIME ZONE 'UTC')
         AND ($5::date IS NULL OR s.submitted_at < ($5::date + 1)::timestamp AT TIME ZONE 'UTC')"
    );
    let search = given("q").and_then(pattern);
    Ok(Listed { rows, search, from: day("from")?, to: day("to")?, order: order(show, given("sort"))? })
}

/// What someone typed, as a pattern that matches it anywhere.
pub(super) fn pattern(q: &str) -> Option<String> {
    let q = q.trim();
    (!q.is_empty()).then(|| format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
}

const LISTS: [&str; 6] = ["waiting", "second_look", "ban_proposed", "fraud", "appeal", "mine"];

fn may_list(viewer: &Viewer, show: &str) -> bool {
    match show {
        "fraud" => viewer.can.fraud,
        "second_look" => viewer.can.fin,
        "ban_proposed" => viewer.can.lead,
        _ => viewer.role != "fraud",
    }
}

/// How many the program has in each list, whatever is searched for. A list the viewer may not open is null. Of the fraud
/// reviews only the open requests are counted, though the list keeps what else is flagged.
async fn counts(c: &impl GenericClient, viewer: &Viewer) -> Res<Value> {
    let columns = LISTS
        .iter()
        .map(|&show| {
            let rows = if show == "fraud" { format!("{LIVE} AND {ASKED}") } else { tab(show)? };
            Ok(format!("count(*) FILTER (WHERE {rows})"))
        })
        .collect::<Res<Vec<_>>>()?;
    let row = c
        .query_one(
            &format!("SELECT {} FROM submissions s WHERE s.user_id <> $1 AND s.program_id = $2", columns.join(", ")),
            &[&viewer.id, &viewer.program],
        )
        .await?;
    let counts = LISTS.iter().enumerate().map(|(i, show)| (show.to_string(), json!(may_list(viewer, show).then(|| row.get::<_, i64>(i)))));
    Ok(Value::Object(counts.collect()))
}

async fn desk_body(st: &St, viewer: Viewer) -> Res<Value> {
    let c = st.pool.get().await?;
    let p = c
        .query_one(
            "SELECT p.verified, p.second_look, p.guidelines_version, p.guidelines <> '',
                    (SELECT guidelines_read FROM program_members WHERE program_id = p.id AND user_id = $2),
                    (SELECT count(*) FROM program_members WHERE program_id = p.id)
             FROM programs p WHERE p.id = $1",
            &[&viewer.program, &viewer.id],
        )
        .await?;
    let programs: Vec<Value> = c
        .query(
            "SELECT p.slug, p.name FROM program_members m JOIN programs p ON p.id = m.program_id WHERE m.user_id = $1 ORDER BY p.name, p.slug",
            &[&viewer.id],
        )
        .await?
        .iter()
        .map(|r| json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1) }))
        .collect();
    let version: i32 = p.get(2);
    // Without guidelines there is nothing to read.
    let read: i32 = if p.get(3) { p.get(4) } else { version };
    let user = &viewer.session.user;
    Ok(json!({
        "slug": viewer.slug, "name": viewer.name, "verified": p.get::<_, bool>(0),
        "you": { "username": user.username, "name": user.display_name, "role": viewer.role, "markers": viewer.markers, "can": viewer.can },
        "csrf": viewer.session.csrf(), "programs": programs, "counts": counts(&**c, &viewer).await?,
        "guidelines": { "version": version, "read": read }, "second_look": p.get::<_, bool>(1), "members": p.get::<_, i64>(5),
    }))
}

pub async fn desk(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(program): Path<String>) -> Response {
    reply(async { desk_body(&st, Viewer::of(&st, s, &program).await?).await }.await)
}

async fn queue_body(st: &St, viewer: Viewer, q: HashMap<String, String>) -> Res<Value> {
    let given = |name: &str| q.get(name).map(String::as_str).filter(|v| !v.is_empty());
    let show = given("show").unwrap_or("waiting");
    tab(show)?;
    if !may_list(&viewer, show) {
        return Err(err(StatusCode::FORBIDDEN, "Your role cannot open this list."));
    }
    let Listed { rows: listed, search, from, to, order } = listed(&viewer, show, &q)?;
    let c = st.pool.get().await?;
    let found = c
        .query_one(
            &format!(
                "SELECT count(*), extract(epoch FROM min(COALESCE(
                     (SELECT h.at FROM submission_appeals h WHERE h.submission_id = s.id AND h.answered_at IS NULL),
                     s.submitted_at)))::float8
                 FROM submissions s WHERE {listed}"
            ),
            &[&viewer.id, &viewer.program, &search, &from, &to],
        )
        .await?;
    let total: i64 = found.get(0);
    let oldest: Option<f64> = found.get::<_, Option<f64>>(1).filter(|_| show != "done");
    let (page, size) = paging(&q, total, PAGE);
    let rows: Vec<Value> = c
        .query(
            &format!("{} WHERE {listed} ORDER BY {order} LIMIT $6 OFFSET $7", select(false)),
            &[&viewer.id, &viewer.program, &search, &from, &to, &size, &((page - 1) * size)],
        )
        .await?
        .iter()
        .map(|r| Sub::read(r).row(&viewer))
        .collect();
    Ok(json!({
        "counts": counts(&**c, &viewer).await?, "oldest_ms": oldest.map(ms), "total": total, "page": page, "size": size,
        "rows": rows,
    }))
}

pub async fn queue(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(program): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    reply(async { queue_body(&st, Viewer::of(&st, s, &program).await?, q).await }.await)
}

/// Where a submission is in a list, with its neighbours. Null when it is not in it.
async fn around(c: &impl GenericClient, viewer: &Viewer, id: i64, show: &str, q: &HashMap<String, String>) -> Res<Option<Value>> {
    let Listed { rows, search, from, to, order } = listed(viewer, show, q)?;
    if !may_list(viewer, show) {
        return Ok(None);
    }
    let row = c
        .query_opt(
            &format!(
                "SELECT prev, next, at, total FROM (
                     SELECT s.id, lag(s.id) OVER w AS prev, lead(s.id) OVER w AS next, row_number() OVER w AS at,
                            count(*) OVER () AS total
                     FROM submissions s WHERE {rows} WINDOW w AS (ORDER BY {order})) l WHERE id = $6"
            ),
            &[&viewer.id, &viewer.program, &search, &from, &to, &id],
        )
        .await?;
    Ok(row.map(|r| {
        json!({ "prev": r.get::<_, Option<i64>>(0), "next": r.get::<_, Option<i64>>(1), "at": r.get::<_, i64>(2),
                "total": r.get::<_, i64>(3) })
    }))
}

#[derive(Deserialize)]
struct NextForm {
    show: Option<String>,
}

async fn next_body(st: &St, viewer: Viewer, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let f: NextForm = body(&viewer.session, form)?;
    let show = f.show.as_deref().unwrap_or("waiting");
    rules::role(&viewer, Act::Claim)?;
    if show == "second_look" && !viewer.can.fin {
        return Err(err(StatusCode::FORBIDDEN, "Only a lead or a final reviewer can do a second look."));
    }
    if !matches!(show, "waiting" | "second_look" | "appeal" | "mine") {
        return Err(refuse("There is no such list."));
    }
    let wanted = tab(show)?;
    // The first pass and one's own claims are anybody's; who may answer the others is `may`'s to say.
    let open = matches!(show, "waiting" | "mine");
    let sql = format!(
        "SELECT s.id FROM submissions s
         WHERE s.user_id <> $1 AND s.program_id = $2 AND s.held_at IS NULL AND {wanted}
           AND (s.claim_until IS NULL OR s.claim_until <= now() OR s.claimed_by IS NULL OR s.claimed_by = $1)
         ORDER BY s.submitted_at, s.id"
    );
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let mut id: Option<i64> = None;
    if open {
        let row = tx.query_opt(&format!("{sql} LIMIT 1 FOR UPDATE OF s SKIP LOCKED"), &[&viewer.id, &viewer.program]).await?;
        id = row.map(|r| r.get(0));
    } else {
        for row in tx.query(&sql, &[&viewer.id, &viewer.program]).await? {
            let found: i64 = row.get(0);
            let Some(sub) = Sub::load(&*tx, found).await? else { continue };
            if may(&*tx, &viewer, &sub, Act::Claim).await.is_err() {
                continue;
            }
            // Read again under the lock, so that only the one handed out is held.
            let Some(sub) = Sub::lock(&tx, found).await? else { continue };
            if may(&*tx, &viewer, &sub, Act::Claim).await.is_ok() && !viewer.claimed_by_another(&sub) {
                id = Some(found);
                break;
            }
        }
    }
    if let Some(id) = id {
        set_claim(&tx, id, viewer.id).await?;
    }
    tx.commit().await?;
    Ok(json!({ "id": id }))
}

pub async fn next(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path(program): Path<String>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { next_body(&st, Viewer::of(&st, s, &program).await?, form).await }.await)
}

async fn set_claim(tx: &tokio_postgres::Transaction<'_>, id: i64, viewer: i64) -> Res<()> {
    tx.execute(
        "UPDATE submissions SET claimed_by = $2, claim_until = now() + make_interval(mins => $3) WHERE id = $1",
        &[&id, &viewer, &CLAIM_MINUTES],
    )
    .await?;
    Ok(())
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
    let sub = locked(&tx, &viewer, id, None).await?;
    may(&*tx, &viewer, &sub, Act::Claim).await?;
    if viewer.claimed_by_another(&sub) {
        if !f.take_over {
            return Err(taken(&sub));
        }
        let text = format!("Took over from {}", sub.claimed_name.as_deref().unwrap_or("another reviewer"));
        record(&tx, id, Some(viewer.id), "reviewer", &text, None).await?;
        let detail = json!({ "submission": id, "program": viewer.slug });
        audit::log(&tx, Some(viewer.id), "submission.take_over", Some(sub.user_id), detail).await?;
    }
    set_claim(&tx, id, viewer.id).await?;
    let sub = Sub::load(&*tx, id).await?.ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(json!({ "claim": claim_view(&sub, viewer.id) }))
}

pub async fn claim(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { claim_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

#[derive(Deserialize)]
struct Nothing {}

async fn release_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let _: Nothing = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    Sub::lock(&tx, id).await?.filter(|s| viewer.sees(s)).ok_or_else(not_found)?;
    tx.execute("UPDATE submissions SET claimed_by = NULL, claim_until = NULL WHERE id = $1 AND claimed_by = $2", &[&id, &viewer.id]).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn release(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { release_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

/// The second look that returned this round, when nothing has been decided in it since.
async fn sent_back(c: &impl GenericClient, sub: &Sub) -> Res<Option<Value>> {
    let row = c
        .query_opt(
            "SELECT d.state, extract(epoch FROM d.confirmed_at)::float8, u.username,
                    (SELECT e.detail FROM submission_events e WHERE e.submission_id = d.submission_id AND e.text = $3
                     ORDER BY e.id DESC LIMIT 1)
             FROM submission_decisions d LEFT JOIN users u ON u.id = d.confirmed_by
             WHERE d.submission_id = $1 AND d.round = $2 ORDER BY d.id DESC LIMIT 1",
            &[&sub.id, &sub.round, &SENT_BACK],
        )
        .await?;
    Ok(row
        .filter(|r| r.get::<_, &str>(0) == "returned")
        .map(|r| json!({ "at_ms": ms(r.get(1)), "by": r.get::<_, Option<&str>>(2), "note": r.get::<_, Option<&str>>(3) })))
}

/// The open request and the scores, for those who may see scores. Anyone else is only told of a request of their own.
async fn fraud_view(c: &impl GenericClient, viewer: &Viewer, sub: &Sub) -> Res<Option<Value>> {
    let rows = c
        .query(
            "SELECT f.score, f.note, u.username, extract(epoch FROM f.at)::float8, f.round
             FROM submission_fraud f LEFT JOIN users u ON u.id = f.by_id WHERE f.submission_id = $1 AND f.kind = 'score' ORDER BY f.id",
            &[&sub.id],
        )
        .await?;
    let asked = sub.ask_for(viewer).map(|a| json!({ "by": a["by"], "at_ms": a["at_ms"], "note": a["note"] }));
    if !viewer.can.fraud {
        return Ok(asked.map(|asked| json!({ "asked": asked, "scores": [] })));
    }
    let scores: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "score": r.get::<_, i32>(0), "note": r.get::<_, &str>(1), "by": r.get::<_, Option<&str>>(2),
                    "at_ms": ms(r.get(3)), "round": r.get::<_, i32>(4) })
        })
        .collect();
    Ok(Some(json!({ "asked": asked, "scores": scores })))
}

/// The `Workspace` shape.
async fn workspace_body(st: &St, viewer: Viewer, id: i64, q: HashMap<String, String>) -> Res<Value> {
    let show = q.get("show").map(String::as_str).unwrap_or(if viewer.role == "fraud" { "fraud" } else { "waiting" });
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = Sub::load(&*tx, id).await?.filter(|s| viewer.sees(s)).ok_or_else(not_found)?;
    viewed(&tx, viewer.id, &sub).await?;
    tx.commit().await?;

    // Opening it counts as the program's use of the connection. The activity log has the line `viewed` wrote.
    if sub.connected {
        if let Some(allowed) = connections::allowed(&c, sub.program_id, sub.user_id).await? {
            connections::renew(&**c, allowed.grant).await?;
        }
    }
    // Merges made since sending are the record, which is closed without the connection: the names stay as sent.
    let (sub, names) = match sub.connected {
        true => sub.merged(&c).await?,
        false => {
            let names = super::Names { canonical: sub.projects.clone(), recorded: Vec::new(), shown: HashMap::new() };
            (sub, names)
        }
    };
    let person = c
        .query_one(
            "SELECT extract(epoch FROM created_at)::float8, proof_since IS NOT NULL,
                    (SELECT count(*) FROM devices d WHERE d.user_id = u.id AND d.revoked_at IS NULL)
             FROM users u WHERE id = $1",
            &[&sub.user_id],
        )
        .await?;

    let (_, sent_end) = sub.until_sent();
    // Without the connection nothing about the record itself is read: only what was sent, the figures and the decisions.
    let open = sub.connected;
    let (counted_now, frozen) = match open {
        true => {
            let counted = time::counted(&**c, sub.user_id, &names.canonical, sub.until_sent()).await?;
            let now = time::counted_now(&**c, &sub, &counted).await?;
            (now, claims::compared(&**c, &sub, &counted, now).await?)
        }
        false => (sub.counted, None),
    };
    let shown: &[super::Stretch] = if open { &sub.stretches } else { &[] };
    // What upload receipts say about when this time's record was written: seconds only.
    let (written, machines) = match open {
        true => {
            let spans = carved(&**c, sub.user_id, sub.start, sub.until_sent().1).await?;
            let held = time::intervals(shown);
            let used: Vec<environment::Used> = spans
                .iter()
                .filter(|s| held.iter().any(|&(a, b)| s.start < b && s.end > a))
                .map(|s| (s.device_id, s.start, s.end))
                .collect();
            let machines = environment::seen(&**c, &used).await?;
            (Some(receipts::written(&**c, &spans, &held).await?), Some(machines))
        }
        false => (None, None),
    };
    let days = time::by_day(sub.tz, shown);
    let mut kinds: std::collections::BTreeMap<&str, f64> = Default::default();
    for s in shown {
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
    let stretches: Vec<Value> = shown
        .iter()
        .take(STRETCHES_SHOWN)
        .map(|s| json!({ "start_ms": ms(s.start), "end_ms": ms(s.end), "kind": s.kind, "project": s.project }))
        .collect();

    let urls: HashMap<String, String> = c
        .query(
            "SELECT id, repo_url FROM projects WHERE user_id = $1 AND id = ANY($2) AND repo_url IS NOT NULL",
            &[&sub.user_id, &sub.projects],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let on_github: Map<String, Value> = sub.github["commits"].as_object().cloned().unwrap_or_default();
    let rows = c
        .query(
            concat!("SELECT sha, ts, project, files, added, removed, count(*) OVER () FROM ", visible_commits!(),
                    " c WHERE ts >= $3 AND ts < $4 ORDER BY ts DESC, sha LIMIT $5"),
            &[&sub.user_id, &names.recorded, &sub.start, &sent_end, &if open { COMMITS_SHOWN } else { 0 }],
        )
        .await?;
    let commits_more = rows.first().map_or(0, |r| r.get::<_, i64>(6) - rows.len() as i64);
    let commits: Vec<Value> = rows
        .iter()
        .map(|r| {
            let sha: &str = r.get(0);
            let project = names.show(r.get(2));
            let url = urls.get(&project).filter(|u| u.starts_with("https://github.com/")).map(|u| format!("{u}/commit/{sha}"));
            json!({
                "sha": sha, "at_ms": ms(r.get(1)), "project": project, "files": r.get::<_, i32>(3),
                "added": r.get::<_, i32>(4), "removed": r.get::<_, i32>(5), "url": url,
                "github": on_github.get(&format!("{project} {sha}")),
            })
        })
        .collect();

    let repos: Vec<RepoFacts> = serde_json::from_value(sub.github["repos"].clone()).ok().filter(|_| open).unwrap_or_default();
    let repos: Vec<Value> = repos
        .iter()
        .map(|r| {
            json!({ "url": r.url, "error": r.error, "fork_of": r.fork_of, "created_ms": r.created_ms, "readme": r.readme,
                    "matched": r.matched, "differ": r.differ, "missing": r.missing, "unseen": r.unseen })
        })
        .collect();

    let clock = now();
    let (starts, ends) = spans(&sub);
    let requests: Vec<Value> = c
        .query(
            &format!(
                "SELECT r.id, r.reason, r.start_ts, r.end_ts, r.due_ts, r.sent_at IS NOT NULL, a.decision, a.note,
                        r.purged_at IS NOT NULL,
                        CASE WHEN r.sent_at IS NOT NULL AND r.purged_at IS NULL THEN
                            (SELECT array_agg(p.at_ms ORDER BY p.at_ms) FROM proof_pictures p WHERE p.request_id = r.id) END
                 FROM proof_requests r LEFT JOIN proof_answers a ON a.request_id = r.id AND a.program_id = $5
                 WHERE {OVERLAPS} AND $6 ORDER BY r.start_ts LIMIT $7"
            ),
            &[&sub.user_id, &sent_end, &starts, &ends, &sub.program_id, &open, &REQUESTS_SHOWN],
        )
        .await?
        .iter()
        .map(|r| {
            let mut pictures: Vec<i64> = r.get::<_, Option<Vec<i64>>>(9).unwrap_or_default();
            if sub.status == "withdrawn" && sub.proposal.is_none() {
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
            "SELECT s.id, s.title, s.status, extract(epoch FROM s.submitted_at)::float8, s.approved_secs, s.repo_key = $4,
                    u.username
             FROM submissions s JOIN users u ON u.id = s.user_id
             WHERE s.program_id = $2 AND s.id <> $3 AND s.user_id <> $1 AND (s.user_id = $5 OR s.repo_key = $4) AND $6
             ORDER BY s.id DESC LIMIT $7",
            &[&viewer.id, &viewer.program, &sub.id, &sub.repo_key, &sub.user_id, &open, &OTHERS_SHOWN],
        )
        .await?
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, i64>(0), "title": r.get::<_, &str>(1), "status": r.get::<_, &str>(2),
                "submitted_ms": ms(r.get(3)), "approved_secs": r.get::<_, Option<i64>>(4), "same_repo": r.get::<_, bool>(5),
                "username": r.get::<_, &str>(6),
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
            "SELECT extract(epoch FROM e.at)::float8, e.by_role, u.username, e.text, e.detail, e.actor_id FROM submission_events e
             LEFT JOIN users u ON u.id = e.actor_id WHERE e.submission_id = $1 ORDER BY e.id",
            &[&id],
        )
        .await?
        .iter()
        .map(|r| {
            let mut by = r.get::<_, Option<&str>>(2).unwrap_or(r.get(1));
            let mut detail = r.get::<_, Option<&str>>(4);
            // Who proposed a ban, and why, is for the leads and that person, also once it is closed.
            if [PROPOSED_BAN, DROPPED_BAN].contains(&r.get(3)) && !viewer.may_know_proposer(r.get(5)) {
                (by, detail) = (r.get(1), None);
            }
            json!({ "at_ms": ms(r.get(0)), "by": by, "text": r.get::<_, &str>(3), "detail": detail })
        })
        .collect();

    let checks: Vec<&checks::Check> = sub.shown_checks().filter(|_| open).collect();
    let mut clear: Vec<&str> = sub.clear.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    clear.retain(|id| open && !sub.checks_off.iter().any(|off| off == id));
    clear.sort_by_key(|id| checks::place(id));
    let replies = c
        .query_one(
            "SELECT p.replies, x.replies FROM programs p JOIN program_members x ON x.program_id = p.id AND x.user_id = $2
             WHERE p.id = $1",
            &[&sub.program_id, &viewer.id],
        )
        .await?;
    let (replies, my_replies): (Value, Value) = (replies.get(0), replies.get(1));
    let mut fields = forms::fields(&**c, sub.program_id).await?;
    fields.retain(|f| !f.archived);

    let decision = Decision::latest(&**c, id, sub.round, &["final"]).await?;
    let held = match sub.status.as_str() {
        "second_look" => Decision::latest(&**c, id, sub.round, &["held"]).await?,
        _ => None,
    };
    // A decision keeps the evidence it cited; closed evidence is closed there too, with the same shape.
    let seen = |d: &Decision| {
        let mut view = d.view(true);
        if !open {
            for check in view["checks"].as_array_mut().into_iter().flatten() {
                check["evidence"] = json!([]);
                check["more"] = json!(0);
            }
        }
        view
    };
    let named = |d: &Decision| {
        let mut view = seen(d);
        // A confirmed ban was decided by whoever proposed it.
        view["by"] = json!(d.decided_name.as_ref().filter(|_| d.outcome != "ban" || viewer.may_know_proposer(d.decided_by)));
        view
    };
    let held = held.map(|d| {
        let mut view = named(&d);
        view["note"] = json!(d.note);
        view
    });
    let first_answers = match sub.status.as_str() {
        "second_look" => Decision::latest(&**c, id, sub.round, &["held"]).await?.map(|d| d.answers),
        _ => decision.as_ref().map(|d| d.answers.clone()),
    };
    let earlier = Decision::latest(&**c, id, sub.round - 1, &["final"]).await?.map(|d| {
        let mut view = named(&d);
        view["round"] = json!(sub.round - 1);
        view
    });
    let sent_back = match sub.status.as_str() {
        "waiting" => sent_back(&**c, &sub).await?,
        _ => None,
    };

    let mut can = Map::new();
    let acts = [
        ("claim", Act::Claim), ("decide", Act::Decide), ("second", Act::Second), ("reopen", Act::Reopen), ("hold", Act::Hold),
        ("unhold", Act::Unhold), ("fraud_ask", Act::FraudAsk), ("fraud_score", Act::FraudScore), ("ban_propose", Act::BanPropose),
        ("ban_decide", Act::BanDecide), ("ban_drop", Act::BanDrop),
    ];
    for (name, act) in acts {
        can.insert(name.into(), json!(may(&**c, &viewer, &sub, act).await.is_ok()));
    }

    let hold = sub.hold.as_ref().map(|h| json!({ "by": h.name, "at_ms": ms(h.at), "reason": h.reason, "mine": h.by == Some(viewer.id) }));
    let proposal = match sub.proposal_for(&viewer) {
        true => Decision::latest(&**c, id, sub.round, &["held"]).await?,
        false => None,
    };
    let proposal = proposal.map(|d| {
        json!({ "message": d.message, "note": d.note, "days": d.ban_days, "by": d.decided_name, "at_ms": ms(d.decided_at) })
    });
    let fraud = fraud_view(&**c, &viewer, &sub).await?;
    let around = around(&**c, &viewer, id, show, &q).await?;

    let mut out = sub.row(&viewer);
    let Value::Object(more) = json!({
        "program": { "slug": sub.slug, "name": sub.program_name },
        "description": sub.description, "repo_url": sub.repo_url, "demo_url": sub.demo_url, "projects": sub.projects,
        "from": sub.from.to_string(), "to": sub.to.to_string(), "start_ms": ms(sub.start), "end_ms": ms(sub.end),
        "round": sub.round, "version": sub.version,
        "person": {
            "username": sub.username, "name": sub.name, "timezone": open.then(|| sub.tz.name()),
            "joined_ms": open.then(|| ms(person.get(0))), "computers": open.then(|| person.get::<_, i64>(2)),
        },
        "counted_secs": sub.counted, "counted_now_secs": counted_now, "agent_secs": sub.agent, "input_secs": sub.input,
        "kinds": kind_list(&mut kinds.iter().map(|k| (*k.0, *k.1))),
        "days": day_list,
        "stretches": stretches, "stretches_more": shown.len().saturating_sub(STRETCHES_SHOWN),
        "commits": commits, "commits_more": commits_more,
        "github": { "state": sub.github_state, "repos": repos },
        "checks": checks.iter().map(|c| c.shown()).collect::<Vec<_>>(),
        "clear": clear.iter().map(|id| json!({ "id": id, "title": checks::title(id) })).collect::<Vec<_>>(),
        "checked_ms": sub.checked_at.map(ms),
        "proof": { "on": open && st.config.proof_dir.is_some() && person.get::<_, bool>(1), "requests": requests },
        "others": others, "notes": notes, "history": history, "replies": replies,
        "decision": decision.as_ref().map(named),
        "held": held,
        "earlier": earlier,
        "sent_back": sent_back,
        "appeal": sub.appeal.as_ref().map(|a| json!({ "at_ms": ms(a.at), "text": a.text })),
        "second_look": sub.second_look,
    }) else {
        return Ok(out);
    };
    if let Value::Object(row) = &mut out {
        row.extend(more);
        // A second object: one of this length is more than `json!` can read.
        let desk = [
            ("can", json!(can)), ("hold", json!(hold)), ("fraud", json!(fraud)), ("ban", json!(proposal)), ("fields", json!(fields)),
            ("first_answers", first_answers.unwrap_or_else(|| json!([]))), ("my_replies", my_replies), ("around", json!(around)),
            ("written", json!(written)),
            ("frozen", json!(frozen)),
            ("environment", json!(machines)),
        ];
        row.extend(desk.map(|(name, value)| (name.to_string(), value)));
    }
    Ok(out)
}

pub async fn workspace(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    reply(async { workspace_body(&st, Viewer::of(&st, s, &program).await?, id, q).await }.await)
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
    let sub = Sub::lock(&tx, id).await?.filter(|s| viewer.sees(s)).ok_or_else(not_found)?;
    tx.execute("INSERT INTO submission_notes (submission_id, author_id, body) VALUES ($1, $2, $3)", &[&id, &viewer.id, &words]).await?;
    let detail = json!({ "submission": id, "program": viewer.slug });
    audit::log(&tx, Some(viewer.id), "submission.note", Some(sub.user_id), detail).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

pub async fn note(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { note_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

async fn recheck_body(st: &St, viewer: Viewer, id: i64, form: Result<Json<Value>, JsonRejection>) -> Res<Value> {
    let _: Nothing = body(&viewer.session, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let sub = locked(&tx, &viewer, id, None).await?;
    if viewer.claimed_by_another(&sub) {
        return Err(taken(&sub));
    }
    if !viewer.can.review {
        return Err(err(StatusCode::FORBIDDEN, "Your role cannot run the checks."));
    }
    if !sub.live() {
        return Err(conflict("A decided submission keeps the checks it was decided on."));
    }
    if !sub.connected {
        return Err(conflict("The participant removed this program, so nothing can be checked."));
    }
    let github = if st.config.github_token.is_some() { "waiting" } else { "off" };
    tx.execute("UPDATE submissions SET github_state = $2, github_tries = 0, github_next = now() WHERE id = $1", &[&id, &github]).await?;
    record(&tx, id, Some(viewer.id), "reviewer", "Ran the checks again", None).await?;
    tx.commit().await?;
    drop(c);
    run::run(st, id).await?;
    Ok(json!({ "saved": true }))
}

pub async fn recheck(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id)): Path<(String, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { recheck_body(&st, Viewer::of(&st, s, &program).await?, id, form).await }.await)
}

/// The submission, as long as its evidence is open and this proof request is about minutes it counted.
async fn covering(st: &St, viewer: &Viewer, id: i64, request: i64) -> Res<Sub> {
    let c = st.pool.get().await?;
    let sub = Sub::load(&**c, id).await?.filter(|s| viewer.sees(s) && s.connected).ok_or_else(not_found)?;
    let (starts, ends) = spans(&sub);
    c.query_opt(
        &format!("SELECT 1 FROM proof_requests r WHERE {OVERLAPS} AND r.id = $5"),
        &[&sub.user_id, &sub.until_sent().1, &starts, &ends, &request],
    )
    .await?
    .ok_or_else(not_found)?;
    Ok(sub)
}

async fn picture_body(st: &St, viewer: Viewer, id: i64, request: i64, at_ms: i64) -> Res<Response> {
    let sub = covering(st, &viewer, id, request).await?;
    if sub.status == "withdrawn" && sub.proposal.is_none() {
        return Err(not_found());
    }
    let picture = web::proof::serve(st, viewer.id, request, at_ms, Some(&viewer.slug)).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    viewed(&tx, viewer.id, &sub).await?;
    tx.commit().await?;
    Ok(picture)
}

pub async fn picture(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id, request, at_ms)): Path<(String, i64, i64, i64)>,
) -> Response {
    match async { picture_body(&st, Viewer::of(&st, s, &program).await?, id, request, at_ms).await }.await {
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
    let sub = covering(st, &viewer, id, request).await?;
    if !sub.live() {
        return Err(conflict("This submission is no longer waiting for an answer."));
    }
    answer_for_program(st, &viewer, &sub, request, &f).await?;
    // The answer is saved; checks that fail to run here can be run again from the page.
    if let Err(e) = run::run(st, id).await {
        tracing::warn!(id, error = %e.body, "submission checks failed");
    }
    Ok(json!({ "saved": true }))
}

/// One answer for each program, kept from the others. It changes no counted time and no trust level.
async fn answer_for_program(st: &St, viewer: &Viewer, sub: &Sub, request: i64, f: &ProofForm) -> Res<()> {
    if !matches!(f.decision.as_str(), "ok" | "not_ok") {
        return Err(refuse("Answer ok or not_ok."));
    }
    let note = super::text(&f.note, NOTE_MAX, "note")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The lock keeps the pictures from being withdrawn or deleted while the answer is written.
    tx.query_opt("SELECT 1 FROM proof_requests WHERE id = $1 AND sent_at IS NOT NULL AND purged_at IS NULL FOR UPDATE", &[&request])
        .await?
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "Nothing was sent for this request."))?;
    let written = tx
        .execute(
            "INSERT INTO proof_answers (request_id, program_id, decision, note, answered_by) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (request_id, program_id) DO NOTHING",
            &[&request, &viewer.program, &f.decision, &note, &viewer.id],
        )
        .await?;
    if written == 0 {
        return Err(conflict("This has already been answered."));
    }
    let detail = json!({ "request": request, "decision": f.decision, "program": viewer.slug });
    audit::log(&tx, Some(viewer.id), "proof.decide", Some(sub.user_id), detail).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn answer_proof(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Path((program, id, request)): Path<(String, i64, i64)>,
    form: Result<Json<Value>, JsonRejection>,
) -> Response {
    reply(async { answer_body(&st, Viewer::of(&st, s, &program).await?, id, request, form).await }.await)
}
