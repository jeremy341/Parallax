//! Privacy policy for optional non-video observations. A permission is prospective;
//! it never grants retrospective import, content upload or reviewer access.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage { Complete, Partial, Unsupported, Unknown }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OptionalSignals {
    pub browser_context: bool,
    pub inspect_agent_content_locally: bool,
    pub retain_selected_excerpts: bool,
    pub cloud_analysis: bool,
    pub reviewer_share: bool,
}

impl OptionalSignals {
    pub fn may_retain_excerpts(self) -> bool {
        self.inspect_agent_content_locally && self.retain_selected_excerpts
    }
    pub fn may_cloud_analyze(self) -> bool {
        self.inspect_agent_content_locally && self.cloud_analysis
    }
    pub fn may_share_with_reviewers(self) -> bool {
        self.may_retain_excerpts() && self.reviewer_share
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedActor { Human, Agent, Tool, Unknown }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_is_private() {
        let s = OptionalSignals::default();
        assert!(!s.browser_context);
        assert!(!s.may_retain_excerpts());
        assert!(!s.may_cloud_analyze());
        assert!(!s.may_share_with_reviewers());
    }
    #[test]
    fn sharing_requires_inspection_and_retention_permissions() {
        let s = OptionalSignals { reviewer_share: true, cloud_analysis: true, ..Default::default() };
        assert!(!s.may_share_with_reviewers());
        assert!(!s.may_cloud_analyze());
        let s = OptionalSignals { inspect_agent_content_locally: true, retain_selected_excerpts: true, reviewer_share: true, ..Default::default() };
        assert!(s.may_share_with_reviewers());
        assert!(!s.may_cloud_analyze());
    }
}
