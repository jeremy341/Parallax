//! The program tool's endpoints for everything around the reviews: a person's programs, invites, the team, the settings
//! and what a developer needs. Membership is the only way in; to anyone else a program does not exist.

use std::collections::HashSet;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use deadpool_postgres::GenericClient;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::forms::{self, SavedReply};
use crate::api::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::submissions::{body, checks, needed, not_found, refuse, text};
use crate::util::{clean, err, hash, random_token, refused_or_internal, Res};
use crate::webhooks::{self, MAX_ENDPOINTS, PROGRAM_EVENTS, TEST_EVENT};
use crate::{audit, connections, outbound, programs, St};

const INVITE_PREFIX: &str = "inv_";
const INVITE_DAYS: i32 = 7;
const LIVE_INVITES: i64 = 50;
const LIVE_KEYS: i64 = 20;
const ABOUT_MAX: usize = 1000;

type Form = Result<Json<Value>, JsonRejection>;

/// The signed-in person as a member of one program.
pub struct Member {
    pub session: Session,
    pub program: i64,
    pub slug: String,
    pub name: String,
    pub role: String,
    pub markers: Vec<String>,
    pub can: Can,
    /// There are guidelines they have not read in their newest version.
    pub unread: bool,
}

/// What a role and its markers allow. The workspace flags and every write go by this.
#[derive(Clone, Copy, Serialize)]
pub struct Can {
    /// Claim and decide.
    pub review: bool,
    /// Second looks.
    #[serde(rename = "final")]
    pub fin: bool,
    /// See and write fraud scores.
    pub fraud: bool,
    pub lead: bool,
}

impl Can {
    pub fn of(role: &str, markers: &[String]) -> Can {
        let has = |marker: &str| markers.iter().any(|m| m == marker);
        let lead = role == "lead";
        let review = role != "fraud" && !has("no_review");
        Can { review, fin: review && (lead || has("final")), fraud: lead || role == "fraud" || has("final"), lead }
    }
}

impl Member {
    pub fn id(&self) -> i64 {
        self.session.user.id
    }

    pub fn needs_lead(&self) -> Res<()> {
        if self.can.lead {
            Ok(())
        } else {
            Err(err(StatusCode::FORBIDDEN, "Only a lead can do that."))
        }
    }
}

/// Someone who is not a member, or is banned, gets what a program that does not exist gets.
pub async fn member(st: &St, session: Option<Session>, slug: &str) -> Res<Member> {
    let session = signed(session)?;
    let r = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT p.id, p.slug, p.name, m.role, m.markers, p.guidelines <> '' AND m.guidelines_read < p.guidelines_version
             FROM programs p
             JOIN program_members m ON m.program_id = p.id JOIN users u ON u.id = m.user_id
             WHERE p.slug = $1 AND m.user_id = $2 AND u.trust <> 'banned'",
            &[&slug, &session.user.id],
        )
        .await?
        .ok_or_else(not_found)?;
    let (role, markers): (String, Vec<String>) = (r.get(3), r.get(4));
    let can = Can::of(&role, &markers);
    Ok(Member { session, program: r.get(0), slug: r.get(1), name: r.get(2), role, markers, can, unread: r.get(5) })
}

async fn lead(st: &St, session: Option<Session>, slug: &str) -> Res<Member> {
    let m = member(st, session, slug).await?;
    m.needs_lead()?;
    Ok(m)
}

/// A lead's write: who they are, and the body once its session token has been checked.
async fn lead_write<T: serde::de::DeserializeOwned>(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<(Member, T)> {
    let m = lead(st, s, slug).await?;
    let f = body(&m.session, form)?;
    Ok((m, f))
}

pub fn routes() -> Router<St> {
    let small = || DefaultBodyLimit::max(16 * 1024);
    Router::new()
        .route("/api/programs", get(home).post(create))
        .route("/api/programs/invites/{code}", get(invitation).post(join))
        .route("/api/programs/{p}/settings", get(settings).post(save).layer(DefaultBodyLimit::max(256 * 1024)))
        .route("/api/programs/{p}/team", get(team))
        .route("/api/programs/{p}/team/invite", post(invite).layer(small()))
        .route("/api/programs/{p}/team/uninvite", post(uninvite).layer(small()))
        .route("/api/programs/{p}/team/role", post(role).layer(small()))
        .route("/api/programs/{p}/team/markers", post(markers).layer(small()))
        .route("/api/programs/{p}/team/remove", post(remove).layer(small()))
        .route("/api/programs/{p}/developers", get(developers))
        .route("/api/programs/{p}/developers/addresses", post(addresses).layer(small()))
        .route("/api/programs/{p}/developers/form", post(submit_form).layer(small()))
        .route("/api/programs/{p}/developers/secret", post(secret).layer(small()))
        .route("/api/programs/{p}/developers/keys", post(new_key).layer(small()))
        .route("/api/programs/{p}/developers/keys/revoke", post(revoke_key).layer(small()))
        .route("/api/programs/{p}/developers/webhooks", post(new_webhook).layer(small()))
        .route("/api/programs/{p}/developers/webhooks/delete", post(delete_webhook).layer(small()))
        .route("/api/programs/{p}/developers/webhooks/test", post(test_webhook).layer(small()))
        .route("/api/programs/{p}/developers/deliveries/resend", post(resend).layer(small()))
}

async fn made(c: &impl GenericClient, user_id: i64) -> Res<i64> {
    Ok(c.query_one("SELECT count(*) FROM programs WHERE created_by = $1", &[&user_id]).await?.get(0))
}

async fn home_body(st: &St, s: Option<Session>) -> Res<Value> {
    let s = signed(s)?;
    let c = st.pool.get().await?;
    let banned: bool = c.query_one("SELECT trust = 'banned' FROM users WHERE id = $1", &[&s.user.id]).await?.get(0);
    let programs: Vec<Value> = c
        .query(
            "SELECT p.slug, p.name, m.role, p.verified,
                    (SELECT count(*) FROM submissions x WHERE x.program_id = p.id AND x.status = 'waiting')
             FROM program_members m JOIN programs p ON p.id = m.program_id WHERE m.user_id = $1 ORDER BY p.name, p.slug",
            &[&s.user.id],
        )
        .await?
        .iter()
        .filter(|_| !banned)
        .map(|r| {
            json!({ "slug": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "role": r.get::<_, &str>(2),
                    "verified": r.get::<_, bool>(3), "waiting": r.get::<_, i64>(4) })
        })
        .collect();
    Ok(json!({
        "user": { "username": s.user.username, "name": s.user.display_name },
        "csrf": s.csrf(),
        "programs": programs,
        "can_create": !banned && made(&c, s.user.id).await? < programs::MAX_MADE,
    }))
}

async fn home(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(home_body(&st, s).await)
}

#[derive(Deserialize)]
struct CreateForm {
    slug: String,
    name: String,
}

async fn create_body(st: &St, s: Option<Session>, form: Form) -> Res<Value> {
    let s = signed(s)?;
    let f: CreateForm = body(&s, form)?;
    let slug = f.slug.trim();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two requests at once can't both fit under the limit.
    let r = tx.query_one("SELECT trust = 'banned' FROM users WHERE id = $1 FOR NO KEY UPDATE", &[&s.user.id]).await?;
    if r.get(0) {
        return Err(err(StatusCode::FORBIDDEN, "A banned account cannot make a program."));
    }
    if made(&tx, s.user.id).await? >= programs::MAX_MADE {
        return Err(refuse(&format!("You can make up to {} programs.", programs::MAX_MADE)));
    }
    let id = programs::insert(&tx, Some(s.user.id), slug, &f.name, "web").await.map_err(refused_or_internal)?;
    tx.execute("INSERT INTO program_members (program_id, user_id, role) VALUES ($1, $2, 'lead')", &[&id, &s.user.id]).await?;
    tx.commit().await?;
    Ok(json!({ "slug": slug }))
}

async fn create(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, form: Form) -> Response {
    reply(create_body(&st, s, form).await)
}

/// An invite that can still be used: the program, the role and when it runs out.
const INVITE: &str = "SELECT i.id, i.program_id, p.slug, p.name, i.role, (extract(epoch FROM i.expires_at) * 1000)::bigint
    FROM program_invites i JOIN programs p ON p.id = i.program_id
    WHERE i.code_hash = $1 AND i.used_at IS NULL AND i.expires_at > now()";

async fn invitation_body(st: &St, s: Option<Session>, code: &str) -> Res<Value> {
    let s = signed(s)?;
    let c = st.pool.get().await?;
    let r = c.query_opt(INVITE, &[&hash(code)]).await?.ok_or_else(not_found)?;
    let program: i64 = r.get(1);
    let member = c
        .query_opt("SELECT 1 FROM program_members WHERE program_id = $1 AND user_id = $2", &[&program, &s.user.id])
        .await?
        .is_some();
    Ok(json!({ "program": { "slug": r.get::<_, &str>(2), "name": r.get::<_, &str>(3) }, "role": r.get::<_, &str>(4),
               "expires_ms": r.get::<_, i64>(5), "member": member }))
}

async fn invitation(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(code): Path<String>) -> Response {
    reply(invitation_body(&st, s, &code).await)
}

#[derive(Deserialize)]
struct Empty {}

async fn join_body(st: &St, s: Option<Session>, code: &str, form: Form) -> Res<Value> {
    let s = signed(s)?;
    let Empty {} = body(&s, form)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The row lock makes an invite work once.
    let r = tx.query_opt(&format!("{INVITE} FOR UPDATE OF i"), &[&hash(code)]).await?.ok_or_else(not_found)?;
    let (invite, program, slug, role): (i64, i64, String, String) = (r.get(0), r.get(1), r.get(2), r.get(4));
    if tx.query_one("SELECT trust = 'banned' FROM users WHERE id = $1", &[&s.user.id]).await?.get(0) {
        return Err(err(StatusCode::FORBIDDEN, "A banned account cannot review."));
    }
    // An invite never takes a role away.
    tx.execute(
        "INSERT INTO program_members (program_id, user_id, role, added_by)
         SELECT $1, $2, $3, created_by FROM program_invites WHERE id = $4
         ON CONFLICT (program_id, user_id) DO UPDATE SET role = 'lead' WHERE excluded.role = 'lead'",
        &[&program, &s.user.id, &role, &invite],
    )
    .await?;
    tx.execute("UPDATE program_invites SET used_at = now(), used_by = $2 WHERE id = $1", &[&invite, &s.user.id]).await?;
    audit::log(&tx, Some(s.user.id), "program.member_add", Some(s.user.id), json!({ "program": slug, "role": role, "via": "invite" })).await?;
    programs::event(&tx, program, Some(s.user.id), "Joined with an invite", Some(&role)).await?;
    tx.commit().await?;
    Ok(json!({ "slug": slug }))
}

async fn join(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(code): Path<String>, form: Form) -> Response {
    reply(join_body(&st, s, &code, form).await)
}

async fn settings_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = lead(st, s, slug).await?;
    let c = st.pool.get().await?;
    let r = c
        .query_one(
            "SELECT about, verified, second_look, second_look_hours, second_look_one_in, appeal_days, checks_off, replies
             FROM programs WHERE id = $1",
            &[&m.program],
        )
        .await?;
    let off: Vec<String> = r.get(6);
    let fields = forms::fields(&**c, m.program).await?;
    let checks: Vec<Value> = checks::CATALOGUE
        .iter()
        .map(|(id, level, title, explanation, _)| {
            json!({ "id": id, "title": title, "explanation": explanation, "level": level, "on": !off.iter().any(|o| o == id) })
        })
        .collect();
    Ok(json!({
        "slug": m.slug, "name": m.name, "about": r.get::<_, &str>(0), "verified": r.get::<_, bool>(1),
        "second_look": r.get::<_, bool>(2), "second_look_hours": r.get::<_, i32>(3), "second_look_one_in": r.get::<_, i32>(4),
        "appeal_days": r.get::<_, i32>(5), "checks": checks, "replies": r.get::<_, Value>(7), "fields": fields,
    }))
}

async fn settings(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(settings_body(&st, s, &slug).await)
}

#[derive(Deserialize)]
struct SettingsForm {
    name: String,
    about: String,
    second_look: bool,
    second_look_hours: i32,
    second_look_one_in: i32,
    appeal_days: i32,
    checks_off: Vec<String>,
    replies: Vec<SavedReply>,
}

async fn save_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, SettingsForm) = lead_write(st, s, slug, form).await?;
    let name = needed(&f.name, 80, "name")?;
    let about = text(&f.about, ABOUT_MAX, "description")?;
    if !(0..=10_000).contains(&f.second_look_hours) || !(0..=1000).contains(&f.second_look_one_in) || !(0..=365).contains(&f.appeal_days) {
        return Err(refuse("One of the numbers is out of range."));
    }
    let mut seen = HashSet::new();
    let off: Vec<String> = f.checks_off.into_iter().filter(|id| seen.insert(id.clone())).collect();
    if off.iter().any(|id| !checks::CATALOGUE.iter().any(|c| c.0 == id)) {
        return Err(refuse("There is no such check."));
    }
    let replies = forms::saved_replies(&f.replies)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    tx.execute(
        "UPDATE programs SET name = $2, about = $3, second_look = $4, second_look_hours = $5, second_look_one_in = $6,
             appeal_days = $7, checks_off = $8, replies = $9 WHERE id = $1",
        &[&m.program, &clean(&name, 80), &about, &f.second_look, &f.second_look_hours, &f.second_look_one_in, &f.appeal_days, &off, &replies],
    )
    .await?;
    let detail = json!({ "program": m.slug, "second_look": f.second_look, "second_look_hours": f.second_look_hours,
        "second_look_one_in": f.second_look_one_in, "appeal_days": f.appeal_days, "checks_off": off });
    audit::log(&tx, Some(m.id()), "program.settings", None, detail).await?;
    programs::event(&tx, m.program, Some(m.id()), "Changed the settings", None).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn save(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(save_body(&st, s, &slug, form).await)
}

async fn team_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let c = st.pool.get().await?;
    let members: Vec<Value> = c
        .query(
            "SELECT u.username, u.display_name, x.role, (extract(epoch FROM x.created_at) * 1000)::bigint, u.id, x.markers,
                    count(d.id), (extract(epoch FROM max(d.decided_at)) * 1000)::bigint
             FROM program_members x JOIN users u ON u.id = x.user_id
             LEFT JOIN (submission_decisions d JOIN submissions s ON s.id = d.submission_id)
               ON d.decided_by = x.user_id AND s.program_id = x.program_id
             WHERE x.program_id = $1 GROUP BY x.program_id, x.user_id, u.id ORDER BY x.role, u.username",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "username": r.get::<_, &str>(0), "name": r.get::<_, Option<&str>>(1), "role": r.get::<_, &str>(2),
                    "since_ms": r.get::<_, i64>(3), "you": r.get::<_, i64>(4) == m.id(), "markers": r.get::<_, Vec<String>>(5),
                    "decided": r.get::<_, i64>(6), "last_ms": r.get::<_, Option<i64>>(7) })
        })
        .collect();
    let invites: Vec<Value> = c
        .query(
            "SELECT i.id, i.role, u.username, (extract(epoch FROM i.expires_at) * 1000)::bigint
             FROM program_invites i LEFT JOIN users u ON u.id = i.created_by
             WHERE i.program_id = $1 AND i.used_at IS NULL AND i.expires_at > now() AND $2 ORDER BY i.id",
            &[&m.program, &m.can.lead],
        )
        .await?
        .iter()
        .map(|r| json!({ "id": r.get::<_, i64>(0), "role": r.get::<_, &str>(1), "by": r.get::<_, Option<&str>>(2), "expires_ms": r.get::<_, i64>(3) }))
        .collect();
    let reviewed: Vec<Value> = c
        .query(
            "SELECT u.username, count(*), (extract(epoch FROM max(d.decided_at)) * 1000)::bigint
             FROM submission_decisions d JOIN submissions x ON x.id = d.submission_id JOIN users u ON u.id = d.decided_by
             WHERE x.program_id = $1 GROUP BY u.username ORDER BY count(*) DESC, u.username",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| json!({ "username": r.get::<_, &str>(0), "decided": r.get::<_, i64>(1), "last_ms": r.get::<_, i64>(2) }))
        .collect();
    Ok(json!({ "members": members, "invites": invites, "reviewed": reviewed }))
}

async fn team(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(team_body(&st, s, &slug).await)
}

fn check_role(role: &str) -> Res<()> {
    match role {
        "lead" | "reviewer" | "fraud" => Ok(()),
        _ => Err(refuse("The role is lead, reviewer or fraud.")),
    }
}

#[derive(Deserialize)]
struct InviteForm {
    role: String,
}

async fn invite_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, InviteForm) = lead_write(st, s, slug, form).await?;
    check_role(&f.role)?;
    let code = random_token(INVITE_PREFIX)?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let live: i64 = tx
        .query_one("SELECT count(*) FROM program_invites WHERE program_id = $1 AND used_at IS NULL AND expires_at > now()", &[&m.program])
        .await?
        .get(0);
    if live >= LIVE_INVITES {
        return Err(refuse("Too many invites are open. Remove some first."));
    }
    tx.execute(
        "INSERT INTO program_invites (program_id, code_hash, role, created_by, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5))",
        &[&m.program, &hash(&code), &f.role, &m.id(), &INVITE_DAYS],
    )
    .await?;
    audit::log(&tx, Some(m.id()), "program.invite", None, json!({ "program": m.slug, "role": f.role })).await?;
    programs::event(&tx, m.program, Some(m.id()), "Made an invite", Some(&f.role)).await?;
    tx.commit().await?;
    Ok(json!({ "url": format!("{}/review/join/{code}", st.config.public_url) }))
}

async fn invite(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(invite_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct IdForm {
    id: i64,
}

async fn uninvite_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, IdForm) = lead_write(st, s, slug, form).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    if tx.execute("DELETE FROM program_invites WHERE id = $1 AND program_id = $2 AND used_at IS NULL", &[&f.id, &m.program]).await? == 0 {
        return Err(not_found());
    }
    audit::log(&tx, Some(m.id()), "program.uninvite", None, json!({ "program": m.slug })).await?;
    programs::event(&tx, m.program, Some(m.id()), "Removed an invite", None).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn uninvite(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(uninvite_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct MemberForm {
    username: String,
    /// Left out to remove the member.
    role: Option<String>,
}

/// Changes a member's role, or removes them when there is none. A program always keeps one lead.
async fn change_member(st: &St, m: &Member, f: MemberForm) -> Res<Value> {
    let username = f.username.trim().trim_start_matches('@').to_lowercase();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Changes to one team take turns, so two leads can't both step down.
    tx.query_one("SELECT id FROM programs WHERE id = $1 FOR UPDATE", &[&m.program]).await?;
    let target = tx
        .query_opt(
            "SELECT u.id, x.role = 'lead' FROM program_members x JOIN users u ON u.id = x.user_id
             WHERE x.program_id = $1 AND u.username = $2",
            &[&m.program, &username],
        )
        .await?
        .ok_or_else(not_found)?;
    let (user, was_lead): (i64, bool) = (target.get(0), target.get(1));
    if was_lead && f.role.as_deref() != Some("lead") {
        let leads: i64 = tx
            .query_one("SELECT count(*) FROM program_members WHERE program_id = $1 AND role = 'lead'", &[&m.program])
            .await?
            .get(0);
        if leads <= 1 {
            return Err(refuse("A program needs a lead. Make someone else a lead first."));
        }
    }
    // An invite is as good as its maker's place in the team.
    if f.role.as_deref() != Some("lead") {
        tx.execute("DELETE FROM program_invites WHERE program_id = $1 AND created_by = $2 AND used_at IS NULL", &[&m.program, &user])
            .await?;
    }
    let action = match &f.role {
        Some(role) => {
            tx.execute("UPDATE program_members SET role = $3 WHERE program_id = $1 AND user_id = $2", &[&m.program, &user, role]).await?;
            if role == "fraud" {
                release_claims(&tx, m.program, user).await?;
            }
            "program.member_role"
        }
        None => {
            tx.execute("DELETE FROM program_members WHERE program_id = $1 AND user_id = $2", &[&m.program, &user]).await?;
            release_claims(&tx, m.program, user).await?;
            "program.member_remove"
        }
    };
    audit::log(&tx, Some(m.id()), action, Some(user), json!({ "program": m.slug, "role": f.role })).await?;
    let (text, detail) = match &f.role {
        Some(role) => ("Changed a role", format!("{username}: {role}")),
        None => ("Removed a member", username),
    };
    programs::event(&tx, m.program, Some(m.id()), text, Some(&detail)).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn release_claims(tx: &deadpool_postgres::Transaction<'_>, program: i64, user: i64) -> Res<()> {
    tx.execute("UPDATE submissions SET claimed_by = NULL, claim_until = NULL WHERE program_id = $1 AND claimed_by = $2", &[&program, &user])
        .await?;
    Ok(())
}

#[derive(Deserialize)]
struct MarkersForm {
    username: String,
    markers: Vec<String>,
}

async fn markers_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, mut f): (Member, MarkersForm) = lead_write(st, s, slug, form).await?;
    f.markers.sort();
    f.markers.dedup();
    if f.markers.iter().any(|marker| !["final", "no_review"].contains(&marker.as_str())) {
        return Err(refuse("The markers are final and no_review."));
    }
    let username = f.username.trim().trim_start_matches('@').to_lowercase();
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt(
            "UPDATE program_members x SET markers = $3 FROM users u
             WHERE u.id = x.user_id AND x.program_id = $1 AND u.username = $2 RETURNING x.user_id",
            &[&m.program, &username, &f.markers],
        )
        .await?
        .ok_or_else(not_found)?;
    let user: i64 = r.get(0);
    if f.markers.iter().any(|marker| marker == "no_review") {
        release_claims(&tx, m.program, user).await?;
    }
    audit::log(&tx, Some(m.id()), "program.member_markers", Some(user), json!({ "program": m.slug, "markers": f.markers })).await?;
    let markers = if f.markers.is_empty() { "none".to_string() } else { f.markers.join(", ") };
    programs::event(&tx, m.program, Some(m.id()), "Changed markers", Some(&format!("{username}: {markers}"))).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn markers(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(markers_body(&st, s, &slug, form).await)
}

async fn role_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, MemberForm) = lead_write(st, s, slug, form).await?;
    check_role(f.role.as_deref().unwrap_or_default())?;
    change_member(st, &m, f).await
}

async fn role(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(role_body(&st, s, &slug, form).await)
}

async fn remove_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let mut f: MemberForm = body(&m.session, form)?;
    f.role = None;
    // Anybody may leave; only a lead removes someone else.
    if f.username.trim().trim_start_matches('@').to_lowercase() != m.session.user.username {
        m.needs_lead()?;
    }
    change_member(st, &m, f).await
}

async fn remove(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(remove_body(&st, s, &slug, form).await)
}

async fn developers_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = lead(st, s, slug).await?;
    let c = st.pool.get().await?;
    let p = c
        .query_one(
            "SELECT client_secret_hash IS NOT NULL, redirect_uris,
                    (SELECT count(*) FROM app_grants g WHERE g.program_id = programs.id AND g.revoked_at IS NULL
                       AND g.expires_at > now() AND g.token_hash IS NOT NULL),
                    form_url
             FROM programs WHERE id = $1",
            &[&m.program],
        )
        .await?;
    let keys: Vec<Value> = c
        .query(
            "SELECT prefix, COALESCE(name, ''), (extract(epoch FROM created_at) * 1000)::bigint,
                    (extract(epoch FROM last_used_at) * 1000)::bigint
             FROM api_keys WHERE kind = 'program' AND program_id = $1 AND revoked_at IS NULL ORDER BY id",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| json!({ "prefix": r.get::<_, &str>(0), "name": r.get::<_, &str>(1), "created_ms": r.get::<_, i64>(2), "last_used_ms": r.get::<_, Option<i64>>(3) }))
        .collect();
    let webhooks: Vec<Value> = c
        .query(
            "SELECT id, url, (extract(epoch FROM created_at) * 1000)::bigint, disabled_reason, last_status,
                    (extract(epoch FROM last_attempt_at) * 1000)::bigint
             FROM webhook_endpoints WHERE program_id = $1 ORDER BY id",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "id": r.get::<_, i64>(0), "url": r.get::<_, &str>(1), "created_ms": r.get::<_, i64>(2),
                    "off_reason": r.get::<_, Option<&str>>(3), "last_status": r.get::<_, Option<i32>>(4),
                    "last_attempt_ms": r.get::<_, Option<i64>>(5) })
        })
        .collect();
    let deliveries: Vec<Value> = c
        .query(
            "SELECT d.id, d.endpoint_id, d.event, d.submission_id, d.state, d.attempts, d.last_status, d.last_error,
                    (extract(epoch FROM d.created_at) * 1000)::bigint
             FROM webhook_deliveries d JOIN webhook_endpoints e ON e.id = d.endpoint_id
             WHERE e.program_id = $1 AND d.created_at > now() - interval '7 days' ORDER BY d.id DESC LIMIT 200",
            &[&m.program],
        )
        .await?
        .iter()
        .map(|r| {
            json!({ "id": r.get::<_, i64>(0), "webhook_id": r.get::<_, i64>(1), "event": r.get::<_, &str>(2),
                    "submission_id": r.get::<_, Option<i64>>(3), "state": r.get::<_, &str>(4), "attempts": r.get::<_, i32>(5),
                    "last_status": r.get::<_, Option<i32>>(6), "last_error": r.get::<_, Option<&str>>(7),
                    "created_ms": r.get::<_, i64>(8) })
        })
        .collect();
    Ok(json!({
        "client_id": m.slug, "has_secret": p.get::<_, bool>(0), "addresses": p.get::<_, Vec<String>>(1),
        "connected": p.get::<_, i64>(2), "keys": keys, "webhooks": webhooks, "deliveries": deliveries,
        "form_url": p.get::<_, &str>(3), "submit_url": format!("{}/submit/{}", st.config.public_url, m.slug),
    }))
}

async fn developers(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(developers_body(&st, s, &slug).await)
}

#[derive(Deserialize)]
struct SubmitFormForm {
    url: String,
}

async fn submit_form_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, SubmitFormForm) = lead_write(st, s, slug, form).await?;
    let url = crate::submissions::set_form(&st.pool, m.id(), &m.slug, &f.url).await?;
    Ok(json!({ "form_url": url }))
}

async fn submit_form(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(submit_form_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct AddressForm {
    addresses: Vec<String>,
}

async fn addresses_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, AddressForm) = lead_write(st, s, slug, form).await?;
    let addresses: Vec<String> = f.addresses.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
    let disconnected = connections::set_addresses(&st.pool, Some(m.id()), &m.slug, &addresses, "lead")
        .await
        .map_err(refused_or_internal)?;
    Ok(json!({ "disconnected": disconnected }))
}

async fn addresses(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(addresses_body(&st, s, &slug, form).await)
}

async fn secret_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, Empty {}) = lead_write(st, s, slug, form).await?;
    let secret = connections::new_secret(&st.pool, Some(m.id()), &m.slug, "lead").await.map_err(refused_or_internal)?;
    Ok(json!({ "client_secret": secret }))
}

async fn secret(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(secret_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct KeyForm {
    #[serde(default)]
    name: String,
}

async fn new_key_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, KeyForm) = lead_write(st, s, slug, form).await?;
    let live: i64 = st
        .pool
        .get()
        .await?
        .query_one("SELECT count(*) FROM api_keys WHERE kind = 'program' AND program_id = $1 AND revoked_at IS NULL", &[&m.program])
        .await?
        .get(0);
    if live >= LIVE_KEYS {
        return Err(refuse("Revoke a key before making another."));
    }
    let (key, prefix) = programs::new_key(&st.pool, Some(m.id()), &m.slug, Some(&f.name), "lead").await.map_err(refused_or_internal)?;
    Ok(json!({ "key": key, "prefix": prefix }))
}

async fn new_key(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(new_key_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct PrefixForm {
    prefix: String,
}

async fn revoke_key_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, PrefixForm) = lead_write(st, s, slug, form).await?;
    programs::revoke(&st.pool, Some(m.id()), Some(m.program), &f.prefix, "lead").await.map_err(|e| {
        let mut refused = refused_or_internal(e);
        // Another program's key looks like no key at all.
        if refused.status == StatusCode::BAD_REQUEST {
            refused.status = StatusCode::NOT_FOUND;
        }
        refused
    })?;
    Ok(json!({ "saved": true }))
}

async fn revoke_key(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(revoke_key_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct UrlForm {
    url: String,
}

/// The address as it is kept, with its host. Checked now so a mistake shows at once; each delivery checks it again.
async fn target(st: &St, url: &str) -> Res<(String, String)> {
    let refused = |r: outbound::Refused| refuse(r.message());
    let local = outbound::parse_local_target(url).filter(|_| st.config.local_webhooks);
    let url = match local {
        Some(url) => url,
        None => {
            let url = outbound::parse_target(url).map_err(refused)?;
            outbound::public_address(url.host_str().unwrap_or_default()).await.map_err(refused)?;
            url
        }
    };
    let host = url.host_str().unwrap_or_default().to_string();
    Ok((url.to_string(), host))
}

async fn new_webhook_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, UrlForm) = lead_write(st, s, slug, form).await?;
    let (url, host) = target(st, &f.url).await?;
    let secret = random_token("whsec_")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two at once can't both fit under the limit.
    tx.query_one("SELECT id FROM programs WHERE id = $1 FOR UPDATE", &[&m.program]).await?;
    let count: i64 = tx.query_one("SELECT count(*) FROM webhook_endpoints WHERE program_id = $1", &[&m.program]).await?.get(0);
    if count >= MAX_ENDPOINTS {
        return Err(refuse(&format!("A program can have up to {MAX_ENDPOINTS} webhooks. Delete one to add another.")));
    }
    let events: &[&str] = &PROGRAM_EVENTS;
    let id: i64 = tx
        .query_one(
            "INSERT INTO webhook_endpoints (program_id, url, host, events, secret) VALUES ($1, $2, $3, $4, $5) RETURNING id",
            &[&m.program, &url, &host, &events, &secret],
        )
        .await?
        .get(0);
    // The audit row names the host, never the URL or the secret.
    audit::log(&tx, Some(m.id()), "program.webhook_create", None, json!({ "program": m.slug, "id": id, "host": host })).await?;
    programs::event(&tx, m.program, Some(m.id()), "Added a webhook", Some(&host)).await?;
    tx.commit().await?;
    Ok(json!({ "id": id, "secret": secret }))
}

async fn new_webhook(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(new_webhook_body(&st, s, &slug, form).await)
}

async fn delete_webhook_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, IdForm) = lead_write(st, s, slug, form).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let host: String = tx
        .query_opt("DELETE FROM webhook_endpoints WHERE id = $1 AND program_id = $2 RETURNING host", &[&f.id, &m.program])
        .await?
        .ok_or_else(not_found)?
        .get(0);
    audit::log(&tx, Some(m.id()), "program.webhook_delete", None, json!({ "program": m.slug, "id": f.id, "host": host })).await?;
    programs::event(&tx, m.program, Some(m.id()), "Removed a webhook", Some(&host)).await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn delete_webhook(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(delete_webhook_body(&st, s, &slug, form).await)
}

const OFF: &str = "This webhook was switched off after repeated failures. Delete it and add it again.";

async fn test_webhook_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, IdForm) = lead_write(st, s, slug, form).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The row lock makes two requests at once take turns.
    let r = tx
        .query_opt(
            "SELECT disabled_at IS NOT NULL FROM webhook_endpoints WHERE id = $1 AND program_id = $2 FOR NO KEY UPDATE",
            &[&f.id, &m.program],
        )
        .await?
        .ok_or_else(not_found)?;
    if r.get(0) {
        return Err(err(StatusCode::CONFLICT, OFF));
    }
    // One at a time, so a slow receiver can't be loaded with tests that hold up everyone else's deliveries.
    let waiting = tx
        .query_opt("SELECT 1 FROM webhook_deliveries WHERE endpoint_id = $1 AND event = $2 AND state = 'pending'", &[&f.id, &TEST_EVENT])
        .await?;
    if waiting.is_some() {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "A test is already waiting for this webhook. Try again after it is sent."));
    }
    let data = json!({ "message": "This is a test event from Parallax." });
    tx.execute(
        "INSERT INTO webhook_deliveries (endpoint_id, event, payload) VALUES ($1, $2, $3)",
        &[&f.id, &TEST_EVENT, &webhooks::envelope(TEST_EVENT, data)],
    )
    .await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn test_webhook(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(test_webhook_body(&st, s, &slug, form).await)
}

/// Sends one delivery again as it was: the same id and body, so a receiver can tell it has had it.
async fn resend_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let (m, f): (Member, IdForm) = lead_write(st, s, slug, form).await?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt(
            "SELECT e.disabled_at IS NOT NULL, d.state = 'pending' FROM webhook_deliveries d
             JOIN webhook_endpoints e ON e.id = d.endpoint_id WHERE d.id = $1 AND e.program_id = $2 FOR UPDATE OF d",
            &[&f.id, &m.program],
        )
        .await?
        .ok_or_else(not_found)?;
    if r.get(0) {
        return Err(err(StatusCode::CONFLICT, OFF));
    }
    if r.get(1) {
        return Err(err(StatusCode::CONFLICT, "This delivery is already waiting to be sent."));
    }
    tx.execute(
        "UPDATE webhook_deliveries SET state = 'pending', attempts = 0, next_attempt_at = now(), leased_until = NULL,
             finished_at = NULL, created_at = now() WHERE id = $1",
        &[&f.id],
    )
    .await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn resend(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(resend_body(&st, s, &slug, form).await)
}
