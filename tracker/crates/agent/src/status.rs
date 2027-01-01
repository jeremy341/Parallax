use std::sync::{Arc, RwLock};

use serde::Serialize;

#[derive(Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Signin {
    #[default]
    Idle,
    Waiting { code: String },
    Failed { reason: String },
}

impl std::fmt::Debug for Signin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Signin::Idle => write!(f, "Idle"),
            Signin::Waiting { .. } => f.debug_struct("Waiting").field("code", &"<redacted>").finish(),
            Signin::Failed { reason } => f.debug_struct("Failed").field("reason", reason).finish(),
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
pub struct SiteRule {
    pub site: String,
    pub label: parallax_core::event::Category,
}

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub version: &'static str,
    pub local_only: bool,
    pub focus: &'static str,
    pub idle: &'static str,
    pub today_secs: f64,
    /// Today by project, for the routes that give figures. Never part of `/v1/status`.
    #[serde(skip)]
    pub today: parallax_core::summary::Day,
    /// Today's projects that may be named where someone else could see, most time first. No excluded or hidden one.
    #[serde(skip)]
    pub today_public: Vec<(String, f64)>,
    pub paused_until: Option<f64>,
    pub tracking_off: bool,
    pub tracking_error: bool,
    /// Whether `window_kind` is written (docs/window-kinds.md). The browser extension asks before it sends a category.
    pub window_kinds: bool,
    /// The person's own site rules, while window kinds is on: the browser extension applies them, so a site's name never
    /// leaves the browser.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub window_site_rules: Vec<SiteRule>,
    /// Whether the programs in front are kept on this computer (docs/programs-in-front.md).
    pub programs: bool,
    /// Why the event log can't be written, while it can't.
    pub save_error: Option<String>,
    /// Why nothing is recorded, while the excluded folders can't be read.
    pub exclusions_error: Option<String>,
    pub username: Option<String>,
    pub server: Option<String>,
    pub last_upload: Option<f64>,
    pub upload_error: Option<String>,
    /// This computer's clock minus the server's, while signed in.
    pub clock_skew_secs: Option<f64>,
    pub token_rejected: bool,
    pub update: Option<String>,
    pub update_required: bool,
    pub update_min_version: Option<String>,
    pub update_latest_version: Option<String>,
    pub signin: Signin,
}

impl std::fmt::Debug for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Status")
            .field("version", &self.version)
            .field("local_only", &self.local_only)
            .field("focus", &self.focus)
            .field("idle", &self.idle)
            .field("today_secs", &self.today_secs)
            .field("paused_until", &self.paused_until)
            .field("tracking_off", &self.tracking_off)
            .field("tracking_error", &self.tracking_error)
            .field("window_kinds", &self.window_kinds)
            .field("programs", &self.programs)
            .field("save_error", &self.save_error)
            .field("exclusions_error", &self.exclusions_error)
            .field("username", &self.username)
            .field("server", &self.server)
            .field("last_upload", &self.last_upload)
            .field("upload_error", &self.upload_error)
            .field("token_rejected", &self.token_rejected)
            .field("update", &self.update)
            .field("update_required", &self.update_required)
            .field("update_min_version", &self.update_min_version)
            .field("update_latest_version", &self.update_latest_version)
            .field("signin", &self.signin)
            .finish()
    }
}

pub type Shared = Arc<RwLock<Status>>;

pub fn shared() -> Shared {
    Arc::new(RwLock::new(Status { version: env!("CARGO_PKG_VERSION"), ..Status::default() }))
}

pub fn set(s: &Shared, f: impl FnOnce(&mut Status)) {
    if let Ok(mut g) = s.write() {
        f(&mut g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_signin_code() {
        let s = Status {
            signin: Signin::Waiting { code: "super-secret-code".into() },
            ..Status::default()
        };
        let dbg = format!("{s:?}");
        assert!(!dbg.contains("super-secret-code"), "{dbg}");
        assert!(dbg.contains("<redacted>"), "{dbg}");
    }
}
