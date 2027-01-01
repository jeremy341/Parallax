//! A program is an OAuth app (`connections`), a set of keys and a review workspace with its own members. Keys are
//! shown once, stored hashed, and every read one makes is audited.

use anyhow::{bail, Result};
use deadpool_postgres::{Pool, Transaction};
use serde_json::json;

use crate::audit;
use crate::util::{clean, hash, random_token, Refused, Res};
use crate::St;

pub const KEY_PREFIX: &str = "kp_";
/// How many programs one person may make.
pub const MAX_MADE: i64 = 5;
// "kp_" plus the first characters of the random part, enough to tell keys apart in lists.
const PREFIX_LEN: usize = 11;
const MIN_REVOKE_PREFIX: usize = 6;
const TOKEN_LEN: usize = KEY_PREFIX.len() + 43;

#[derive(Debug, Clone)]
pub struct Key {
    pub id: i64,
    pub program_id: i64,
    pub program: String,
    pub prefix: String,
    /// Staff know the program. An unverified one reads only the people who connected to it, and nobody's record.
    pub verified: bool,
}

pub struct KeyInfo {
    pub prefix: String,
    pub name: Option<String>,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
}

pub struct ProgramInfo {
    pub slug: String,
    pub name: String,
    pub created_at: String,
    pub keys: Vec<KeyInfo>,
    pub verified: bool,
    pub leads: Vec<String>,
    /// Where it may send people back to after they allow it. None turns connecting off.
    pub addresses: Vec<String>,
    pub connected: i64,
}

fn check_slug(slug: &str) -> Result<()> {
    let b = slug.as_bytes();
    // Its pages would collide with the invite addresses.
    let ok = !["invites", "join"].contains(&slug)
        && (2..=40).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-');
    if !ok {
        bail!(Refused("a program slug is 2 to 40 characters: lowercase letters, digits and -, starting with a letter or digit".into()));
    }
    Ok(())
}

pub async fn create(pool: &Pool, actor: Option<i64>, slug: &str, name: &str, via: &str) -> Result<i64> {
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let id = insert(&tx, actor, slug, name, via).await?;
    tx.commit().await?;
    Ok(id)
}

/// A new, unverified program. `created_by` is `actor`.
pub async fn insert(tx: &Transaction<'_>, actor: Option<i64>, slug: &str, name: &str, via: &str) -> Result<i64> {
    check_slug(slug)?;
    let name = clean(name, 80);
    if name.is_empty() {
        bail!(Refused("a program needs a name".into()));
    }
    let Some(r) = tx
        .query_opt(
            "INSERT INTO programs (slug, name, created_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING RETURNING id",
            &[&slug, &name, &actor],
        )
        .await?
    else {
        bail!(Refused(format!("a program with the slug {slug} already exists")));
    };
    audit::log(tx, actor, "program.create", None, json!({ "slug": slug, "name": name, "via": via })).await?;
    Ok(r.get(0))
}

pub async fn set_verified(pool: &Pool, actor: Option<i64>, slug: &str, verified: bool, via: &str) -> Result<()> {
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    if tx.execute("UPDATE programs SET verified = $2 WHERE slug = $1", &[&slug, &verified]).await? == 0 {
        bail!(Refused(format!("no program with the slug {slug}")));
    }
    audit::log(&tx, actor, "program.verify", None, json!({ "program": slug, "verified": verified, "via": via })).await?;
    tx.commit().await?;
    Ok(())
}

/// Makes the account with this username a lead. Staff use it for a program nobody leads yet.
pub async fn add_lead(pool: &Pool, actor: Option<i64>, slug: &str, username: &str, via: &str) -> Result<()> {
    let username = username.trim().trim_start_matches('@').to_lowercase();
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let Some(program) = tx.query_opt("SELECT id FROM programs WHERE slug = $1 FOR UPDATE", &[&slug]).await? else {
        bail!(Refused(format!("no program with the slug {slug}")));
    };
    let Some(user) = tx.query_opt("SELECT id FROM users WHERE username = $1 AND trust <> 'banned'", &[&username]).await? else {
        bail!(Refused(format!("no account with the username {username}, or it is banned")));
    };
    let (program, user): (i64, i64) = (program.get(0), user.get(0));
    tx.execute(
        "INSERT INTO program_members (program_id, user_id, role, added_by) VALUES ($1, $2, 'lead', $3)
         ON CONFLICT (program_id, user_id) DO UPDATE SET role = 'lead'",
        &[&program, &user, &actor],
    )
    .await?;
    audit::log(&tx, actor, "program.member_add", Some(user), json!({ "program": slug, "role": "lead", "via": via })).await?;
    changed(&tx, slug, actor, via, "Added a lead", Some(&username)).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn new_key(pool: &Pool, actor: Option<i64>, slug: &str, name: Option<&str>, via: &str) -> Result<(String, String)> {
    let name = name.map(|n| clean(n, 80)).filter(|n| !n.is_empty());
    let key = random_token(KEY_PREFIX)?;
    let prefix = key[..PREFIX_LEN].to_string();
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let Some(r) = tx.query_opt("SELECT id FROM programs WHERE slug = $1", &[&slug]).await? else {
        bail!(Refused(format!("no program with the slug {slug}")));
    };
    let program_id: i64 = r.get(0);
    tx.execute(
        "INSERT INTO api_keys (kind, program_id, name, token_hash, prefix) VALUES ('program', $1, $2, $3, $4)",
        &[&program_id, &name, &hash(&key), &prefix],
    )
    .await?;
    audit::log(&tx, actor, "program.key_create", None, json!({ "program": slug, "prefix": prefix, "name": name, "via": via })).await?;
    changed(&tx, slug, actor, via, "Made a program key", Some(&prefix)).await?;
    tx.commit().await?;
    Ok((key, prefix))
}

/// Ends one key, by its prefix or in full. With `only`, the key must be that program's.
pub async fn revoke(pool: &Pool, actor: Option<i64>, only: Option<i64>, prefix: &str, via: &str) -> Result<(String, String)> {
    let prefix = prefix.trim();
    if !prefix.starts_with(KEY_PREFIX) || prefix.len() < MIN_REVOKE_PREFIX {
        bail!(Refused(format!("give at least the first {MIN_REVOKE_PREFIX} characters of the key, starting with {KEY_PREFIX}")));
    }
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let rows = if prefix.len() == TOKEN_LEN {
        let token_hash = hash(prefix);
        tx.query(
            "SELECT k.id, k.prefix, p.slug FROM api_keys k JOIN programs p ON p.id = k.program_id
             WHERE k.kind = 'program' AND k.revoked_at IS NULL AND k.token_hash = $1
               AND ($2::bigint IS NULL OR k.program_id = $2) FOR UPDATE OF k",
            &[&token_hash, &only],
        )
        .await?
    } else {
        tx.query(
            "SELECT k.id, k.prefix, p.slug FROM api_keys k JOIN programs p ON p.id = k.program_id
             WHERE k.kind = 'program' AND k.revoked_at IS NULL AND starts_with(k.prefix, $1)
               AND ($2::bigint IS NULL OR k.program_id = $2) FOR UPDATE OF k",
            &[&prefix, &only],
        )
        .await?
    };
    let [r] = rows.as_slice() else {
        if rows.is_empty() {
            bail!(Refused(format!("no live program key starts with {prefix}")));
        }
        bail!(Refused(format!("{} live program keys start with {prefix}, give more characters", rows.len())));
    };
    let (id, full, slug): (i64, String, String) = (r.get(0), r.get(1), r.get(2));
    tx.execute("UPDATE api_keys SET revoked_at = now() WHERE id = $1", &[&id]).await?;
    audit::log(&tx, actor, "program.key_revoke", None, json!({ "program": slug, "prefix": full, "via": via })).await?;
    changed(&tx, &slug, actor, via, "Revoked a program key", Some(&full)).await?;
    tx.commit().await?;
    Ok((slug, full))
}

pub async fn list(pool: &Pool) -> Result<Vec<ProgramInfo>> {
    let c = pool.get().await?;
    let programs = c
        .query(
            "SELECT id, slug, name, to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), redirect_uris,
                    (SELECT count(*) FROM app_grants g WHERE g.program_id = programs.id AND g.revoked_at IS NULL
                       AND g.expires_at > now() AND g.token_hash IS NOT NULL),
                    verified,
                    ARRAY(SELECT u.username FROM program_members m JOIN users u ON u.id = m.user_id
                          WHERE m.program_id = programs.id AND m.role = 'lead' ORDER BY u.username)
             FROM programs ORDER BY slug",
            &[],
        )
        .await?;
    let mut out = Vec::new();
    for p in &programs {
        let id: i64 = p.get(0);
        let keys = c
            .query(
                "SELECT prefix, name,
                        to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                        to_char(last_used_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                        to_char(revoked_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                 FROM api_keys WHERE kind = 'program' AND program_id = $1 ORDER BY id",
                &[&id],
            )
            .await?;
        out.push(ProgramInfo {
            slug: p.get(1),
            name: p.get(2),
            created_at: p.get(3),
            addresses: p.get(4),
            connected: p.get(5),
            verified: p.get(6),
            leads: p.get(7),
            keys: keys
                .iter()
                .map(|k| KeyInfo { prefix: k.get(0), name: k.get(1), created_at: k.get(2), last_used_at: k.get(3), revoked_at: k.get(4) })
                .collect(),
        });
    }
    Ok(out)
}

/// As `event`, for a change that staff and the command line can make as well. Their names are not the program's to know.
pub(crate) async fn changed(
    tx: &tokio_postgres::Transaction<'_>,
    slug: &str,
    actor: Option<i64>,
    via: &str,
    text: &str,
    detail: Option<&str>,
) -> Result<()> {
    let actor = actor.filter(|_| via == "lead");
    tx.execute(
        "INSERT INTO program_events (program_id, actor_id, text, detail) SELECT id, $2, $3, $4 FROM programs WHERE slug = $1",
        &[&slug, &actor, &text, &detail],
    )
    .await?;
    Ok(())
}

/// A line in the program's audit log. Never a secret, an invite code or a private reply.
pub async fn event(tx: &tokio_postgres::Transaction<'_>, program: i64, actor: Option<i64>, text: &str, detail: Option<&str>) -> Res<()> {
    event_about(tx, program, actor, None, text, detail).await
}

/// An audit line about one participant's submission or ban, which they are not shown even as a lead.
pub async fn event_about(
    tx: &tokio_postgres::Transaction<'_>,
    program: i64,
    actor: Option<i64>,
    subject: Option<i64>,
    text: &str,
    detail: Option<&str>,
) -> Res<()> {
    tx.execute(
        "INSERT INTO program_events (program_id, actor_id, subject_id, text, detail) VALUES ($1, $2, $3, $4, $5)",
        &[&program, &actor, &subject, &text, &detail],
    )
    .await?;
    Ok(())
}

/// Whether the account leads any program.
pub async fn menu(pool: &Pool, user_id: i64) -> Res<bool> {
    let r = pool
        .get()
        .await?
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM program_members m JOIN users u ON u.id = m.user_id
             WHERE u.id = $1 AND m.role = 'lead' AND u.trust <> 'banned')",
            &[&user_id],
        )
        .await?;
    Ok(r.get(0))
}

pub async fn key_by_token(st: &St, token: &str) -> Res<Option<Key>> {
    if !token.starts_with(KEY_PREFIX) || token.len() > 128 {
        return Ok(None);
    }
    let c = st.pool.get().await?;
    let Some(r) = c
        .query_opt(
            "SELECT k.id, k.program_id, p.slug, k.prefix, p.verified FROM api_keys k JOIN programs p ON p.id = k.program_id
             WHERE k.token_hash = $1 AND k.kind = 'program' AND k.revoked_at IS NULL",
            &[&hash(token)],
        )
        .await?
    else {
        return Ok(None);
    };
    let key = Key { id: r.get(0), program_id: r.get(1), program: r.get(2), prefix: r.get(3), verified: r.get(4) };
    c.execute(
        "UPDATE api_keys SET last_used_at = now() WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')",
        &[&key.id],
    )
    .await?;
    Ok(Some(key))
}

/// At most once per key, user and endpoint per hour; the advisory lock stops simultaneous reads writing twice.
pub async fn audit_read(st: &St, key: &Key, user_id: i64, endpoint: &str) -> Res<()> {
    let mut c = st.pool.get().await?;
    let tx = c.transaction().await?;
    let lock = format!("program.read:{}:{user_id}:{endpoint}", key.id);
    tx.execute("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&lock]).await?;
    let detail = json!({ "key_id": key.id, "prefix": key.prefix, "program": key.program, "endpoint": endpoint });
    tx.execute(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail)
         SELECT NULL::bigint, 'program.read', $1::bigint, $2::jsonb
         WHERE NOT EXISTS (
             SELECT 1 FROM audit_log WHERE action = 'program.read' AND target_user_id = $1::bigint
               AND at > now() - interval '1 hour' AND detail->>'key_id' = $3 AND detail->>'endpoint' = $4)",
        &[&user_id, &detail, &key.id.to_string(), &endpoint],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        for ok in ["ab", "stardance", "ysws-2026", "1st"] {
            assert!(check_slug(ok).is_ok(), "{ok}");
        }
        for bad in ["join", "invites", "a", "-ab", "Ab", "a_b", "a b", "x".repeat(41).as_str()] {
            assert!(check_slug(bad).is_err(), "{bad}");
        }
    }
}
