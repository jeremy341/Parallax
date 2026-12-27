//! "An app wants to connect": a program registered by staff asks to read a person's counted hours.
//!
//! The person says Authorize or Cancel, and can remove the app at any moment. The app gets an authorization code on its
//! registered address, trades it once with its PKCE verifier for a token, and that token reads one endpoint: the
//! person's counted time, in total and by project. It writes nothing. Codes and tokens are stored as hashes.

use anyhow::{bail, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use deadpool_postgres::{GenericClient, Pool};
use serde_json::json;

use crate::audit;
use crate::outbound;
use crate::util::Refused;

pub const TOKEN_PREFIX: &str = "app_";
pub const CODE_PREFIX: &str = "apc_";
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
}

/// The program with this slug, only if `redirect_uri` is one of its addresses, character for character.
pub async fn program_for(c: &impl GenericClient, slug: &str, redirect_uri: &str) -> Result<Option<Program>> {
    Ok(c
        .query_opt(
            "SELECT id, slug, name FROM programs WHERE slug = $1 AND $2 = ANY(redirect_uris)",
            &[&slug, &redirect_uri],
        )
        .await?
        .map(|r| Program { id: r.get(0), slug: r.get(1), name: r.get(2) }))
}

fn check_redirect(raw: &str) -> Result<()> {
    if raw.len() > MAX_REDIRECT_LEN {
        bail!(Refused(format!("an address is at most {MAX_REDIRECT_LEN} characters")));
    }
    let url = match outbound::parse_target(raw) {
        Ok(url) => url,
        Err(e) => bail!(Refused(format!("{raw}: {}", e.message()))),
    };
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
    let mut disconnected = 0;
    for row in cut.iter().filter(|r| r.get::<_, bool>(1)) {
        audit::log(&tx, actor, "app.disconnect_staff", Some(row.get(0)), json!({ "program": slug })).await?;
        disconnected += 1;
    }
    audit::log(
        &tx,
        actor,
        "program.addresses",
        None,
        json!({ "program": slug, "addresses": addresses, "disconnected": disconnected, "via": via }),
    )
    .await?;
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
