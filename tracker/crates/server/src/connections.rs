//! "An app wants to connect": a program asks to read what a person allows, in Hackatime's shape of OAuth.
//!
//! The person says Authorize or Cancel, and can remove the app at any moment. The app gets an authorization code on its
//! registered address and trades it once, with its client secret or its PKCE verifier, for a token. What the token and
//! the program's keys may then read is what the person allowed (the scopes). Codes, tokens and secrets are stored as
//! hashes.

use std::collections::BTreeSet;

use anyhow::{bail, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use deadpool_postgres::{GenericClient, Pool};
use serde_json::json;

use crate::audit;
use crate::outbound;
use crate::programs;
use crate::util::{hash, random_token, Refused};

pub const TOKEN_PREFIX: &str = "app_";
pub const CODE_PREFIX: &str = "apc_";
pub const SECRET_PREFIX: &str = "pls_";
/// What a person can allow, in the order they are listed. `profile` is who they are, `read` their counted time,
/// `review` what the review of a submission shows.
pub const SCOPES: [&str; 3] = ["profile", "read", "review"];
/// Stands where the return address would, on a connection made by a program's submit link: there is no app to send a
/// code to. A program's addresses are whole URLs, so none can read like it.
pub const SUBMIT_LINK: &str = "submit-link";
/// A connection that works now, for queries joining `app_grants g`, `programs p` and `users u`.
pub const LIVE: &str = "g.revoked_at IS NULL AND g.expires_at > now() AND g.token_hash IS NOT NULL
    AND (g.redirect_uri = ANY(p.redirect_uris) OR g.redirect_uri = 'submit-link') AND u.trust <> 'banned'";
/// Long enough for the app's server to trade the code, and no longer.
pub const CODE_SECS: f64 = 60.0;
/// A connection ends this long after the app last read with it (or after Authorize, if it never did).
pub const ACCESS_DAYS: i32 = 90;
const MAX_REDIRECTS: usize = 5;
const MAX_REDIRECT_LEN: usize = 200;

/// A program as the consent page shows it.
pub struct Program {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub verified: bool,
}

/// The scopes a request names, in the listed order. Naming none means `profile`; an unknown one is refused.
pub fn parse_scopes(raw: Option<&str>) -> Option<Vec<String>> {
    let asked: Vec<&str> = raw.unwrap_or_default().split_whitespace().collect();
    if asked.iter().any(|s| !SCOPES.contains(s)) {
        return None;
    }
    Some(union_scopes(if asked.is_empty() { &["profile"] } else { &asked }, &[]))
}

pub fn union_scopes(a: &[&str], b: &[String]) -> Vec<String> {
    SCOPES
        .iter()
        .filter(|s| a.contains(s) || b.iter().any(|x| x == *s))
        .map(|s| s.to_string())
        .collect()
}

/// A working connection: the id of the grant and what it allows.
pub struct Allowed {
    pub grant: i64,
    pub scopes: Vec<String>,
    /// Made by the submit link alone: it lets the program review what the person sent there, and nothing else.
    pub link_only: bool,
}

impl Allowed {
    pub fn has(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
}

pub async fn allowed(c: &impl GenericClient, program_id: i64, user_id: i64) -> Result<Option<Allowed>> {
    Ok(c
        .query_opt(
            &format!(
                "SELECT g.id, g.scopes, g.redirect_uri = '{SUBMIT_LINK}'
                 FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND g.user_id = $2 AND {LIVE}"
            ),
            &[&program_id, &user_id],
        )
        .await?
        .map(|r| Allowed { grant: r.get(0), scopes: r.get(1), link_only: r.get(2) }))
}

/// The connection an app's token belongs to. Removed, run out, a banned account and an address taken away all end it on
/// the next request.
pub struct Token {
    pub user_id: i64,
    pub slug: String,
    pub allowed: Allowed,
}

pub async fn by_token(c: &impl GenericClient, token: &str) -> Result<Option<Token>> {
    if !token.starts_with(TOKEN_PREFIX) || token.len() > 128 {
        return Ok(None);
    }
    Ok(c
        .query_opt(
            &format!(
                "SELECT g.id, g.user_id, p.slug, g.scopes FROM app_grants g JOIN programs p ON p.id = g.program_id
                 JOIN users u ON u.id = g.user_id WHERE g.token_hash = $1 AND {LIVE}"
            ),
            &[&hash(token)],
        )
        .await?
        .map(|r| Token { user_id: r.get(1), slug: r.get(2), allowed: Allowed { grant: r.get(0), scopes: r.get(3), link_only: false } }))
}

/// Lets a program review what this person sends on its submit link. A connection they already have keeps its token and
/// gains `review`; otherwise one is made whose token and code are never shown to anyone. The caller holds the person's row.
pub async fn link_review(tx: &tokio_postgres::Transaction<'_>, program_id: i64, slug: &str, user_id: i64) -> Result<()> {
    // Only one connection with a token may stand, so one that no longer works makes way first.
    tx.execute(
        "UPDATE app_grants g SET revoked_at = now() FROM programs p
         WHERE p.id = g.program_id AND g.user_id = $1 AND g.program_id = $2 AND g.revoked_at IS NULL AND g.token_hash IS NOT NULL
           AND NOT (g.expires_at > now() AND (g.redirect_uri = ANY(p.redirect_uris) OR g.redirect_uri = $3))",
        &[&user_id, &program_id, &SUBMIT_LINK],
    )
    .await?;
    let held = tx
        .query_opt(
            "SELECT id, scopes FROM app_grants
             WHERE user_id = $1 AND program_id = $2 AND revoked_at IS NULL AND token_hash IS NOT NULL FOR UPDATE",
            &[&user_id, &program_id],
        )
        .await?;
    match held {
        Some(r) => {
            let (grant, before): (i64, Vec<String>) = (r.get(0), r.get(1));
            let scopes = union_scopes(&["review"], &before);
            tx.execute(
                "UPDATE app_grants SET scopes = $2, expires_at = now() + make_interval(days => $3) WHERE id = $1",
                &[&grant, &scopes, &ACCESS_DAYS],
            )
            .await?;
            if before == scopes {
                return Ok(());
            }
        }
        None => {
            let (code, token) = (random_token(CODE_PREFIX)?, random_token(TOKEN_PREFIX)?);
            tx.execute(
                "INSERT INTO app_grants (user_id, program_id, redirect_uri, expires_at, code_hash, code_expires_at, token_hash, scopes)
                 VALUES ($1, $2, $3, now() + make_interval(days => $4), $5, now(), $6, '{review}')",
                &[&user_id, &program_id, &SUBMIT_LINK, &ACCESS_DAYS, &hash(&code), &hash(&token)],
            )
            .await?;
        }
    }
    let detail = json!({ "program": slug, "scopes": ["review"], "via": SUBMIT_LINK });
    audit::log(tx, Some(user_id), "app.connect", Some(user_id), detail).await?;
    Ok(())
}

/// Gives a connection another `ACCESS_DAYS`, as any use of it does.
pub async fn renew(c: &impl tokio_postgres::GenericClient, grant: i64) -> Result<()> {
    c.execute(
        "UPDATE app_grants SET last_read_at = now(), expires_at = now() + make_interval(days => $2)
         WHERE id = $1 AND revoked_at IS NULL",
        &[&grant, &ACCESS_DAYS],
    )
    .await?;
    Ok(())
}

/// Records a read, which also renews the connection, and writes it to the activity log at most once an hour.
pub async fn note_read(pool: &Pool, grant: i64, user_id: i64, slug: &str) -> Result<()> {
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    // The row lock also keeps two reads at once from both writing the hourly line.
    renew(&*tx, grant).await?;
    let detail = json!({ "program": slug, "grant": grant });
    tx.execute(
        "INSERT INTO audit_log (actor_id, action, target_user_id, detail)
         SELECT NULL::bigint, 'app.read', $1::bigint, $2::jsonb
         WHERE NOT EXISTS (
             SELECT 1 FROM audit_log WHERE action = 'app.read' AND target_user_id = $1::bigint
               AND at > now() - interval '1 hour' AND detail->>'grant' = $3)",
        &[&user_id, &detail, &grant.to_string()],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// A new client secret for the program, ending the old one. Returned once.
pub async fn new_secret(pool: &Pool, actor: Option<i64>, slug: &str, via: &str) -> Result<String> {
    let secret = random_token(SECRET_PREFIX)?;
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let n = tx.execute("UPDATE programs SET client_secret_hash = $2 WHERE slug = $1", &[&slug, &hash(&secret)]).await?;
    if n == 0 {
        bail!(Refused(format!("no program with the slug {slug}")));
    }
    audit::log(&tx, actor, "program.secret", None, json!({ "program": slug, "via": via })).await?;
    programs::changed(&tx, slug, actor, via, "Made a new client secret", None).await?;
    tx.commit().await?;
    Ok(secret)
}

/// The program with this slug, only if `redirect_uri` is one of its addresses, character for character.
pub async fn program_for(c: &impl GenericClient, slug: &str, redirect_uri: &str) -> Result<Option<Program>> {
    Ok(c
        .query_opt(
            "SELECT id, slug, name, verified FROM programs WHERE slug = $1 AND $2 = ANY(redirect_uris)",
            &[&slug, &redirect_uri],
        )
        .await?
        .map(|r| Program { id: r.get(0), slug: r.get(1), name: r.get(2), verified: r.get(3) }))
}

fn check_redirect(raw: &str) -> Result<()> {
    if raw.len() > MAX_REDIRECT_LEN {
        bail!(Refused(format!("an address is at most {MAX_REDIRECT_LEN} characters")));
    }
    let local = reqwest::Url::parse(raw).ok().filter(|u| {
        u.scheme() == "http"
            && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
            && u.username().is_empty()
            && u.password().is_none()
    });
    // Plain http only on the developer's own computer; anywhere else it must be https with a domain name.
    let url = match local {
        Some(url) => url,
        None => match outbound::parse_target(raw) {
            Ok(url) => url,
            Err(e) => bail!(Refused(format!("{raw}: {}", e.message()))),
        },
    };
    if url.fragment().is_some() {
        bail!(Refused(format!("{raw}: remove the # part")));
    }
    if url.query().is_some() {
        bail!(Refused(format!("{raw}: remove the ? part")));
    }
    // Matching is exact, so what is stored is what a browser will really open.
    if url.as_str() != raw {
        bail!(Refused(format!("write it exactly as {url}")));
    }
    Ok(())
}

/// Sets where a program may send people back to. No address turns connecting off. Taking an address away disconnects
/// everyone who connected through it, for good: putting it back does not bring those connections back.
pub async fn set_addresses(pool: &Pool, actor: Option<i64>, slug: &str, addresses: &[String], via: &str) -> Result<usize> {
    if addresses.len() > MAX_REDIRECTS {
        bail!(Refused(format!("a program has at most {MAX_REDIRECTS} addresses")));
    }
    for address in addresses {
        check_redirect(address)?;
    }
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let Some(r) = tx
        .query_opt("UPDATE programs SET redirect_uris = $2 WHERE slug = $1 RETURNING id", &[&slug, &addresses])
        .await?
    else {
        bail!(Refused(format!("no program with the slug {slug}")));
    };
    let program_id: i64 = r.get(0);
    let cut = tx
        .query(
            "UPDATE app_grants SET revoked_at = now()
             WHERE program_id = $1 AND revoked_at IS NULL AND NOT (redirect_uri = ANY($2)) AND redirect_uri <> $3
             RETURNING user_id, expires_at > now()",
            &[&program_id, &addresses, &SUBMIT_LINK],
        )
        .await?;
    let action = if via == "lead" { "app.disconnect_program" } else { "app.disconnect_staff" };
    // A person may have an unfinished code beside their connection.
    let people: BTreeSet<i64> = cut.iter().filter(|r| r.get::<_, bool>(1)).map(|r| r.get(0)).collect();
    for &person in &people {
        audit::log(&tx, actor, action, Some(person), json!({ "program": slug })).await?;
    }
    let disconnected = people.len();
    audit::log(
        &tx,
        actor,
        "program.addresses",
        None,
        json!({ "program": slug, "addresses": addresses, "disconnected": disconnected, "via": via }),
    )
    .await?;
    programs::changed(&tx, slug, actor, via, "Changed the return addresses", Some(&addresses.join(" "))).await?;
    tx.commit().await?;
    Ok(disconnected)
}

pub fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Ends connections that have run out, so the activity log says when access stopped, and drops the ones an app never
/// finished.
pub async fn expire(pool: &Pool) -> Result<()> {
    let mut c = pool.get().await?;
    let tx = c.transaction().await?;
    let ended = tx
        .query(
            "UPDATE app_grants g SET revoked_at = now() FROM programs p
             WHERE p.id = g.program_id AND g.revoked_at IS NULL AND g.expires_at <= now()
             RETURNING g.user_id, p.slug, g.token_hash IS NOT NULL",
            &[],
        )
        .await?;
    for row in ended.iter().filter(|r| r.get::<_, bool>(2)) {
        let slug: String = row.get(1);
        audit::log(&tx, None, "app.expire", Some(row.get(0)), json!({ "program": slug })).await?;
    }
    tx.execute(
        "UPDATE app_grants SET revoked_at = now() WHERE revoked_at IS NULL AND token_hash IS NULL AND code_expires_at < now() - interval '1 hour'",
        &[],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
