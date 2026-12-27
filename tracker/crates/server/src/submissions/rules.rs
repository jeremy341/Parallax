//! Who may do what with one submission, in one place: the workspace's `can` flags and every write ask here.

use axum::http::StatusCode;
use tokio_postgres::GenericClient;

use super::decide::{had_part, taken, took_part};
use super::{coded, conflict, Decision, Sub, Viewer};
use crate::util::{err, Res};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Act {
    Claim,
    Decide,
    Second,
    Reopen,
}

/// What depends on the viewer alone: their role, and the guidelines they have to have read.
pub(super) fn role(viewer: &Viewer, act: Act) -> Res<()> {
    let no = |message| Err(err(StatusCode::FORBIDDEN, message));
    match act {
        Act::Reopen if !viewer.can.lead => return no("Only a lead can do that."),
        Act::Second if !viewer.can.fin => return no("Only a lead or a final reviewer can do a second look."),
        Act::Claim | Act::Decide if !viewer.can.review => return no("Your role cannot claim or decide."),
        _ => {}
    }
    if viewer.unread && act != Act::Reopen {
        return Err(coded(StatusCode::CONFLICT, "guidelines", "Read the program's guidelines first."));
    }
    Ok(())
}

/// Whether this viewer may do `act` with this submission of their program now, and if not, why.
pub(super) async fn may(c: &impl GenericClient, viewer: &Viewer, sub: &Sub, act: Act) -> Res<()> {
    role(viewer, act)?;
    // Claiming is how one takes over, so only the other acts wait for the holder.
    if matches!(act, Act::Decide | Act::Second) && viewer.claimed_by_another(sub) {
        return Err(taken(sub));
    }
    match act {
        Act::Claim => {
            let able = match sub.status.as_str() {
                _ if sub.appeal.is_some() => sub.connected && !had_part(c, sub, viewer.id).await?,
                "waiting" => true,
                "second_look" => viewer.can.fin && first(c, sub).await?.is_some_and(|d| d.decided_by != Some(viewer.id)),
                _ => false,
            };
            if !able {
                return Err(conflict("There is nothing for you to decide here."));
            }
        }
        Act::Decide => {
            if sub.appeal.is_some() {
                if had_part(c, sub, viewer.id).await? {
                    return Err(took_part());
                }
                if !sub.connected {
                    return Err(conflict("The participant removed this program, so the appeal is closed."));
                }
            } else if sub.status != "waiting" {
                return Err(conflict("This is not waiting for a decision."));
            }
        }
        Act::Second => {
            let held = match sub.status.as_str() {
                "second_look" => first(c, sub).await?,
                _ => None,
            };
            let held = held.ok_or_else(|| conflict("This is not waiting for a second look."))?;
            if held.decided_by == Some(viewer.id) {
                return Err(took_part());
            }
        }
        Act::Reopen => {
            if !matches!(sub.status.as_str(), "approved" | "rejected" | "changes") {
                return Err(conflict("Only a decided submission can be reopened."));
            }
            if !sub.connected {
                return Err(conflict("The participant removed this program, so this cannot be reopened."));
            }
        }
    }
    Ok(())
}

/// The first opinion that waits for a second look.
async fn first(c: &impl GenericClient, sub: &Sub) -> Res<Option<Decision>> {
    Decision::latest(c, sub.id, sub.round, &["held"]).await
}
