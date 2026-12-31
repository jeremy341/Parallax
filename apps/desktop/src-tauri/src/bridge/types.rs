use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub reachable: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub local_only: bool,
    pub focus: Option<String>,
    pub idle: Option<String>,
    pub today_secs: f64,
    pub paused_until: Option<f64>,
    pub tracking_off: bool,
    pub tracking_error: bool,
    /// The `window_kind` setting; none from a tracker that has no such setting.
    pub window_kinds: Option<bool>,
    /// Whether the programs in front are kept on this computer; none from a tracker that can't.
    pub programs: Option<bool>,
    /// Why the tracker can't write its log, while it can't.
    pub save_error: Option<String>,
    pub username: Option<String>,
    pub server: Option<String>,
    pub last_upload: Option<f64>,
    pub upload_error: Option<String>,
    pub token_rejected: bool,
    pub update: Option<String>,
    pub update_required: bool,
    pub update_min_version: Option<String>,
    pub update_latest_version: Option<String>,
    pub signin: Value,
    /// Set when something answered, or should have, but the app could not read it. Not the same as
    /// "not running": the tracker may well be recording.
    pub problem: Option<String>,
}

impl DaemonStatus {
    pub fn unavailable(installed: bool) -> Self {
        Self {
            installed,
            ..Self::default()
        }
    }

    pub fn unreadable(installed: bool, problem: String) -> Self {
        Self {
            problem: Some(problem),
            ..Self::unavailable(installed)
        }
    }
}

#[derive(Deserialize)]
pub(super) struct DaemonWireStatus {
    version: Option<String>,
    local_only: bool,
    focus: String,
    idle: String,
    today_secs: f64,
    paused_until: Option<f64>,
    tracking_off: bool,
    tracking_error: bool,
    #[serde(default)]
    window_kinds: Option<bool>,
    #[serde(default)]
    programs: Option<bool>,
    save_error: Option<String>,
    /// Why nothing is recorded, shown where a failure to save is: either way nothing new reaches the disk.
    #[serde(default)]
    exclusions_error: Option<String>,
    username: Option<String>,
    server: Option<String>,
    last_upload: Option<f64>,
    upload_error: Option<String>,
    token_rejected: bool,
    update: Option<String>,
    update_required: bool,
    update_min_version: Option<String>,
    update_latest_version: Option<String>,
    #[serde(default)]
    signin: Value,
}

impl DaemonWireStatus {
    pub fn into_public(self, installed: bool) -> DaemonStatus {
        DaemonStatus {
            reachable: true,
            installed,
            version: self.version,
            local_only: self.local_only,
            focus: nonempty(self.focus),
            idle: nonempty(self.idle),
            today_secs: self.today_secs,
            paused_until: self.paused_until,
            tracking_off: self.tracking_off,
            tracking_error: self.tracking_error,
            window_kinds: self.window_kinds,
            programs: self.programs,
            save_error: self.save_error.or(self.exclusions_error),
            username: self.username,
            server: self.server,
            last_upload: self.last_upload,
            upload_error: self.upload_error,
            token_rejected: self.token_rejected,
            update: self.update,
            update_required: self.update_required,
            update_min_version: self.update_min_version,
            update_latest_version: self.update_latest_version,
            signin: self.signin,
            problem: None,
        }
    }
}

fn nonempty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

/// One day of `GET /v1/programs` (tracker/docs/programs-in-front.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgramDay {
    pub on: bool,
    pub date: String,
    pub any: bool,
    pub rows: Vec<ProgramRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgramRow {
    pub hour: u32,
    pub program: String,
    pub project: Option<String>,
    pub seconds: f64,
}
