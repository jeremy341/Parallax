//! "An app wants to connect": a program asks to read what a person allows, in Hackatime's shape of OAuth.
//!
//! The person says Authorize or Cancel, and can remove the app at any moment. The app gets an authorization code on its
//! registered address and trades it once, with its client secret or its PKCE verifier, for a token. What the token and
//! the program's keys may then read is what the person allowed (the scopes). Codes, tokens and secrets are stored as
//! hashes.
//!
//! Signing in again gives a new token and the earlier ones keep working: the new grant carries their hashes, so whatever
//! ends the grant ends them all.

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
/// A connection that works now, for queries joining `app_grants g`, `programs p` and `users u`.
pub const LIVE: &str = "g.revoked_at IS NULL AND g.expires_at > now() AND g.token_hash IS NOT NULL
    AND g.redirect_uri = ANY(p.redirect_uris) AND u.trust <> 'banned'";
/// The same, a banned person's included.
const LIVE_ANY_TRUST: &str = "g.revoked_at IS NULL AND g.expires_at > now() AND g.token_hash IS NOT NULL
    AND g.redirect_uri = ANY(p.redirect_uris)";
/// Which text about `review` the consent page shows now (`app_grants.review_terms`). 1: all projects that aren't hidden,
/// any dates, and the window kind totals. A connection approved on an older text opens none of the person's record.
pub const REVIEW_TERMS: i32 = 1;
/// Long enough for the app's server to trade the code, and no longer.
pub const CODE_SECS: f64 = 60.0;
/// A connection ends this long after the app last read with it (or after Authorize, if it never did).
pub const ACCESS_DAYS: i32 = 90;
/// What a token says it lasts, Hackatime's 16 years in seconds. `ACCESS_DAYS` without use ends it far sooner.
pub const TOKEN_SECS: i64 = 504_911_232;
/// How many earlier tokens a sign-in keeps working.
pub const MAX_OLDER_TOKENS: usize = 20;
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

/// Whether a connection with these scopes, approved on this text, opens the person's record to the program.
pub fn record_open(scopes: &[String], review_terms: i32) -> bool {
    scopes.iter().any(|s| s == "review") && review_terms >= REVIEW_TERMS
}

/// A working connection: the id of the grant and what it allows.
pub struct Allowed {
    pub grant: i64,
    pub scopes: Vec<String>,
    /// Which text about `review` the person approved.
    pub review_terms: i32,
}

impl Allowed {
    pub fn has(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }

    pub fn record_open(&self) -> bool {
        record_open(&self.scopes, self.review_terms)
    }
}

pub async fn allowed(c: &impl GenericClient, program_id: i64, user_id: i64) -> Result<Option<Allowed>> {
    Ok(c
        .query_opt(
            &format!(
                "SELECT g.id, g.scopes, g.review_terms
                 FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE g.program_id = $1 AND g.user_id = $2 AND {LIVE}"
            ),
            &[&program_id, &user_id],
        )
        .await?
        .map(|r| Allowed { grant: r.get(0), scopes: r.get(1), review_terms: r.get(2) }))
}

/// The connection an app's token belongs to. Removed, run out, a banned account and an address taken away all end it on
/// the next request.
pub struct Token {
    pub user_id: i64,
    pub slug: String,
    pub allowed: Allowed,
    pub banned: bool,
}

/// Whether the grant `g` was given this token (`$1`): its own, or one from an earlier sign-in that it carried over.
pub const HAS_TOKEN: &str = "(g.token_hash = $1 OR g.older_token_hashes @> ARRAY[$1::text])";

pub async fn by_token(c: &impl GenericClient, token: &str) -> Result<Option<Token>> {
    find_token(c, token, LIVE).await
}

/// `by_token`, also finding a banned person's otherwise live token.
pub async fn by_token_any_trust(c: &impl GenericClient, token: &str) -> Result<Option<Token>> {
    find_token(c, token, LIVE_ANY_TRUST).await
}

async fn find_token(c: &impl GenericClient, token: &str, live: &str) -> Result<Option<Token>> {
    if !token.starts_with(TOKEN_PREFIX) || token.len() > 128 {
        return Ok(None);
    }
    Ok(c
        .query_opt(
            &format!(
                "SELECT g.id, g.user_id, p.slug, g.scopes, g.review_terms, u.trust = 'banned'
                 FROM app_grants g JOIN programs p ON p.id = g.program_id JOIN users u ON u.id = g.user_id
                 WHERE {HAS_TOKEN} AND {live}"
            ),
            &[&hash(token)],
        )
        .await?
        .map(|r| Token {
            user_id: r.get(1),
            slug: r.get(2),
            allowed: Allowed { grant: r.get(0), scopes: r.get(3), review_terms: r.get(4) },
            banned: r.get(5),
        }))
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
             WHERE program_id = $1 AND revoked_at IS NULL AND NOT (redirect_uri = ANY($2))
             RETURNING user_id, expires_at > now()",
            &[&program_id, &addresses],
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
