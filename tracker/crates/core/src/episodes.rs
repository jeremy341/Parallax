//! Content-free evidence candidates for future reviewer navigation.
//! These flags DO NOT award human seconds or assert that a participant learned.
use serde::{Deserialize, Serialize};
use crate::event::{Event, Kind};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeKind { ParticipantIntervention, ToolOutput, AgentFileChange }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceMarker {
    pub at: f64,
    pub project: Option<String>,
    pub session: Option<String>,
    pub kind: EpisodeKind,
    pub interpretation: String,
}

/// Reconstructs only event types already permitted by the local log.
/// Prompts and tool results are not inspected here, so no content is retained.
/// The tool must not claim it can infer architectural quality from word count.
pub fn markers(events: &[Event]) -> Vec<EvidenceMarker> {
    let mut out = Vec::new();
    for event in events {
        let (kind, session, interpretation) = match &event.kind {
            Kind::Answered { session, .. } => (EpisodeKind::ParticipantIntervention, Some(session.clone()), "Human response recorded; meaning unverified."),
            Kind::ReplyDone { session, .. } => (EpisodeKind::ToolOutput, Some(session.clone()), "Agent response completed; human review unverified."),
            Kind::AgentEdit { session, .. } => (EpisodeKind::AgentFileChange, Some(session.clone()), "Agent-reported edit; not a human edit."),
            _ => continue,
        };
        out.push(EvidenceMarker {
            at: event.ts,
            project: event.project.clone(),
            session,
            kind,
            interpretation: interpretation.to_string(),
        });
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.project.cmp(&b.project)).then(a.session.cmp(&b.session)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_agent_change_is_not_a_human_contribution() {
        let e = vec![
            Event::new(5.0, Some("app".into()), Kind::AgentEdit { session: "s".into(), path: "secret.rs".into(), added: 4, removed: 2 }),
            Event::new(10.0, Some("app".into()), Kind::Answered { session: "s".into(), asked: 8.0, why: crate::event::Ask::Plan, shown_words: 10, answer_words: 1 }),
        ];
        let marks = markers(&e);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].kind, EpisodeKind::AgentFileChange);
        assert_eq!(marks[1].kind, EpisodeKind::ParticipantIntervention);
        assert!(!format!("{marks:?}").contains("secret.rs"));
    }
}
