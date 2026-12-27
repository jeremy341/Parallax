pub mod mock;
mod mock_key;
pub mod oidc;

use axum::extract::{FromRequestParts, Query, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;

use crate::accounts::{self, Identity};
use crate::config::Config;
use crate::util::{b64url, cookie, err, hash, random_bytes, random_token, urlenc, AppError, Res};
use crate::St;

pub const SESSION_DAYS: i64 = 30;
const SESSION_MAX_DAYS: i64 = 90;
const FLOW_SECS: i64 = 600;
const REPEAT_SECS: i64 = 60;
pub const SCOPES: &str = "openid profile email slack_id verification_status";

#[derive(Clone, Debug)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub role: String,
    pub is_public: bool,
    pub show_ai_tools: bool,
    pub timezone: String,
}

pub const USER_COLUMNS: &str =
    "u.id, u.username, u.display_name, u.role, u.is_public, u.show_ai_tools, u.timezone";

impl User {
    pub fn from_row(r: &tokio_postgres::Row) -> User {
        User {
            id: r.get("id"),
            username: r.get("username"),
            display_name: r.get("display_name"),
            role: r.get("role"),
            is_public: r.get("is_public"),
            show_ai_tools: r.get("show_ai_tools"),
            timezone: r.get("timezone"),
        }
    }

    pub fn tz(&self) -> chrono_tz::Tz {
        self.timezone.parse().unwrap_or(chrono_tz::UTC)
    }

    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }

    pub fn is_staff(&self) -> bool {
        self.role == "reviewer" || self.role == "admin"
    }
}

#[derive(Clone)]
pub struct Session {
    pub token: String,
    pub user: User,
}

impl Session {
    pub fn csrf(&self) -> String {
        csrf_for(&self.token)
    }

    pub fn check_csrf(&self, token: &str) -> Res<()> {
        let expected = blake3::derive_key("parallax 2026-11 csrf", self.token.as_bytes());
        match blake3::Hash::from_hex(token.trim()) {
            Ok(h) if h == blake3::Hash::from(expected) => Ok(()),
            _ => Err(err(
                StatusCode::FORBIDDEN,
                "This form expired. Reload the page and try again.",
            )),
        }
    }
}

fn csrf_for(token: &str) -> String {
    blake3::Hash::from(blake3::derive_key(
        "parallax 2026-11 csrf",
        token.as_bytes(),
    ))
    .to_hex()
    .to_string()
}

#[derive(Clone)]
pub struct Current(pub Option<Session>);

pub fn session_cookie(cfg: &Config) -> &'static str {
    if cfg.https() {
        "__Host-parallax_session"
    } else {
        "parallax_session"
    }
}

fn flow_cookie(cfg: &Config) -> &'static str {
    if cfg.https() {
        "__Host-parallax_auth"
    } else {
        "parallax_auth"
    }
}

pub fn set_cookie(cfg: &Config, name: &str, value: &str, max_age: i64) -> String {
    let secure = if cfg.https() { "; Secure" } else { "" };
    format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}")
}

fn append_cookie(res: &mut Response, value: String) -> Res<()> {
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&value).map_err(anyhow::Error::from)?,
    );
    Ok(())
}

/// Slides the expiry at most once an hour; the bool says the cookie should be re-sent with a fresh Max-Age.
pub async fn load(st: &St, h: &HeaderMap) -> Res<Option<(Session, bool, i64)>> {
    let Some(token) = cookie(h, session_cookie(&st.config)) else {
        return Ok(None);
    };
    if token.len() > 128 {
        return Ok(None);
    }
    let c = st.pool.get().await?;
    let row = c
        .query_opt(
            &format!(
                "SELECT (s.last_seen_at < now() - interval '1 hour'
                            OR s.expires_at > s.created_at + make_interval(days => $2)) AS stale,
                        CEIL(EXTRACT(EPOCH FROM (s.created_at + make_interval(days => $2) - now())))::bigint AS lifetime_left,
                        {USER_COLUMNS}
                 FROM web_sessions s JOIN users u ON u.id = s.user_id
                 WHERE s.token_hash = $1 AND s.expires_at > now()
                   AND s.created_at + make_interval(days => $2) > now() AND u.trust <> 'banned'"
            ),
            &[&hash(&token), &(SESSION_MAX_DAYS as i32)],
        )
        .await?;
    let Some(row) = row else { return Ok(None) };
    let stale: bool = row.get("stale");
    let lifetime_left: i64 = row.get("lifetime_left");
    if stale {
        c.execute(
            "UPDATE web_sessions
             SET last_seen_at = now(), expires_at = LEAST(created_at + make_interval(days => $3), now() + make_interval(days => $2))
             WHERE token_hash = $1",
            &[&hash(&token), &(SESSION_DAYS as i32), &(SESSION_MAX_DAYS as i32)],
        )
        .await?;
    }
    Ok(Some((
        Session {
            token,
            user: User::from_row(&row),
        },
        stale,
        lifetime_left.min(SESSION_DAYS * 86400).max(1),
    )))
}

pub struct SignedIn(pub Session);
pub struct MaybeSignedIn(pub Option<Session>);

impl FromRequestParts<St> for MaybeSignedIn {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _: &St) -> Result<Self, Self::Rejection> {
        Ok(MaybeSignedIn(
            parts.extensions.get::<Current>().and_then(|c| c.0.clone()),
        ))
    }
}

impl FromRequestParts<St> for SignedIn {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &St) -> Result<Self, Self::Rejection> {
        if let Some(s) = parts.extensions.get::<Current>().and_then(|c| c.0.clone()) {
            return Ok(SignedIn(s));
        }
        if parts.method == axum::http::Method::GET {
            let next = parts.uri.path_and_query().map_or("/me", |p| p.as_str());
            return Err(Redirect::to(&format!("/auth/login?next={}", urlenc(next))).into_response());
        }
        Err(err(StatusCode::UNAUTHORIZED, "sign in first").into_response())
    }
}

pub fn safe_next(next: Option<&str>) -> String {
    match next {
        Some(n)
            if n.starts_with('/')
                && !n.starts_with("//")
                && n.len() <= 4096
                && !has_unsafe_chars(n)
                && stays_on_origin(n) =>
        {
            n.to_string()
        }
        _ => "/me".to_string(),
    }
}

fn has_unsafe_chars(value: &str) -> bool {
    if value
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return true;
    }
    let mut decoded = Vec::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let Some(hex) = bytes.get(i + 1..i + 3) else {
                return true;
            };
            let Ok(hex) = std::str::from_utf8(hex) else {
                return true;
            };
            let Ok(byte) = u8::from_str_radix(hex, 16) else {
                return true;
            };
            decoded.push(byte);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).map_or(true, |s| {
        s.chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    })
}

fn stays_on_origin(value: &str) -> bool {
    let Ok(base) = reqwest::Url::parse("https://parallax.invalid/") else {
        return false;
    };
    let Ok(target) = base.join(value) else {
        return false;
    };
    target.scheme() == base.scheme()
        && target.host_str() == base.host_str()
        && target.port_or_known_default() == base.port_or_known_default()
}

fn state_matches(query: Option<&str>, cookie: &str) -> bool {
    let Some(query) = query else { return false };
    // Login state is 32 random bytes encoded as unpadded base64url (43 ASCII bytes).
    // HMAC verification uses ring's supported constant-time tag check for equal-length state values.
    if query.len() != 43 || cookie.len() != 43 {
        return false;
    }
    let key = ring::hmac::Key::new(
        ring::hmac::HMAC_SHA256,
        b"parallax oauth state comparison v1",
    );
    let expected = ring::hmac::sign(&key, query.as_bytes());
    ring::hmac::verify(&key, cookie.as_bytes(), expected.as_ref()).is_ok()
}

#[derive(Deserialize)]
pub struct LoginQ {
    next: Option<String>,
}

pub async fn login(
    State(st): State<St>,
    MaybeSignedIn(s): MaybeSignedIn,
    Query(q): Query<LoginQ>,
) -> Res<Response> {
    let next = safe_next(q.next.as_deref());
    if s.is_some() {
        return Ok(Redirect::to(&next).into_response());
    }
    let d = st.oidc.discovery(&st).await.map_err(|e| {
        tracing::error!(error = format!("{e:#}"), "oidc discovery failed");
        err(
            StatusCode::BAD_GATEWAY,
            "Hack Club Auth is not reachable right now, try again in a minute",
        )
    })?;
    let state = b64url(&random_bytes::<32>()?);
    let nonce = b64url(&random_bytes::<32>()?);
    let verifier = b64url(&random_bytes::<32>()?);
    let c = st.pool.get().await?;
    c.execute(
        "INSERT INTO auth_flows (state_hash, nonce, verifier, next, expires_at) VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
        &[&hash(&state), &nonce, &verifier, &next, &(FLOW_SECS as f64)],
    )
    .await?;
    let url = oidc::authorize_url(&d, &st.config, &state, &nonce, &oidc::challenge(&verifier))?;
    let mut res = Redirect::to(&url).into_response();
    append_cookie(
        &mut res,
        set_cookie(&st.config, flow_cookie(&st.config), &state, FLOW_SECS),
    )?;
    Ok(res)
}

#[derive(Deserialize)]
pub struct CallbackQ {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

pub async fn callback(
    State(st): State<St>,
    h: HeaderMap,
    Query(q): Query<CallbackQ>,
) -> Res<Response> {
    let expired = || {
        err(
            StatusCode::BAD_REQUEST,
            "this sign-in link expired, start again from the sign-in button",
        )
    };
    let saved = cookie(&h, flow_cookie(&st.config)).ok_or_else(expired)?;
    if !state_matches(q.state.as_deref(), &saved) {
        return Err(err(
            StatusCode::BAD_REQUEST,
            "sign-in state did not match, start again from the sign-in button",
        ));
    }
    let flow = st
        .pool
        .get()
        .await?
        .query_opt("SELECT nonce, verifier, next, user_id FROM auth_flows WHERE state_hash = $1 AND expires_at > now()", &[&hash(&saved)])
        .await?
        .ok_or_else(expired)?;
    let (nonce, verifier, stored_next): (String, String, String) =
        (flow.get(0), flow.get(1), flow.get(2));
    // Flow data can be edited in storage; validate it again at the redirect boundary.
    let next = safe_next(Some(&stored_next));
    if q.error.is_some() {
        let c = st.pool.get().await?;
        c.execute(
            "DELETE FROM auth_flows WHERE state_hash = $1 AND expires_at > now()",
            &[&hash(&saved)],
        )
        .await?;
        return Err(err(StatusCode::BAD_REQUEST, "sign-in was cancelled"));
    }
    if let Some(user_id) = flow.get::<_, Option<i64>>(3) {
        let c = st.pool.get().await?;
        c.execute(
            "DELETE FROM auth_flows WHERE state_hash = $1 AND expires_at > now()",
            &[&hash(&saved)],
        )
        .await?;
        drop(c);
        return sign_in(&st, &h, user_id, &next).await;
    }
    let code = q
        .code
        .filter(|c| !c.is_empty() && c.len() <= 512)
        .ok_or_else(|| err(StatusCode::BAD_REQUEST, "missing code"))?;
    let failed = |e: anyhow::Error| {
        tracing::warn!(error = format!("{e:#}"), "oidc sign-in failed");
        err(
            StatusCode::BAD_GATEWAY,
            "Hack Club Auth sign-in failed, try again",
        )
    };
    let tokens = oidc::exchange(&st, &code, &verifier)
        .await
        .map_err(failed)?;
    let id = oidc::verify_id_token(&st, &tokens.id_token, &nonce)
        .await
        .map_err(failed)?;
    let info = oidc::userinfo(&st, &tokens.access_token)
        .await
        .map_err(failed)?;
    if info.sub != id.sub {
        return Err(failed(anyhow::anyhow!(
            "userinfo sub does not match the id token"
        )));
    }
    let user_id = accounts::upsert(&st, &Identity::from(info)).await?;
    // The browser may ask for this callback again and drop this answer, session cookie included. It still holds the
    // flow cookie then, so the same request once more within REPEAT_SECS signs the same person in.
    let c = st.pool.get().await?;
    c.execute(
        "INSERT INTO auth_flows (state_hash, nonce, verifier, next, expires_at, user_id)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5), $6)
         ON CONFLICT (state_hash) DO UPDATE
         SET nonce = EXCLUDED.nonce, verifier = EXCLUDED.verifier, next = EXCLUDED.next,
             expires_at = EXCLUDED.expires_at, user_id = EXCLUDED.user_id",
        &[
            &hash(&saved),
            &nonce,
            &verifier,
            &next,
            &(REPEAT_SECS as f64),
            &user_id,
        ],
    )
    .await?;
    drop(c);
    sign_in(&st, &h, user_id, &next).await
}

async fn sign_in(st: &St, h: &HeaderMap, user_id: i64, next: &str) -> Res<Response> {
    let token = random_token("ks_")?;
    let next = safe_next(Some(next));
    let c = st.pool.get().await?;
    let inserted = c
        .query_opt(
            "INSERT INTO web_sessions (token_hash, user_id, expires_at)
             SELECT $1, id, now() + make_interval(days => $3) FROM users WHERE id = $2 AND trust <> 'banned'
             RETURNING user_id",
            &[&hash(&token), &user_id, &(SESSION_DAYS as i32)],
        )
        .await?;
    if inserted.is_none() {
        return Err(err(StatusCode::FORBIDDEN, "This account cannot sign in."));
    }
    if let Some(old) = cookie(h, session_cookie(&st.config)) {
        if let Some(row) = c
            .query_opt(
                "DELETE FROM web_sessions WHERE token_hash = $1 RETURNING user_id",
                &[&hash(&old)],
            )
            .await?
        {
            st.live.revoke_user(row.get(0));
        }
    }
    c.execute(
        "UPDATE users SET last_login_at = now() WHERE id = $1",
        &[&user_id],
    )
    .await?;
    let mut res = Redirect::to(&next).into_response();
    append_cookie(
        &mut res,
        set_cookie(
            &st.config,
            session_cookie(&st.config),
            &token,
            SESSION_DAYS * 86400,
        ),
    )?;
    append_cookie(
        &mut res,
        set_cookie(&st.config, flow_cookie(&st.config), "", 0),
    )?;
    Ok(res)
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf: String,
}

pub fn clear_session(st: &St, res: &mut Response) -> Res<()> {
    append_cookie(
        res,
        set_cookie(&st.config, session_cookie(&st.config), "", 0),
    )
}

pub async fn logout(
    State(st): State<St>,
    SignedIn(s): SignedIn,
    Form(f): Form<CsrfForm>,
) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let c = st.pool.get().await?;
    c.execute(
        "DELETE FROM web_sessions WHERE token_hash = $1",
        &[&hash(&s.token)],
    )
    .await?;
    st.live.revoke_user(s.user.id);
    let mut res = Redirect::to("/").into_response();
    clear_session(&st, &mut res)?;
    Ok(res)
}

pub async fn logout_all(
    State(st): State<St>,
    SignedIn(s): SignedIn,
    Form(f): Form<CsrfForm>,
) -> Res<Response> {
    s.check_csrf(&f.csrf)?;
    let c = st.pool.get().await?;
    c.execute("DELETE FROM web_sessions WHERE user_id = $1", &[&s.user.id])
        .await?;
    st.live.revoke_user(s.user.id);
    let mut res = Redirect::to("/").into_response();
    clear_session(&st, &mut res)?;
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::{safe_next, state_matches};

    #[test]
    fn safe_next_accepts_only_local_paths_without_whitespace_or_backslashes() {
        for path in ["/me", "/me?tab=projects", "/@ada/p/test"] {
            assert_eq!(safe_next(Some(path)), path);
        }
        for path in [
            "https://evil.example/",
            "//evil.example/",
            "/\\evil.example/",
            "/me with spaces",
            "/me\t",
            "/me%20with-space",
            "/me%5c%5cevil.example",
            "/me%0dheader",
            "/bad%escape",
        ] {
            assert_eq!(safe_next(Some(path)), "/me", "{path:?}");
        }
    }

    #[test]
    fn oauth_state_comparison_requires_equal_bytes() {
        let state = "a".repeat(43);
        let mut different = state.clone();
        different.replace_range(42..43, "b");
        assert!(state_matches(Some(&state), &state));
        assert!(!state_matches(Some(&different), &state));
        assert!(!state_matches(Some("short"), &state));
        assert!(!state_matches(None, &state));
    }
}
