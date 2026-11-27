//! Owner-approved snapshots, scoped review and externally attested acceptance.
//! Neither a reviewer decision nor a local record proves Unified DB acceptance.
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use deadpool_postgres::GenericClient;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::IsolationLevel;

use crate::auth::{MaybeSignedIn, Session};
use crate::limits::{self, Bucket};
use crate::programs::{self, Key};
use crate::util::{bearer, err, hash, now, random_token, Res};
use crate::{audit, St};

const MAX_SEGMENTS: usize = 10_000;
const MAX_PACKET_BYTES: usize = 2 * 1024 * 1024;
const MAX_PACKETS: i64 = 100;

pub(crate) fn response(result: Res<Value>) -> Response {
    let mut r = match result {
        Ok(v) => Json(v).into_response(),
        Err(e) => (e.status, Json(e.body)).into_response(),
    };
    r.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    r
}

pub(crate) fn signed(s: Option<Session>) -> Res<Session> {
    s.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "sign in first"))
}

#[derive(Serialize)]
struct Packet {
    id: String,
    project: String,
    start: f64,
    end: f64,
    status: String,
    created_at: f64,
    submitted_at: Option<f64>,
    expires_at: f64,
    reviewer_username: Option<String>,
    program_slug: Option<String>,
    snapshot_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<Value>,
    decision: Option<Value>,
    acceptance: Option<Value>,
    #[serde(skip)]
    user_id: i64,
    #[serde(skip)]
    reviewer_id: Option<i64>,
    #[serde(skip)]
    program_id: Option<i64>,
    #[serde(skip)]
    claimed_seconds: f64,
}

const PACKET_SELECT: &str = "SELECT p.id,p.user_id,p.project,p.start_ts,p.end_ts,p.status,p.snapshot,p.snapshot_hash,
 p.claimed_seconds,p.reviewer_id,p.program_id,extract(epoch from p.created_at)::float8 AS created,
 extract(epoch from p.submitted_at)::float8 AS submitted,extract(epoch from p.expires_at)::float8 AS expires,
 r.username AS reviewer,g.slug AS program,
 (SELECT jsonb_build_object('decision',d.decision,'reason',d.reason,'supported_seconds',d.supported_seconds,'at',extract(epoch from d.at)) FROM evidence_decisions d WHERE d.packet_id=p.id ORDER BY d.id DESC LIMIT 1) AS decision,
 (SELECT jsonb_build_object('external_record_id',a.external_record_id,'revision',a.current_revision,'status',v.status,'weighted_projects',v.weighted_projects,'accepted_seconds',v.accepted_seconds,'confirmation_source',v.confirmation_source,'at',extract(epoch from v.at))
 FROM acceptance_records a JOIN acceptance_revisions v ON v.external_record_id=a.external_record_id AND v.revision=a.current_revision WHERE a.packet_id=p.id LIMIT 1) AS acceptance
 FROM evidence_packets p LEFT JOIN users r ON r.id=p.reviewer_id LEFT JOIN programs g ON g.id=p.program_id";

fn from_row(r: &tokio_postgres::Row, include_snapshot: bool) -> Packet {
    let status: String = r.get("status");
    let expires_at: f64 = r.get("expires");
    Packet {
        id: r.get("id"),
        user_id: r.get("user_id"),
        project: r.get("project"),
        start: r.get("start_ts"),
        end: r.get("end_ts"),
        status: if ["draft", "submitted"].contains(&status.as_str()) && expires_at <= now() { "expired".into() } else { status },
        created_at: r.get("created"),
        submitted_at: r.get("submitted"),
        expires_at,
        reviewer_username: r.get("reviewer"),
        program_slug: r.get("program"),
        snapshot_hash: r.get("snapshot_hash"),
        snapshot: include_snapshot.then(|| r.get("snapshot")),
        decision: r.get("decision"),
        acceptance: r.get("acceptance"),
        reviewer_id: r.get("reviewer_id"),
        program_id: r.get("program_id"),
        claimed_seconds: r.get("claimed_seconds"),
    }
}

async fn packet(db: &impl GenericClient, id: &str, lock: bool) -> Res<Packet> {
    if id.len() > 100 {
        return Err(err(StatusCode::NOT_FOUND, "packet not found"));
    }
    let q = format!("{PACKET_SELECT} WHERE p.id=$1{}", if lock { " FOR UPDATE OF p" } else { "" });
    let row = db.query_opt(&q, &[&id]).await?.ok_or_else(|| err(StatusCode::NOT_FOUND, "packet not found"))?;
    Ok(from_row(&row, true))
}

fn may_review(p: &Packet, s: &Session) -> bool {
    p.status == "submitted" && p.expires_at > now() && s.user.is_staff() && p.reviewer_id == Some(s.user.id) && p.user_id != s.user.id
}
fn may_program(p: &Packet, k: &Key) -> bool {
    p.status == "submitted" && p.expires_at > now() && p.program_id == Some(k.program_id)
}
fn not_found() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "packet not found")
}

#[derive(Deserialize, Default)]
pub struct ListQ {
    #[serde(default)]
    inbox: bool,
}
pub async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<ListQ>) -> Response {
    response(
        async {
            let s = signed(s)?;
            if q.inbox && !s.user.is_staff() {
                return Err(err(StatusCode::FORBIDDEN, "reviewer access required"));
            }
            let db = st.pool.get().await?;
            let condition = if q.inbox { "p.reviewer_id=$1 AND p.status='submitted' AND p.expires_at>now()" } else { "p.user_id=$1" };
            let rows = db.query(&format!("{PACKET_SELECT} WHERE {condition} ORDER BY p.created_at DESC,p.id LIMIT 101"), &[&s.user.id]).await?;
            let packets: Vec<_> = rows.iter().take(100).map(|r| from_row(r, false)).collect();
            Ok(json!({"packets":packets,"truncated":rows.len()>100,"limit":100}))
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    csrf: String,
    project: String,
    start: f64,
    end: f64,
    reviewer_username: Option<String>,
    program_slug: Option<String>,
}
pub async fn preview(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(f): Json<Preview>) -> Response {
    response(async {
        let s=signed(s)?;s.check_csrf(&f.csrf)?;
        if !f.start.is_finite() || !f.end.is_finite() || f.start<=0.0 || f.end<=f.start || f.end-f.start>92.0*86400.0 || f.end>now()+1.0 {
            return Err(err(StatusCode::BAD_REQUEST,"choose a past range of at most 92 days"));
        }
        if f.project.trim().is_empty() || f.project.len()>200 {return Err(err(StatusCode::BAD_REQUEST,"choose one project"));}
        limits::check(&st,Bucket::Export,&s.user.id.to_string())?;
        let mut db=st.pool.get().await?;
        let tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).start().await?;
        // A user lock serializes previews against retention and limits outstanding drafts.
        let retained:f64=tx.query_one("SELECT retained_from FROM users WHERE id=$1 FOR NO KEY UPDATE",&[&s.user.id]).await?.get(0);
        if f.start<retained {return Err(err(StatusCode::BAD_REQUEST,"range starts before retained history"));}
        let count:i64=tx.query_one("SELECT count(*) FROM evidence_packets WHERE user_id=$1 AND status IN ('draft','submitted') AND expires_at>now()",&[&s.user.id]).await?.get(0);
        if count>=MAX_PACKETS {return Err(err(StatusCode::CONFLICT,"revoke an active packet before creating another"));}
        let names=crate::aliases::canonical_list(&tx,s.user.id,&[f.project.clone()]).await?;
        let project=names.first().ok_or_else(||err(StatusCode::BAD_REQUEST,"choose one project"))?.clone();
        let exists=tx.query_opt("SELECT 1 FROM projects WHERE user_id=$1 AND (id=$2 OR id IN (SELECT alias FROM project_aliases WHERE user_id=$1 AND canonical=$2)) LIMIT 1",&[&s.user.id,&project]).await?;
        if exists.is_none(){return Err(err(StatusCode::NOT_FOUND,"project not found"));}
        // Only explicitly saved owner metadata is captured. This value is hashed
        // with the snapshot and must not follow later project settings changes.
        let metadata=tx.query_opt("SELECT display_name,repo_url FROM projects WHERE user_id=$1 AND id=$2 AND metadata_saved_at IS NOT NULL",&[&s.user.id,&project]).await?;
        let project_metadata=json!({
            "display_name":metadata.as_ref().and_then(|r|r.get::<_,Option<String>>("display_name")),
            "repo_url":metadata.as_ref().and_then(|r|r.get::<_,Option<String>>("repo_url"))
        });
        let reviewer_id=if let Some(name)=f.reviewer_username.as_deref().filter(|n|!n.trim().is_empty()) {
            let r=tx.query_opt("SELECT id FROM users WHERE username=lower($1) AND role IN ('reviewer','admin') AND id<>$2",&[&name.trim(),&s.user.id]).await?.ok_or_else(||err(StatusCode::BAD_REQUEST,"reviewer unavailable"))?;
            Some(r.get::<_,i64>(0))
        }else{None};
        let program_id=if let Some(slug)=f.program_slug.as_deref().filter(|n|!n.trim().is_empty()) {
            Some(tx.query_opt("SELECT id FROM programs WHERE slug=$1",&[&slug.trim()]).await?.ok_or_else(||err(StatusCode::BAD_REQUEST,"program unavailable"))?.get::<_,i64>(0))
        }else{None};
        if reviewer_id.is_none() && program_id.is_none(){return Err(err(StatusCode::BAD_REQUEST,"choose a reviewer or program"));}
        let report=crate::accounting::load(&tx,s.user.id,f.start,f.end,Some(&project),None).await?;
        if report.segments.len()>MAX_SEGMENTS{return Err(err(StatusCode::PAYLOAD_TOO_LARGE,"choose a shorter range for this packet"));}
        let claimed=report.buckets.counted_s();
        let rows=tx.query("SELECT c.sha,c.ts,c.files,c.verified FROM commits c LEFT JOIN project_aliases a ON a.user_id=c.user_id AND a.alias=c.project WHERE c.user_id=$1 AND COALESCE(a.canonical,c.project)=$2 AND c.ts>=$3 AND c.ts<$4 ORDER BY c.ts,c.sha LIMIT 1001",&[&s.user.id,&project,&f.start,&f.end]).await?;
        let commits:Vec<Value>=rows.iter().take(1000).map(|r|json!({"sha":r.get::<_,String>(0),"at":r.get::<_,f64>(1),"files":r.get::<_,i32>(2),"verified":r.get::<_,bool>(3)})).collect();
        let snapshot=json!({"schema_version":1,"owner_username":s.user.username,"project":project,"project_metadata":project_metadata,"start":f.start,"end":f.end,"generated_at":now(),
            "accounting":report,"counted_s":claimed,"commits":commits,"commits_truncated":rows.len()>1000,
            "recipient":{"reviewer_username":f.reviewer_username,"program_slug":f.program_slug},
            "limitations":["Timing signals do not prove learning or truthful device input.","Agent-only and unknown intervals are excluded from the claim.","No prompt text, source content, paths or unrelated project activity is included.","A reviewer decision does not confirm a Unified Projects DB record."]});
        let encoded=serde_json::to_string(&snapshot)?;
        if encoded.len()>MAX_PACKET_BYTES{return Err(err(StatusCode::PAYLOAD_TOO_LARGE,"choose a shorter range for this packet"));}
        let id=random_token("ep_")?;let digest=hash(&encoded);
        tx.execute("INSERT INTO evidence_packets(id,user_id,project,start_ts,end_ts,reviewer_id,program_id,snapshot,snapshot_hash,claimed_seconds) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",&[&id,&s.user.id,&project,&f.start,&f.end,&reviewer_id,&program_id,&snapshot,&digest,&claimed]).await?;
        audit::log(&tx,Some(s.user.id),"evidence.preview",Some(s.user.id),json!({"packet_id":id,"snapshot_hash":digest})).await?;
        let p=packet(&tx,&id,false).await?;tx.commit().await?;Ok(json!({"packet":p}))
    }.await)
}

pub async fn get(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<String>) -> Response {
    response(
        async {
            let s = signed(s)?;
            let mut db = st.pool.get().await?;
            let tx = db.transaction().await?;
            let p = packet(&tx, &id, true).await?;
            if p.user_id != s.user.id && !may_review(&p, &s) {
                return Err(not_found());
            }
            audit::log(&tx, Some(s.user.id), "evidence.view", Some(p.user_id), json!({"packet_id":id})).await?;
            tx.commit().await?;
            Ok(json!({"packet":p}))
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    csrf: String,
    expected_hash: String,
}
pub async fn submit(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<String>, Json(f): Json<Submit>) -> Response {
    response(
        async {
            let s = signed(s)?;
            s.check_csrf(&f.csrf)?;
            let mut db = st.pool.get().await?;
            let tx = db.transaction().await?;
            let p = packet(&tx, &id, true).await?;
            if p.user_id != s.user.id {
                return Err(not_found());
            }
            if p.snapshot_hash != f.expected_hash {
                return Err(err(StatusCode::CONFLICT, "preview changed; review the packet again"));
            }
            if p.status == "submitted" {
                tx.commit().await?;
                return Ok(json!({"packet":p}));
            }
            if p.status != "draft" || (p.reviewer_id.is_none() && p.program_id.is_none()) {
                return Err(err(StatusCode::CONFLICT, "packet is no longer available to submit"));
            }
            tx.execute("UPDATE evidence_packets SET status='submitted',submitted_at=now(),expires_at=now()+interval '30 days' WHERE id=$1", &[&id]).await?;
            audit::log(&tx, Some(s.user.id), "evidence.submit", Some(s.user.id), json!({"packet_id":id,"snapshot_hash":p.snapshot_hash})).await?;
            let p = packet(&tx, &id, false).await?;
            tx.commit().await?;
            Ok(json!({"packet":p}))
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Csrf {
    csrf: String,
}
pub async fn revoke(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<String>, Json(f): Json<Csrf>) -> Response {
    response(
        async {
            let s = signed(s)?;
            s.check_csrf(&f.csrf)?;
            let mut db = st.pool.get().await?;
            let tx = db.transaction().await?;
            let p = packet(&tx, &id, true).await?;
            if p.user_id != s.user.id {
                return Err(not_found());
            }
            tx.execute("UPDATE evidence_packets SET status='revoked',revoked_at=COALESCE(revoked_at,now()) WHERE id=$1", &[&id]).await?;
            audit::log(&tx, Some(s.user.id), "evidence.revoke", Some(s.user.id), json!({"packet_id":id})).await?;
            let p = packet(&tx, &id, false).await?;
            tx.commit().await?;
            Ok(json!({"packet":p}))
        }
        .await,
    )
}

async fn program(st: &St, h: &HeaderMap) -> Res<Key> {
    let token = bearer(h).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "program key required"))?;
    let k = programs::key_by_token(st, &token).await?.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "program key required"))?;
    limits::check(st, Bucket::Program, &k.id.to_string())?;
    Ok(k)
}

pub async fn program_get(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    response(
        async {
            let k = program(&st, &h).await?;
            let mut db = st.pool.get().await?;
            let tx = db.transaction().await?;
            let p = packet(&tx, &id, true).await?;
            if !may_program(&p, &k) {
                return Err(not_found());
            }
            audit::log(&tx, None, "evidence.program_view", Some(p.user_id), json!({"packet_id":id,"key_id":k.id,"program_id":k.program_id})).await?;
            tx.commit().await?;
            Ok(json!({"packet":p}))
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    csrf: Option<String>,
    decision: String,
    reason: String,
    supported_seconds: Option<f64>,
}
async fn decide(st: &St, id: &str, f: Decision, s: Option<Session>, k: Option<Key>) -> Res<Value> {
    if !["accepted", "rejected", "needs_changes"].contains(&f.decision.as_str()) || f.reason.trim().is_empty() || f.reason.len() > 2000 {
        return Err(err(StatusCode::BAD_REQUEST, "choose a decision and give a reason of at most 2000 bytes"));
    }
    let mut db = st.pool.get().await?;
    let tx = db.transaction().await?;
    let p = packet(&tx, id, true).await?;
    if !s.as_ref().is_some_and(|s| may_review(&p, s)) && !k.as_ref().is_some_and(|k| may_program(&p, k)) {
        return Err(not_found());
    }
    if f.supported_seconds.is_some_and(|seconds| !seconds.is_finite() || seconds < 0.0 || seconds > p.claimed_seconds + 1e-6) {
        return Err(err(StatusCode::BAD_REQUEST, "supported time must be between zero and the submitted claim"));
    }
    let actor = s.as_ref().map(|s| s.user.id);
    let key = k.as_ref().map(|k| k.id);
    tx.execute(
        "INSERT INTO evidence_decisions(packet_id,actor_id,program_key_id,decision,reason,supported_seconds) VALUES($1,$2,$3,$4,$5,$6)",
        &[&id, &actor, &key, &f.decision, &f.reason.trim(), &f.supported_seconds],
    )
    .await?;
    audit::log(&tx, actor, "evidence.decision", Some(p.user_id), json!({"packet_id":id,"key_id":key,"decision":f.decision})).await?;
    let p = packet(&tx, id, false).await?;
    tx.commit().await?;
    Ok(json!({"packet":p}))
}
pub async fn decision(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<String>, Json(f): Json<Decision>) -> Response {
    response(
        async {
            let s = signed(s)?;
            s.check_csrf(f.csrf.as_deref().unwrap_or(""))?;
            decide(&st, &id, f, Some(s), None).await
        }
        .await,
    )
}
pub async fn program_decision(State(st): State<St>, h: HeaderMap, Path(id): Path<String>, Json(f): Json<Decision>) -> Response {
    response(
        async {
            let k = program(&st, &h).await?;
            decide(&st, &id, f, None, Some(k)).await
        }
        .await,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    csrf: Option<String>,
    external_record_id: String,
    status: String,
    weighted_projects: f64,
    accepted_seconds: f64,
    confirmation_source: String,
    expected_revision: i32,
}
async fn record_acceptance(st: &St, id: &str, f: Acceptance, s: Option<Session>, k: Option<Key>) -> Res<Value> {
    if !["confirmed", "unverified", "rejected"].contains(&f.status.as_str())
        || !f.weighted_projects.is_finite()
        || f.weighted_projects < 0.0
        || f.weighted_projects > 1e9
        || !f.accepted_seconds.is_finite()
        || f.accepted_seconds < 0.0
        || f.expected_revision < 0
    {
        return Err(err(StatusCode::BAD_REQUEST, "invalid acceptance values"));
    }
    let external = f.external_record_id.trim();
    if external.is_empty()
        || external.len() > 200
        || external.chars().any(char::is_control)
        || f.confirmation_source.len() > 1000
        || !reqwest::Url::parse(&f.confirmation_source)
            .is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some() && u.username().is_empty() && u.password().is_none())
    {
        return Err(err(StatusCode::BAD_REQUEST, "provide an external record ID and HTTPS confirmation source"));
    }
    let mut db = st.pool.get().await?;
    let tx = db.transaction().await?;
    let p = packet(&tx, id, true).await?;
    if !s.as_ref().is_some_and(|s| may_review(&p, s)) && !k.as_ref().is_some_and(|k| may_program(&p, k)) {
        return Err(not_found());
    }
    let program_id = p.program_id.ok_or_else(|| err(StatusCode::BAD_REQUEST, "the submitted packet must name a program"))?;
    if f.accepted_seconds > p.claimed_seconds + 1e-6 {
        return Err(err(StatusCode::BAD_REQUEST, "accepted time cannot exceed the submitted claim"));
    }
    let actor = s.as_ref().map(|s| s.user.id);
    let key = k.as_ref().map(|k| k.id);
    let existing = tx.query_opt("SELECT packet_id,current_revision FROM acceptance_records WHERE external_record_id=$1 FOR UPDATE", &[&external]).await?;
    let revision = if let Some(row) = existing {
        if row.get::<_, String>(0) != id {
            return Err(err(StatusCode::CONFLICT, "external record already belongs to another packet"));
        }
        let current: i32 = row.get(1);
        if current != f.expected_revision {
            return Err(err(StatusCode::CONFLICT, "acceptance revision changed; reload it"));
        }
        current.checked_add(1).ok_or_else(|| err(StatusCode::CONFLICT, "revision limit reached"))?
    } else {
        if f.expected_revision != 0 {
            return Err(err(StatusCode::CONFLICT, "acceptance record does not exist"));
        }
        if tx.query_opt("SELECT 1 FROM acceptance_records WHERE packet_id=$1", &[&id]).await?.is_some() {
            return Err(err(StatusCode::CONFLICT, "this packet already has an external record; correct that record"));
        }
        let created = tx
            .query_opt(
                "INSERT INTO acceptance_records(external_record_id,packet_id,program_id) VALUES($1,$2,$3) ON CONFLICT DO NOTHING RETURNING external_record_id",
                &[&external, &id, &program_id],
            )
            .await?;
        if created.is_none() {
            return Err(err(StatusCode::CONFLICT, "external record already exists"));
        }
        1
    };
    tx.execute("INSERT INTO acceptance_revisions(external_record_id,revision,status,weighted_projects,accepted_seconds,confirmation_source,actor_id,program_key_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",&[&external,&revision,&f.status,&f.weighted_projects,&f.accepted_seconds,&f.confirmation_source,&actor,&key]).await?;
    tx.execute("UPDATE acceptance_records SET current_revision=$2 WHERE external_record_id=$1", &[&external, &revision]).await?;
    audit::log(&tx, actor, "evidence.acceptance", Some(p.user_id), json!({"packet_id":id,"revision":revision,"status":f.status,"key_id":key})).await?;
    let p = packet(&tx, id, false).await?;
    tx.commit().await?;
    Ok(json!({"packet":p}))
}
pub async fn acceptance(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(id): Path<String>, Json(f): Json<Acceptance>) -> Response {
    response(
        async {
            let s = signed(s)?;
            s.check_csrf(f.csrf.as_deref().unwrap_or(""))?;
            record_acceptance(&st, &id, f, Some(s), None).await
        }
        .await,
    )
}
pub async fn program_acceptance(State(st): State<St>, h: HeaderMap, Path(id): Path<String>, Json(f): Json<Acceptance>) -> Response {
    response(
        async {
            let k = program(&st, &h).await?;
            record_acceptance(&st, &id, f, None, Some(k)).await
        }
        .await,
    )
}

#[derive(Deserialize)]
pub struct LedgerQ {
    scope: Option<String>,
}
pub async fn ledger(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<LedgerQ>) -> Response {
    response(async {
        let s=signed(s)?;let service=q.scope.as_deref()==Some("service");
        if service&&!s.user.is_admin(){return Err(err(StatusCode::FORBIDDEN,"administrator access required"));}
        if q.scope.as_deref().is_some_and(|v|v!="account"&&v!="service"){return Err(err(StatusCode::BAD_REQUEST,"invalid ledger scope"));}
        let mut db=st.pool.get().await?;
        let tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).start().await?;
        let source="FROM acceptance_records a JOIN acceptance_revisions v ON v.external_record_id=a.external_record_id AND v.revision=a.current_revision JOIN evidence_packets p ON p.id=a.packet_id JOIN programs g ON g.id=a.program_id WHERE ($2 OR p.user_id=$1)";
        let rows=tx.query(&format!("SELECT jsonb_build_object('external_record_id',a.external_record_id,'packet_id',a.packet_id,'program',g.slug,'project',p.project,'revision',v.revision,'status',v.status,'weighted_projects',v.weighted_projects,'accepted_seconds',v.accepted_seconds,'confirmation_source',v.confirmation_source,'confirmed_at',extract(epoch from v.at)) {source} ORDER BY v.at DESC LIMIT 1001"),&[&s.user.id,&service]).await?;
        let totals=tx.query_one(&format!("SELECT COALESCE(sum(v.weighted_projects) FILTER(WHERE v.status='confirmed'),0)::float8,COALESCE(sum(v.accepted_seconds) FILTER(WHERE v.status='confirmed'),0)::float8,count(*) FILTER(WHERE v.status='confirmed') {source}"),&[&s.user.id,&service]).await?;
        let records:Vec<Value>=rows.iter().take(1000).map(|r|r.get(0)).collect();let seconds:f64=totals.get(1);
        if service {audit::log(&tx,Some(s.user.id),"evidence.service_ledger",None,json!({"scope":"service"})).await?;}
        tx.commit().await?;
        Ok(json!({"records":records,"truncated":rows.len()>1000,"totals":{"weighted_projects":totals.get::<_,f64>(0),"accepted_seconds":seconds,"accepted_hours":seconds/3600.0,"confirmed_records":totals.get::<_,i64>(2)},"scope":if service{"service"}else{"account"},"coverage":"confirmed_records_in_this_service_only","counting_rule_status":"unverified","targets":{"weighted_projects":1000,"accepted_hours":10000}}))
    }.await)
}
