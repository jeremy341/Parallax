use std::net::{IpAddr, SocketAddr};

use anyhow::{bail, Context, Result};
use parallax_core::attest::{PublicKey, ServerKey};
use reqwest::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    Hca,
    Mock,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub public_url: String,
    pub bind: String,
    pub auth: AuthMode,
    pub issuer: String,
    pub backchannel: Option<String>,
    pub client_id: String,
    pub client_secret: String,
    pub trusted_proxies: Vec<Cidr>,
    pub downloads: Option<std::path::PathBuf>,
    /// Never logged or rendered.
    pub github_token: Option<String>,
    pub github_api: String,
    pub self_delete: bool,
    pub min_agent_version: Option<String>,
    pub latest_agent_version: String,
    /// What one account may store in a UTC day, over all its devices and editors.
    pub daily_upload_rows: i64,
    pub daily_upload_bytes: i64,
    /// Where pictures sent as proof are kept. Unset, the server asks for none and takes none.
    pub proof_dir: Option<std::path::PathBuf>,
    /// What all pictures together may take.
    pub proof_max_bytes: i64,
    /// Lets a program's webhook be `http` on this computer, for trying things out. Only with test sign-ins.
    pub local_webhooks: bool,
    /// The review desk's own server, which `/review` is passed on to. Unset, there is no desk.
    pub review_app: Option<String>,
    /// The Slack app, if both its signing secret and bot token are set.
    pub slack: Option<crate::slack::Slack>,
    /// Where Hackatime is. Only a server with test sign-ins can point it elsewhere.
    pub hackatime_url: String,
    /// Signs upload receipts and claims. Unset, the server issues neither.
    pub server_key: Option<ServerKey>,
    /// Public keys that signed before this one, still honoured and published.
    pub old_keys: Vec<PublicKey>,
}

const PROOF_MAX_BYTES: i64 = 2 * 1024 * 1024 * 1024;

// A day of heavy use is tens of thousands of rows; these leave room for a computer that sends months of its log at once.
const DAILY_UPLOAD_ROWS: i64 = 1_000_000;
const DAILY_UPLOAD_BYTES: i64 = 512 * 1024 * 1024;

impl Config {
    pub fn from_env() -> Result<Config> {
        Config::from_vars(|k| std::env::var(k).ok())
    }

    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Config> {
        let var = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        if var("PARALLAX_DEV_LOGIN").is_some() {
            bail!("PARALLAX_DEV_LOGIN was removed: use PARALLAX_AUTH=mock for test sign-ins");
        }
        let database_url = var("DATABASE_URL").context("DATABASE_URL is not set")?;
        let public_url = origin(
            &var("PUBLIC_URL").unwrap_or_else(|| "http://localhost:8787".into()),
        )
        .context("PUBLIC_URL must be an http(s) origin like https://parallax.example.com")?;
        let bind = var("BIND").unwrap_or_else(|| "127.0.0.1:8787".into());
        let auth = match var("PARALLAX_AUTH").as_deref() {
            None | Some("hca") => AuthMode::Hca,
            Some("mock") => AuthMode::Mock,
            Some(other) => bail!("PARALLAX_AUTH must be hca or mock, not {other:?}"),
        };
        let allow_mock_auth = var("PARALLAX_ALLOW_MOCK_AUTH").as_deref() == Some("1");
        let (issuer, client_id, client_secret) = match auth {
            AuthMode::Hca => {
                if !public_url.starts_with("https://") && !loopback(&public_url) {
                    bail!("PUBLIC_URL must use https for Hack Club Auth outside localhost");
                }
                let issuer = origin_or_path(
                    &var("HCA_URL").unwrap_or_else(|| "https://auth.hackclub.com".into()),
                )
                .context("HCA_URL must be an https URL")?;
                if !issuer.starts_with("https://") && !loopback(&issuer) {
                    bail!("HCA_URL must use https");
                }
                (
                    issuer,
                    var("HCA_CLIENT_ID").context(
                        "HCA_CLIENT_ID is not set (or set PARALLAX_AUTH=mock for local testing)",
                    )?,
                    var("HCA_CLIENT_SECRET").context("HCA_CLIENT_SECRET is not set")?,
                )
            }
            AuthMode::Mock => {
                if (!loopback(&public_url) || !bind_is_loopback(&bind)) && !allow_mock_auth {
                    bail!(
                        "PARALLAX_AUTH=mock lets anyone sign in as anyone; PUBLIC_URL and BIND must be loopback unless PARALLAX_ALLOW_MOCK_AUTH=1"
                    );
                }
                let secret = match var("HCA_CLIENT_SECRET") {
                    Some(s) => s,
                    None => crate::util::random_token("")?,
                };
                (
                    format!("{public_url}/mock-auth"),
                    var("HCA_CLIENT_ID").unwrap_or_else(|| "parallax".into()),
                    secret,
                )
            }
        };
        let backchannel = match auth {
            AuthMode::Mock if !loopback(&public_url) => {
                let port = bind
                    .rsplit_once(':')
                    .and_then(|(_, p)| p.parse::<u16>().ok())
                    .context("BIND must end in a port")?;
                Some(format!("http://127.0.0.1:{port}/mock-auth"))
            }
            _ => None,
        };
        let trusted_proxies = parse_trusted_proxies(var("PARALLAX_TRUSTED_PROXY").as_deref())
            .context("PARALLAX_TRUSTED_PROXY must be 1, loopback, or a comma list of narrow IPs/CIDRs")?;
        let downloads = var("PARALLAX_DOWNLOADS").filter(|d| !d.is_empty()).map(std::path::PathBuf::from);
        if downloads.as_ref().is_some_and(|d| !d.is_absolute()) {
            bail!("PARALLAX_DOWNLOADS must be an absolute path");
        }
        let github_token = var("PARALLAX_GITHUB_TOKEN");
        if github_token
            .as_ref()
            .is_some_and(|t| !t.bytes().all(|b| b.is_ascii_graphic()))
        {
            bail!(
                "PARALLAX_GITHUB_TOKEN must be a single token with no spaces or control characters"
            );
        }
        let github_api = origin_or_path(
            &var("PARALLAX_GITHUB_API").unwrap_or_else(|| "https://api.github.com/graphql".into()),
        )
        .context("PARALLAX_GITHUB_API must be an https URL")?;
        if !github_api.starts_with("https://") && !loopback(&github_api) {
            bail!("PARALLAX_GITHUB_API must use https");
        }
        let self_delete = match var("PARALLAX_SELF_DELETE").as_deref() {
            None | Some("0") => false,
            Some("1") => true,
            Some(other) => bail!("PARALLAX_SELF_DELETE must be 0 or 1, not {other:?}"),
        };
        let latest_agent_version = var("PARALLAX_LATEST_AGENT_VERSION")
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").into());
        let latest = parallax_core::update::release_version(&latest_agent_version)
            .context("PARALLAX_LATEST_AGENT_VERSION must be a valid semver release")?;
        let min_agent_version = match var("PARALLAX_MIN_AGENT_VERSION") {
            Some(version) => {
                let minimum = parallax_core::update::release_version(&version)
                    .context("PARALLAX_MIN_AGENT_VERSION must be a valid semver release")?;
                if minimum > latest {
                    bail!("PARALLAX_MIN_AGENT_VERSION must not be newer than PARALLAX_LATEST_AGENT_VERSION ({latest})");
                }
                Some(minimum.to_string())
            }
            None => None,
        };
        let quota = |key: &str, default: i64| -> Result<i64> {
            match var(key) {
                None => Ok(default),
                Some(v) => v.parse::<i64>().ok().filter(|n| *n > 0).with_context(|| format!("{key} must be a whole number above 0")),
            }
        };
        let daily_upload_rows = quota("PARALLAX_DAILY_UPLOAD_ROWS", DAILY_UPLOAD_ROWS)?;
        let daily_upload_bytes = quota("PARALLAX_DAILY_UPLOAD_BYTES", DAILY_UPLOAD_BYTES)?;
        let proof_dir = var("PARALLAX_PROOF_DIR").map(std::path::PathBuf::from);
        if proof_dir.as_ref().is_some_and(|d| !d.is_absolute()) {
            bail!("PARALLAX_PROOF_DIR must be an absolute path");
        }
        let proof_max_bytes = quota("PARALLAX_PROOF_MAX_BYTES", PROOF_MAX_BYTES)?;
        let local_webhooks = matches!(auth, AuthMode::Mock) && var("PARALLAX_LOCAL_WEBHOOKS").as_deref() == Some("1");
        let review_app = var("PARALLAX_REVIEW_APP")
            .map(|v| origin(&v))
            .transpose()
            .context("PARALLAX_REVIEW_APP must be an http(s) origin like http://127.0.0.1:3100")?;
        let server_key = var("PARALLAX_SERVER_KEY")
            .map(|v| ServerKey::parse(&v).context("PARALLAX_SERVER_KEY must be id:seed, the seed 32 bytes in base64"))
            .transpose()?;
        let old_keys = var("PARALLAX_SERVER_OLD_KEYS")
            .map(|v| {
                v.split(',')
                    .map(|k| PublicKey::parse(k).context("PARALLAX_SERVER_OLD_KEYS must be a comma list of id:publickey"))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        let ids: Vec<&str> = server_key.iter().map(|k| k.id.as_str()).chain(old_keys.iter().map(|k| k.key_id.as_str())).collect();
        if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
            bail!("each server key needs its own id");
        }
        let hackatime_url = var("PARALLAX_HACKATIME_URL")
            .filter(|_| matches!(auth, AuthMode::Mock))
            .map(|v| origin(&v))
            .transpose()
            .context("PARALLAX_HACKATIME_URL must be an http(s) origin")?
            .unwrap_or_else(|| crate::hackatime::DEFAULT_URL.into());
        let slack_url = var("PARALLAX_SLACK_URL")
            .filter(|_| matches!(auth, AuthMode::Mock))
            .map(|v| origin(&v))
            .transpose()
            .context("PARALLAX_SLACK_URL must be an http(s) origin")?
            .unwrap_or_else(|| crate::slack::DEFAULT_URL.into());
        let slack = match (var("PARALLAX_SLACK_SIGNING_SECRET"), var("PARALLAX_SLACK_BOT_TOKEN")) {
            (Some(signing_secret), Some(bot_token)) if !signing_secret.is_empty() && !bot_token.is_empty() => {
                Some(crate::slack::Slack { signing_secret, bot_token, url: slack_url })
            }
            _ => None,
        };
        Ok(Config {
            slack,
            hackatime_url,
            server_key,
            old_keys,
            review_app,
            local_webhooks,
            database_url,
            public_url,
            bind,
            auth,
            issuer,
            backchannel,
            client_id,
            client_secret,
            trusted_proxies,
            downloads,
            github_token,
            github_api,
            self_delete,
            min_agent_version,
            latest_agent_version: latest.to_string(),
            daily_upload_rows,
            daily_upload_bytes,
            proof_dir,
            proof_max_bytes,
        })
    }

    /// The current key first.
    pub fn published_keys(&self) -> Vec<PublicKey> {
        self.server_key.iter().map(ServerKey::public).chain(self.old_keys.iter().cloned()).collect()
    }

    pub fn provider_url(&self, url: &str) -> String {
        match (&self.backchannel, url.strip_prefix(&self.issuer)) {
            (Some(base), Some(rest)) => format!("{base}{rest}"),
            _ => url.to_string(),
        }
    }

    pub fn https(&self) -> bool {
        self.public_url.starts_with("https://")
    }

    /// Set when the server is evidently behind a proxy that it was not told about.
    pub fn proxy_warning(&self) -> Option<&'static str> {
        (self.https() && self.trusted_proxies.is_empty()).then_some(
            "PUBLIC_URL uses https but PARALLAX_TRUSTED_PROXY is not set. Behind a proxy every visitor then shares one \
             rate limit. Set it to the address the proxy connects from (see the deployment notes).",
        )
    }

    pub fn test_mode(&self) -> bool {
        self.auth == AuthMode::Mock
    }

    pub fn host(&self) -> &str {
        self.public_url
            .split_once("://")
            .map_or(self.public_url.as_str(), |(_, h)| h)
    }
}

fn origin(s: &str) -> Result<String> {
    let u = Url::parse(s)?;
    if !matches!(u.scheme(), "http" | "https")
        || u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.path() != "/"
    {
        bail!("not a plain HTTP(S) origin");
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

fn origin_or_path(s: &str) -> Result<String> {
    let u = Url::parse(s)?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() || u.query().is_some() {
        bail!("not a base URL: {s}");
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

fn loopback(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else { return false };
    let Some(h) = u.host_str() else { return false };
    let h = h.trim_start_matches('[').trim_end_matches(']');
    h == "localhost"
        || h.ends_with(".localhost")
        || h.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn bind_is_loopback(bind: &str) -> bool {
    bind.parse::<SocketAddr>()
        .is_ok_and(|addr| addr.ip().is_loopback())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    bits: u8,
}

fn parse_trusted_proxies(value: Option<&str>) -> Result<Vec<Cidr>> {
    let Some(value) = value else { return Ok(Vec::new()) };
    let mut proxies = Vec::new();
    for entry in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let cidrs = match entry {
            // The shorthand names one loopback address, not every address in 127/8.
            "1" | "loopback" => vec![Cidr::parse("127.0.0.1/32")?, Cidr::parse("::1/128")?],
            entry => vec![Cidr::parse(entry)?],
        };
        for cidr in cidrs {
            let sufficiently_narrow = match cidr.addr {
                IpAddr::V4(ip) => cidr.bits >= 16 || (ip.is_loopback() && cidr.bits >= 8),
                IpAddr::V6(_) => cidr.bits >= 48,
            };
            if !sufficiently_narrow {
                bail!("trusted proxy range {entry:?} is too broad; use IPv4 /16 or narrower, or IPv6 /48 or narrower");
            }
            proxies.push(cidr);
        }
    }
    Ok(proxies)
}

impl Cidr {
    pub fn parse(s: &str) -> Result<Cidr> {
        let (ip, bits) = match s.split_once('/') {
            Some((ip, b)) => (ip.parse::<IpAddr>()?, Some(b.parse::<u8>()?)),
            None => (s.parse::<IpAddr>()?, None),
        };
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let bits = bits.unwrap_or(max);
        if bits > max {
            bail!("bad prefix length in {s}");
        }
        Ok(Cidr { addr: ip, bits })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
            v4 => v4,
        };
        match (self.addr, ip) {
            (IpAddr::V4(a), IpAddr::V4(b)) => {
                let mask = if self.bits == 0 {
                    0
                } else {
                    u32::MAX << (32 - self.bits)
                };
                u32::from(a) & mask == u32::from(b) & mask
            }
            (IpAddr::V6(a), IpAddr::V6(b)) => {
                let mask = if self.bits == 0 {
                    0
                } else {
                    u128::MAX << (128 - self.bits)
                };
                u128::from(a) & mask == u128::from(b) & mask
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn local_webhooks_need_test_sign_ins() {
        let with = |auth: &str, local: &str| {
            let vars = [("DATABASE_URL", "postgres://x/y"), ("PARALLAX_AUTH", auth), ("PARALLAX_LOCAL_WEBHOOKS", local),
                        ("HCA_CLIENT_ID", "id"), ("HCA_CLIENT_SECRET", "secret")];
            super::Config::from_vars(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string())).unwrap().local_webhooks
        };
        assert!(with("mock", "1"));
        assert!(!with("mock", "") && !with("mock", "true") && !with("hca", "1"));
    }

    use super::*;
    use std::collections::HashMap;

    fn cfg(vars: &[(&str, &str)]) -> Result<Config> {
        let m: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_vars(|k| m.get(k).cloned())
    }

    #[test]
    fn mock_needs_opt_in_off_localhost() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        assert!(cfg(&[db, ("PARALLAX_AUTH", "mock")]).is_ok());
        assert!(cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("PUBLIC_URL", "https://parallax.example.com")
        ])
        .is_err());
        assert!(cfg(&[db, ("PARALLAX_AUTH", "mock"), ("BIND", "0.0.0.0:8787")]).is_err());
        assert!(cfg(&[db, ("PARALLAX_AUTH", "mock"), ("BIND", "[::]:8787")]).is_err());
        assert!(cfg(&[db, ("PARALLAX_AUTH", "mock"), ("BIND", "[::1]:8787")]).is_ok());
        let c = cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("PUBLIC_URL", "https://parallax.example.com"),
            ("PARALLAX_ALLOW_MOCK_AUTH", "1"),
        ])
        .unwrap();
        assert!(c.test_mode());
        assert_eq!(c.issuer, "https://parallax.example.com/mock-auth");
        assert!(cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("BIND", "0.0.0.0:8787"),
            ("PARALLAX_ALLOW_MOCK_AUTH", "1")
        ])
        .is_ok());
    }

    #[test]
    fn public_url_rejects_credentials_and_fragments() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let client_id = ("HCA_CLIENT_ID", "id");
        let client_secret = ("HCA_CLIENT_SECRET", "s");
        for public in [
            "https://user:private@example.com",
            "https://example.com/#fragment",
        ] {
            assert!(
                cfg(&[db, client_id, client_secret, ("PUBLIC_URL", public)]).is_err(),
                "{public}"
            );
        }
    }

    #[test]
    fn mock_behind_a_proxy_talks_to_itself_over_loopback() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let public = cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("PUBLIC_URL", "https://parallax.example.com"),
            ("PARALLAX_ALLOW_MOCK_AUTH", "1"),
            ("BIND", "0.0.0.0:8787"),
        ])
        .unwrap();
        assert_eq!(
            public.provider_url("https://parallax.example.com/mock-auth/oauth/token"),
            "http://127.0.0.1:8787/mock-auth/oauth/token"
        );
        assert_eq!(
            public.provider_url("https://elsewhere.example.com/x"),
            "https://elsewhere.example.com/x"
        );
        let local = cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("PUBLIC_URL", "http://127.0.0.1:9000"),
        ])
        .unwrap();
        assert_eq!(
            local.provider_url("http://127.0.0.1:9000/mock-auth/oauth/token"),
            "http://127.0.0.1:9000/mock-auth/oauth/token"
        );
        let hca = cfg(&[db, ("HCA_CLIENT_ID", "id"), ("HCA_CLIENT_SECRET", "s")]).unwrap();
        assert_eq!(
            hca.provider_url("https://auth.hackclub.com/oauth/token"),
            "https://auth.hackclub.com/oauth/token"
        );
    }

    #[test]
    fn hca_needs_credentials_and_rejects_dev_login() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        assert!(cfg(&[db]).is_err());
        let c = cfg(&[
            db,
            ("HCA_CLIENT_ID", "id"),
            ("HCA_CLIENT_SECRET", "s"),
            ("PUBLIC_URL", "https://k.example.com/"),
        ])
        .unwrap();
        assert_eq!(c.public_url, "https://k.example.com");
        assert_eq!(c.issuer, "https://auth.hackclub.com");
        assert!(cfg(&[db, ("PARALLAX_DEV_LOGIN", "1"), ("PARALLAX_AUTH", "mock")]).is_err());
        assert!(cfg(&[
            db,
            ("PARALLAX_AUTH", "mock"),
            ("PUBLIC_URL", "https://k.example.com/app")
        ])
        .is_err());
    }

    #[test]
    fn agent_versions_are_semver_validated_and_default_to_the_workspace_release() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let mock = ("PARALLAX_AUTH", "mock");
        let c = cfg(&[db, mock]).unwrap();
        assert_eq!(c.min_agent_version, None);
        assert_eq!(c.latest_agent_version, env!("CARGO_PKG_VERSION"));

        let c = cfg(&[
            db,
            mock,
            ("PARALLAX_MIN_AGENT_VERSION", "0.1.19"),
            ("PARALLAX_LATEST_AGENT_VERSION", "0.1.20"),
        ])
        .unwrap();
        assert_eq!(c.min_agent_version.as_deref(), Some("0.1.19"));
        assert_eq!(c.latest_agent_version, "0.1.20");
        assert!(cfg(&[db, mock, ("PARALLAX_MIN_AGENT_VERSION", "v0.1.19")]).is_err());
        assert!(cfg(&[db, mock, ("PARALLAX_MIN_AGENT_VERSION", "0.1")]).is_err());
        assert!(cfg(&[db, mock, ("PARALLAX_LATEST_AGENT_VERSION", "not-semver")]).is_err());
        assert!(cfg(&[
            db,
            mock,
            ("PARALLAX_MIN_AGENT_VERSION", "0.1.21"),
            ("PARALLAX_LATEST_AGENT_VERSION", "0.1.20"),
        ])
        .is_err());
    }

    #[test]
    fn github_check_is_optional_and_keeps_its_token_safe() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let mock = ("PARALLAX_AUTH", "mock");
        let c = cfg(&[db, mock]).unwrap();
        assert!(c.github_token.is_none());
        assert_eq!(c.github_api, "https://api.github.com/graphql");
        let c = cfg(&[
            db,
            mock,
            ("PARALLAX_GITHUB_TOKEN", " ghp_abc "),
            ("PARALLAX_GITHUB_API", "http://127.0.0.1:9000/graphql"),
        ])
        .unwrap();
        assert_eq!(c.github_token.as_deref(), Some("ghp_abc"));
        assert_eq!(c.github_api, "http://127.0.0.1:9000/graphql");
        assert!(cfg(&[db, mock, ("PARALLAX_GITHUB_TOKEN", "two words")]).is_err());
        assert!(cfg(&[
            db,
            mock,
            ("PARALLAX_GITHUB_API", "http://github.example.com/graphql")
        ])
        .is_err());
    }

    #[test]
    fn an_https_server_without_a_trusted_proxy_is_warned_about() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let hca = [("HCA_CLIENT_ID", "id"), ("HCA_CLIENT_SECRET", "s")];
        let public = ("PUBLIC_URL", "https://k.example.com");
        assert!(cfg(&[db, hca[0], hca[1], public]).unwrap().proxy_warning().is_some());
        assert!(cfg(&[db, hca[0], hca[1], public, ("PARALLAX_TRUSTED_PROXY", "10.1.2.3")]).unwrap().proxy_warning().is_none());
        assert!(cfg(&[db, ("PARALLAX_AUTH", "mock")]).unwrap().proxy_warning().is_none(), "plain http on this computer");
    }

    #[test]
    fn daily_upload_limits_are_positive_numbers() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let mock = ("PARALLAX_AUTH", "mock");
        assert_eq!(cfg(&[db, mock]).unwrap().daily_upload_rows, DAILY_UPLOAD_ROWS);
        assert_eq!(cfg(&[db, mock, ("PARALLAX_DAILY_UPLOAD_BYTES", "7")]).unwrap().daily_upload_bytes, 7);
        for bad in ["0", "-1", "lots"] {
            assert!(cfg(&[db, mock, ("PARALLAX_DAILY_UPLOAD_ROWS", bad)]).is_err(), "{bad}");
        }
    }

    #[test]
    fn cidrs() {
        let c = Cidr::parse("172.16.0.0/12").unwrap();
        assert!(c.contains("172.18.0.1".parse().unwrap()));
        assert!(!c.contains("10.0.0.1".parse().unwrap()));
        assert!(c.contains("::ffff:172.18.0.1".parse().unwrap()));
        assert!(Cidr::parse("::1/128")
            .unwrap()
            .contains("::1".parse().unwrap()));
        assert!(Cidr::parse("1.2.3.4/33").is_err());
    }

    #[test]
    fn trusted_proxy_ranges_are_narrow_and_loopback_shorthand_is_exact() {
        let db = ("DATABASE_URL", "postgres://x@localhost/x");
        let mock = ("PARALLAX_AUTH", "mock");
        for range in ["0.0.0.0/0", "::/0", "10.0.0.0/8", "2001:db8::/32"] {
            assert!(cfg(&[db, mock, ("PARALLAX_TRUSTED_PROXY", range)]).is_err(), "{range}");
        }

        let shorthand = cfg(&[db, mock, ("PARALLAX_TRUSTED_PROXY", "loopback")]).unwrap();
        assert!(shorthand.trusted_proxies.iter().any(|c| c.contains("127.0.0.1".parse().unwrap())));
        assert!(!shorthand.trusted_proxies.iter().any(|c| c.contains("127.0.0.2".parse().unwrap())));
        assert!(shorthand.trusted_proxies.iter().any(|c| c.contains("::1".parse().unwrap())));

        let explicit = cfg(&[db, mock, ("PARALLAX_TRUSTED_PROXY", "127.0.0.0/8")]).unwrap();
        assert!(explicit.trusted_proxies.iter().any(|c| c.contains("127.0.0.2".parse().unwrap())));
    }
}
