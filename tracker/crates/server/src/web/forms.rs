//! What a program writes for its reviewers: the questions on the review form, the guidelines, and saved replies.

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::programs::{member, Member};
use crate::api::app::reply;
use crate::auth::{MaybeSignedIn, Session};
use crate::submissions::{body, needed, refuse, text};
use crate::util::{err, random_bytes, Res};
use crate::{audit, programs, St};

const FIELDS_MAX: usize = 20;
const ARCHIVED_KEPT: usize = 100;
const LABEL_MAX: usize = 120;
const HELP_MAX: usize = 500;
const OPTIONS_MAX: usize = 20;
const OPTION_MAX: usize = 100;
const ANSWER_MAX: usize = 2000;
const GUIDELINES_MAX: usize = 20_000;
const REPLIES: usize = 20;
const REPLY_NAME: usize = 40;
const REPLY_TEXT: usize = 2000;

type Form = Result<Json<Value>, JsonRejection>;

/// One question on the review form.
#[derive(Clone, Serialize, Deserialize)]
pub struct Field {
    #[serde(default)]
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub help: String,
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub archived: bool,
}

/// The program's questions, archived ones too.
pub async fn fields(c: &impl tokio_postgres::GenericClient, program: i64) -> Res<Vec<Field>> {
    let row = c.query_one("SELECT fields FROM programs WHERE id = $1", &[&program]).await?;
    Ok(serde_json::from_value(row.get(0))?)
}

/// The answers to keep with a decision, under the labels as they read now.
pub fn answers(fields: &[Field], given: &Map<String, Value>, approving: bool) -> Res<Value> {
    let asked: Vec<&Field> = fields.iter().filter(|f| !f.archived).collect();
    if given.keys().any(|id| !asked.iter().any(|f| &f.id == id)) {
        let mut e = err(StatusCode::CONFLICT, "The review questions changed. Reload the page and answer them again.");
        e.body["code"] = json!("changed");
        return Err(e);
    }
    let mut kept = Vec::new();
    for field in asked {
        let wrong = || refuse(&format!("The answer to \"{}\" does not fit the question.", field.label));
        let value = match given.get(&field.id).filter(|v| !v.is_null()) {
            None => None,
            Some(v) => match field.kind.as_str() {
                "checkbox" => Some(json!(v.as_bool().ok_or_else(wrong)?)),
                "number" => Some(v.is_number().then(|| v.clone()).ok_or_else(wrong)?),
                kind => {
                    let words = text(v.as_str().ok_or_else(wrong)?, ANSWER_MAX, "answer")?;
                    if kind == "select" && !words.is_empty() && !field.options.contains(&words) {
                        return Err(wrong());
                    }
                    (!words.is_empty()).then(|| json!(words))
                }
            },
        };
        if approving && field.required && value.as_ref().is_none_or(|v| v == &json!(false)) {
            return Err(refuse(&format!("Answer \"{}\" before approving.", field.label)));
        }
        if let Some(value) = value {
            kept.push(json!({ "id": field.id, "label": field.label, "value": value }));
        }
    }
    Ok(Value::Array(kept))
}

#[derive(Serialize, Deserialize)]
pub struct SavedReply {
    name: String,
    text: String,
}

/// A list of saved replies as it is kept.
pub fn saved_replies(replies: &[SavedReply]) -> Res<Value> {
    if replies.len() > REPLIES {
        return Err(refuse(&format!("Keep at most {REPLIES} saved replies.")));
    }
    let kept = replies
        .iter()
        .map(|r| Ok(json!({ "name": needed(&r.name, REPLY_NAME, "reply's name")?, "text": needed(&r.text, REPLY_TEXT, "reply")? })))
        .collect::<Res<Vec<_>>>()?;
    Ok(Value::Array(kept))
}

pub fn routes() -> Router<St> {
    let room = || DefaultBodyLimit::max(256 * 1024);
    Router::new()
        .route("/api/programs/{p}/fields", post(save_fields).layer(room()))
        .route("/api/programs/{p}/guidelines", get(guidelines).post(save_guidelines).layer(room()))
        .route("/api/programs/{p}/guidelines/read", post(read_guidelines))
        .route("/api/programs/{p}/replies", get(replies))
        .route("/api/programs/{p}/replies/mine", post(save_replies).layer(room()))
}

#[derive(Deserialize)]
struct FieldsForm {
    fields: Vec<Field>,
}

/// Replaces the questions, in the order given. One that is left out is archived; an empty id is a new one.
async fn save_fields_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let m = member(st, s, slug).await?;
    m.needs_lead()?;
    let f: FieldsForm = body(&m.session, form)?;
    if f.fields.len() > FIELDS_MAX {
        return Err(refuse(&format!("Ask at most {FIELDS_MAX} questions.")));
    }
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    tx.query_one("SELECT id FROM programs WHERE id = $1 FOR UPDATE", &[&m.program]).await?;
    let before = fields(&*tx, m.program).await?;
    let mut kept: Vec<Field> = Vec::with_capacity(f.fields.len());
    for field in f.fields {
        let id = match field.id.as_str() {
            "" => format!("f{:016x}", u64::from_le_bytes(random_bytes::<8>()?)),
            id if before.iter().any(|b| b.id == id) && !kept.iter().any(|k| k.id == id) => id.to_string(),
            _ => return Err(err(StatusCode::NOT_FOUND, "Not found.")),
        };
        let options = match field.kind.as_str() {
            "checkbox" | "text" | "number" => Vec::new(),
            "select" => {
                let options = field.options.iter().map(|o| needed(o, OPTION_MAX, "choice")).collect::<Res<Vec<_>>>()?;
                if !(2..=OPTIONS_MAX).contains(&options.len()) {
                    return Err(refuse("A choice needs 2 to 20 options."));
                }
                options
            }
            _ => return Err(refuse("A question is a checkbox, text, number or choice.")),
        };
        kept.push(Field {
            id,
            label: needed(&field.label, LABEL_MAX, "label")?,
            help: text(&field.help, HELP_MAX, "help text")?,
            kind: field.kind,
            options,
            required: field.required,
            archived: false,
        });
    }
    let gone: Vec<Field> = before
        .into_iter()
        .filter(|b| !kept.iter().any(|k| k.id == b.id))
        .map(|b| Field { archived: true, ..b })
        .take(ARCHIVED_KEPT)
        .collect();
    kept.extend(gone);
    tx.execute("UPDATE programs SET fields = $2 WHERE id = $1", &[&m.program, &serde_json::to_value(&kept)?]).await?;
    changed(&tx, &m, "program.fields", "Changed the review fields").await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn changed(tx: &deadpool_postgres::Transaction<'_>, m: &Member, action: &str, words: &str) -> Res<()> {
    audit::log(tx, Some(m.id()), action, None, json!({ "program": m.slug })).await?;
    programs::event(tx, m.program, Some(m.id()), words, None).await
}

async fn save_fields(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(save_fields_body(&st, s, &slug, form).await)
}

async fn guidelines_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT p.guidelines, p.guidelines_version, x.guidelines_read FROM programs p
             JOIN program_members x ON x.program_id = p.id AND x.user_id = $2 WHERE p.id = $1",
            &[&m.program, &m.id()],
        )
        .await?;
    let (words, version): (&str, i32) = (r.get(0), r.get(1));
    // Without guidelines there is nothing to read.
    let read: i32 = if words.is_empty() { version } else { r.get(2) };
    Ok(json!({ "text": words, "version": version, "read": read }))
}

async fn guidelines(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(guidelines_body(&st, s, &slug).await)
}

#[derive(Deserialize)]
struct GuidelinesForm {
    text: String,
    read_again: bool,
}

async fn save_guidelines_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let m = member(st, s, slug).await?;
    m.needs_lead()?;
    let f: GuidelinesForm = body(&m.session, form)?;
    let words = text(&f.text, GUIDELINES_MAX, "guidelines")?;
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    // The first words ever written are version 1, so they are read before they gate nobody.
    tx.execute(
        "UPDATE programs SET guidelines = $2, guidelines_version = CASE
             WHEN $2 = '' THEN guidelines_version WHEN guidelines_version = 0 THEN 1
             WHEN $3 THEN guidelines_version + 1 ELSE guidelines_version END
         WHERE id = $1",
        &[&m.program, &words, &f.read_again],
    )
    .await?;
    changed(&tx, &m, "program.guidelines", "Changed the guidelines").await?;
    tx.commit().await?;
    Ok(json!({ "saved": true }))
}

async fn save_guidelines(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(save_guidelines_body(&st, s, &slug, form).await)
}

#[derive(Deserialize)]
struct ReadForm {
    version: i32,
}

async fn read_guidelines_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let f: ReadForm = body(&m.session, form)?;
    let written = st
        .pool
        .get()
        .await?
        .execute(
            "UPDATE program_members x SET guidelines_read = $3 FROM programs p
             WHERE p.id = x.program_id AND x.program_id = $1 AND x.user_id = $2 AND p.guidelines_version = $3",
            &[&m.program, &m.id(), &f.version],
        )
        .await?;
    if written == 0 {
        let mut e = err(StatusCode::CONFLICT, "The guidelines changed while you were reading. Read them again.");
        e.body["code"] = json!("changed");
        return Err(e);
    }
    Ok(json!({ "saved": true }))
}

async fn read_guidelines(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(read_guidelines_body(&st, s, &slug, form).await)
}

/// The program's saved replies and the member's own.
async fn replies_body(st: &St, s: Option<Session>, slug: &str) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let r = st
        .pool
        .get()
        .await?
        .query_one(
            "SELECT p.replies, x.replies FROM programs p JOIN program_members x ON x.program_id = p.id AND x.user_id = $2
             WHERE p.id = $1",
            &[&m.program, &m.id()],
        )
        .await?;
    Ok(json!({ "team": r.get::<_, Value>(0), "mine": r.get::<_, Value>(1) }))
}

async fn replies(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>) -> Response {
    reply(replies_body(&st, s, &slug).await)
}

#[derive(Deserialize)]
struct RepliesForm {
    replies: Vec<SavedReply>,
}

async fn save_replies_body(st: &St, s: Option<Session>, slug: &str, form: Form) -> Res<Value> {
    let m = member(st, s, slug).await?;
    let f: RepliesForm = body(&m.session, form)?;
    let kept = saved_replies(&f.replies)?;
    st.pool
        .get()
        .await?
        .execute("UPDATE program_members SET replies = $3 WHERE program_id = $1 AND user_id = $2", &[&m.program, &m.id(), &kept])
        .await?;
    Ok(json!({ "saved": true }))
}

async fn save_replies(State(st): State<St>, MaybeSignedIn(s): MaybeSignedIn, Path(slug): Path<String>, form: Form) -> Response {
    reply(save_replies_body(&st, s, &slug, form).await)
}
