//! Friend boards. A person makes one and hands out its invite; whoever joins sees each member's name, counted time
//! (today, last 7 days, this month, by the leaderboard's days) and streak, and they see theirs. Joining is the choice,
//! so a private profile can be on one. No projects, languages or times of day. Banned people are left out, and can't join:
//! they have no session.

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::app::{reply, signed};
use crate::auth::{MaybeSignedIn, Session};
use crate::limits::{self, Bucket};
use crate::util::{b64url, clean, err, random_bytes, Res};
use crate::St;

/// Boards one person can have made, and can be on in all.
const MAX_MADE: i64 = 10;
const MAX_ON: i64 = 30;
const MAX_MEMBERS: i64 = 50;
const NAME_MAX: usize = 64;

pub fn routes() -> Router<St> {
    Router::new()
        .route("/api/app/boards", get(list).post(make))
        .route("/api/app/boards/board", get(board))
        .route("/api/app/boards/invite", get(invite))
        .route("/api/app/boards/join", post(join))
        .route("/api/app/boards/leave", post(leave))
        .route("/api/app/boards/remove", post(remove))
        .route("/api/app/boards/rename", post(rename))
        .route("/api/app/boards/renew", post(renew))
        .route("/api/app/boards/delete", post(delete))
}

fn no_board() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "No such board.")
}

fn no_invite() -> crate::util::AppError {
    err(StatusCode::NOT_FOUND, "This invite doesn't work. Ask for a new link.")
}

fn code() -> anyhow::Result<String> {
    Ok(b64url(&random_bytes::<16>()?))
}

fn board_name(raw: &str) -> Res<String> {
    let name = clean(raw, NAME_MAX);
    if name.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Give the board a name."));
    }
    Ok(name)
}

async fn list_body(st: &St, s: Option<Session>) -> Res<Value> {
    let u = signed(s)?.user;
    let rows = st
        .pool
        .get()
        .await?
        .query(
            "SELECT b.id, b.name, b.owner_id = $1, o.username,
                    (SELECT count(*) FROM board_members x JOIN users xu ON xu.id = x.user_id WHERE x.board_id = b.id AND xu.trust <> 'banned')
             FROM board_members m JOIN boards b ON b.id = m.board_id JOIN users o ON o.id = b.owner_id
             WHERE m.user_id = $1 AND o.trust <> 'banned' ORDER BY lower(b.name), b.id",
            &[&u.id],
        )
        .await?;
    let boards: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "id": r.get::<_, i64>(0), "name": r.get::<_, String>(1), "owner": r.get::<_, bool>(2),
                "owner_username": r.get::<_, String>(3), "members": r.get::<_, i64>(4) })
        })
        .collect();
    Ok(json!({ "boards": boards, "max_made": MAX_MADE, "max_joined": MAX_ON, "max_members": MAX_MEMBERS }))
}

async fn list(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn) -> Response {
    reply(list_body(&st, s).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MakeRequest {
    name: String,
    csrf: String,
}

async fn make_body(st: &St, s: Option<Session>, req: MakeRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let name = board_name(&req.name)?;
    let user_id = s.user.id;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // Locked so two requests at once can't both fit under the limit.
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    let counts = tx
        .query_one(
            "SELECT (SELECT count(*) FROM boards WHERE owner_id = $1), (SELECT count(*) FROM board_members WHERE user_id = $1)",
            &[&user_id],
        )
        .await?;
    if counts.get::<_, i64>(0) >= MAX_MADE {
        return Err(err(StatusCode::CONFLICT, &format!("You can make up to {MAX_MADE} boards. Delete one to make another.")));
    }
    if counts.get::<_, i64>(1) >= MAX_ON {
        return Err(err(StatusCode::CONFLICT, &format!("You can be on up to {MAX_ON} boards. Leave one to make another.")));
    }
    let code = code()?;
    let id: i64 = tx.query_one("INSERT INTO boards (owner_id, name, code) VALUES ($1, $2, $3) RETURNING id", &[&user_id, &name, &code]).await?.get(0);
    tx.execute("INSERT INTO board_members (board_id, user_id) VALUES ($1, $2)", &[&id, &user_id]).await?;
    tx.commit().await?;
    Ok(json!({ "id": id, "name": name, "code": code }))
}

async fn make(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<MakeRequest>) -> Response {
    reply(make_body(&st, s, req).await)
}

#[derive(Deserialize)]
struct BoardQ {
    id: i64,
}

#[derive(Serialize)]
struct Member {
    username: String,
    display_name: Option<String>,
    me: bool,
    owner: bool,
    today_s: f64,
    week_s: f64,
    month_s: f64,
    streak_days: u32,
}

async fn board_body(st: &St, s: Option<Session>, q: BoardQ) -> Res<Value> {
    let u = signed(s)?.user;
    let c = st.pool.get().await?;
    let row = c
        .query_opt(
            "SELECT b.name, b.owner_id, b.code FROM boards b
             JOIN board_members m ON m.board_id = b.id AND m.user_id = $2
             JOIN users o ON o.id = b.owner_id AND o.trust <> 'banned'
             WHERE b.id = $1",
            &[&q.id, &u.id],
        )
        .await?
        .ok_or_else(no_board)?;
    let (name, owner_id, code): (String, i64, String) = (row.get(0), row.get(1), row.get(2));
    let people = c
        .query(
            "SELECT u.id, u.username, u.display_name FROM board_members m JOIN users u ON u.id = m.user_id
             WHERE m.board_id = $1 AND u.trust <> 'banned' ORDER BY u.username",
            &[&q.id],
        )
        .await?;
    drop(c);
    let ids: Vec<i64> = people.iter().map(|r| r.get(0)).collect();
    let standings = st.boards.standings(st, q.id, &ids).await?;
    let mut members: Vec<Member> = people
        .iter()
        .map(|r| {
            let id: i64 = r.get(0);
            let standing = standings.get(&id).copied().unwrap_or_default();
            Member {
                username: r.get(1),
                display_name: r.get(2),
                me: id == u.id,
                owner: id == owner_id,
                today_s: standing.figures.today,
                week_s: standing.figures.week,
                month_s: standing.figures.month,
                streak_days: standing.streak_days,
            }
        })
        .collect();
    members.sort_by(|a, b| b.week_s.total_cmp(&a.week_s).then_with(|| a.username.cmp(&b.username)));
    let owner = owner_id == u.id;
    // Only its maker hands out the invite.
    Ok(json!({ "id": q.id, "name": name, "owner": owner, "code": owner.then_some(code), "members": members, "max_members": MAX_MEMBERS }))
}

async fn board(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<BoardQ>) -> Response {
    reply(board_body(&st, s, q).await)
}

#[derive(Deserialize)]
struct InviteQ {
    code: String,
}

async fn invite_body(st: &St, s: Option<Session>, q: InviteQ) -> Res<Value> {
    let u = signed(s)?.user;
    limits::check(st, Bucket::BoardInvite, &u.id.to_string())?;
    let r = st
        .pool
        .get()
        .await?
        .query_opt(
            "SELECT b.id, b.name, o.username, o.display_name,
                    (SELECT count(*) FROM board_members x JOIN users xu ON xu.id = x.user_id WHERE x.board_id = b.id AND xu.trust <> 'banned'),
                    EXISTS (SELECT 1 FROM board_members x WHERE x.board_id = b.id AND x.user_id = $2),
                    (SELECT count(*) FROM board_members x WHERE x.board_id = b.id)
             FROM boards b JOIN users o ON o.id = b.owner_id AND o.trust <> 'banned' WHERE b.code = $1",
            &[&q.code, &u.id],
        )
        .await?
        .ok_or_else(no_invite)?;
    let joined: bool = r.get(5);
    Ok(json!({
        "name": r.get::<_, String>(1),
        "owner": { "username": r.get::<_, String>(2), "display_name": r.get::<_, Option<String>>(3) },
        "members": r.get::<_, i64>(4), "max_members": MAX_MEMBERS,
        "full": r.get::<_, i64>(6) >= MAX_MEMBERS,
        // Which board, only for someone already on it.
        "joined": joined, "id": joined.then(|| r.get::<_, i64>(0)),
    }))
}

async fn invite(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Query(q): Query<InviteQ>) -> Response {
    reply(invite_body(&st, s, q).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinRequest {
    code: String,
    csrf: String,
}

async fn join_body(st: &St, s: Option<Session>, req: JoinRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let user_id = s.user.id;
    limits::check(st, Bucket::BoardInvite, &user_id.to_string())?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id]).await?;
    // Locked so the last place goes to one person.
    let id: i64 = tx
        .query_opt(
            "SELECT b.id FROM boards b JOIN users o ON o.id = b.owner_id AND o.trust <> 'banned' WHERE b.code = $1 FOR UPDATE OF b",
            &[&req.code],
        )
        .await?
        .ok_or_else(no_invite)?
        .get(0);
    let counts = tx
        .query_one(
            "SELECT (SELECT count(*) FROM board_members WHERE board_id = $1), (SELECT count(*) FROM board_members WHERE user_id = $2),
                    EXISTS (SELECT 1 FROM board_members WHERE board_id = $1 AND user_id = $2)",
            &[&id, &user_id],
        )
        .await?;
    if !counts.get::<_, bool>(2) {
        if counts.get::<_, i64>(0) >= MAX_MEMBERS {
            return Err(err(StatusCode::CONFLICT, "This board is full."));
        }
        if counts.get::<_, i64>(1) >= MAX_ON {
            return Err(err(StatusCode::CONFLICT, &format!("You can be on up to {MAX_ON} boards. Leave one to join another.")));
        }
        tx.execute("INSERT INTO board_members (board_id, user_id) VALUES ($1, $2)", &[&id, &user_id]).await?;
    }
    tx.commit().await?;
    Ok(json!({ "ok": true, "id": id }))
}

async fn join(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<JoinRequest>) -> Response {
    reply(join_body(&st, s, req).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdRequest {
    id: i64,
    csrf: String,
}

async fn leave_body(st: &St, s: Option<Session>, req: IdRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let c = st.pool.get().await?;
    let owns = c
        .query_opt("SELECT 1 FROM boards WHERE id = $1 AND owner_id = $2", &[&req.id, &s.user.id])
        .await?
        .is_some();
    if owns {
        return Err(err(StatusCode::CONFLICT, "You made this board. Delete it instead."));
    }
    if c.execute("DELETE FROM board_members WHERE board_id = $1 AND user_id = $2", &[&req.id, &s.user.id]).await? == 0 {
        return Err(no_board());
    }
    Ok(json!({ "ok": true }))
}

async fn leave(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<IdRequest>) -> Response {
    reply(leave_body(&st, s, req).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveRequest {
    id: i64,
    username: String,
    csrf: String,
}

async fn remove_body(st: &St, s: Option<Session>, req: RemoveRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let gone = st
        .pool
        .get()
        .await?
        .execute(
            "DELETE FROM board_members m USING boards b, users u
             WHERE m.board_id = $1 AND b.id = m.board_id AND b.owner_id = $2 AND u.id = m.user_id AND u.username = $3 AND u.id <> $2",
            &[&req.id, &s.user.id, &req.username],
        )
        .await?;
    if gone == 0 {
        return Err(err(StatusCode::NOT_FOUND, "No such member."));
    }
    Ok(json!({ "ok": true }))
}

async fn remove(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<RemoveRequest>) -> Response {
    reply(remove_body(&st, s, req).await)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameRequest {
    id: i64,
    name: String,
    csrf: String,
}

async fn rename_body(st: &St, s: Option<Session>, req: RenameRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let name = board_name(&req.name)?;
    let done = st.pool.get().await?.execute("UPDATE boards SET name = $3 WHERE id = $1 AND owner_id = $2", &[&req.id, &s.user.id, &name]).await?;
    if done == 0 {
        return Err(no_board());
    }
    Ok(json!({ "ok": true, "name": name }))
}

async fn rename(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<RenameRequest>) -> Response {
    reply(rename_body(&st, s, req).await)
}

async fn renew_body(st: &St, s: Option<Session>, req: IdRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let code = code()?;
    let done = st.pool.get().await?.execute("UPDATE boards SET code = $3 WHERE id = $1 AND owner_id = $2", &[&req.id, &s.user.id, &code]).await?;
    if done == 0 {
        return Err(no_board());
    }
    Ok(json!({ "ok": true, "code": code }))
}

async fn renew(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<IdRequest>) -> Response {
    reply(renew_body(&st, s, req).await)
}

async fn delete_body(st: &St, s: Option<Session>, req: IdRequest) -> Res<Value> {
    let s = signed(s)?;
    s.check_csrf(&req.csrf)?;
    let done = st.pool.get().await?.execute("DELETE FROM boards WHERE id = $1 AND owner_id = $2", &[&req.id, &s.user.id]).await?;
    if done == 0 {
        return Err(no_board());
    }
    Ok(json!({ "ok": true }))
}

async fn delete(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Json(req): Json<IdRequest>) -> Response {
    reply(delete_body(&st, s, req).await)
}
