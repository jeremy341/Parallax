//! Who may do what with one submission, in one place: the workspace's `can` flags and every write ask here.

use axum::http::StatusCode;
use tokio_postgres::GenericClient;

use super::decide::{taken, took_part};
use super::{coded, conflict, Decision, Sub, Viewer};
use crate::util::{err, Res};
use crate::web::programs::Can;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Act {
    Claim,
    Decide,
    Second,
    Reopen,
    Hold,
    Unhold,
    FraudAsk,
    FraudScore,
    BanPropose,
    BanDecide,
    BanDrop,
}

/// What depends on the viewer alone: their role, and the guidelines they have to have read.
pub(super) fn role(viewer: &Viewer, act: Act) -> Res<()> {
    let no = |message| Err(err(StatusCode::FORBIDDEN, message));
    match act {
        Act::Reopen | Act::BanDecide if !viewer.can.lead => return no("Only a lead can do that."),
        Act::Second if !viewer.can.review => return no(SECOND),
        Act::Claim | Act::Decide | Act::BanPropose | Act::BanDecide if !viewer.can.review => {
            return no("Your role cannot claim or decide.")
        }
        Act::Hold | Act::FraudAsk if viewer.role == "fraud" => return no("Your role is fraud reviews only."),
        Act::FraudScore if !viewer.can.fraud => return no("Your role cannot do fraud reviews."),
        _ => {}
    }
    let deciding = matches!(act, Act::Claim | Act::Decide | Act::Second | Act::BanPropose | Act::BanDecide);
    if viewer.unread && deciding {
        return Err(coded(StatusCode::CONFLICT, "guidelines", "Read the program's guidelines first."));
    }
    Ok(())
}

/// Whether this viewer may do `act` with this submission of their program now, and if not, why.
pub(super) async fn may(c: &impl GenericClient, viewer: &Viewer, sub: &Sub, act: Act) -> Res<()> {
    role(viewer, act)?;
    let deciding = matches!(act, Act::Claim | Act::Decide | Act::Second | Act::BanPropose | Act::BanDecide | Act::BanDrop);
    if deciding && sub.hold.is_some() {
        return Err(coded(StatusCode::CONFLICT, "held", "This submission is on hold."));
    }
    // Claiming is how one takes over, so only the other acts wait for the holder.
    if matches!(act, Act::Decide | Act::Second | Act::BanPropose) && viewer.claimed_by_another(sub) {
        return Err(taken(sub));
    }
    match act {
        Act::Claim => {
            let able = match sub.status.as_str() {
                _ if sub.appeal.is_some() => sub.connected && may_appeal(c, sub, viewer.id).await?,
                "waiting" => true,
                "second_look" => match first(c, sub).await? {
                    Some(held) => may_second(c, sub, viewer.id, held.decided_by).await?,
                    None => false,
                },
                _ => false,
            };
            if !able {
                return Err(conflict("There is nothing for you to decide here."));
            }
        }
        Act::Decide => {
            if sub.appeal.is_some() {
                if !may_appeal(c, sub, viewer.id).await? {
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
            if !may_second(c, sub, viewer.id, held.decided_by).await? {
                return Err(if held.decided_by == Some(viewer.id) { took_part() } else { err(StatusCode::FORBIDDEN, SECOND) });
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
        Act::Hold => {
            if !sub.live() {
                return Err(conflict("Only a waiting submission can be put on hold."));
            }
            if sub.hold.is_some() {
                return Err(conflict("This is already on hold."));
            }
        }
        Act::Unhold => {
            let hold = sub.hold.as_ref().ok_or_else(|| conflict("This is not on hold."))?;
            if !viewer.can.lead && hold.by != Some(viewer.id) {
                return Err(err(StatusCode::FORBIDDEN, "Only the person who put it on hold, or a lead, can release it."));
            }
        }
        Act::FraudAsk | Act::FraudScore => {
            if !sub.live() {
                return Err(conflict("A fraud review is about a submission that still waits."));
            }
        }
        Act::BanPropose => {
            if sub.appeal.is_some() || sub.status != "waiting" {
                return Err(conflict("A ban is proposed in the first pass."));
            }
            if sub.banned {
                return Err(conflict("This person is already banned from this program."));
            }
        }
        Act::BanDrop => {
            let proposal = sub.proposal.as_ref().ok_or_else(|| conflict("No ban is proposed for this."))?;
            if proposal["by_id"] != viewer.id {
                return Err(err(StatusCode::FORBIDDEN, "Only the person who proposed it can take it back."));
            }
        }
        Act::BanDecide => {
            // Not the status: a proposal stays open when the program withdraws the submission.
            if sub.proposal.is_none() {
                return Err(conflict("No ban is proposed for this."));
            }
            if first(c, sub).await?.is_some_and(|d| d.decided_by == Some(viewer.id)) {
                return Err(took_part());
            }
        }
    }
    Ok(())
}

const SECOND: &str = "Only a lead or a final reviewer can do a second look.";

/// Who of the program could review this submission: each one's id and whether they are a lead or `final`. Never its
/// participant.
pub(super) async fn reviewers(c: &impl GenericClient, sub: &Sub) -> Res<Vec<(i64, bool)>> {
    let rows = c
        .query(
            "SELECT m.user_id, m.role, m.markers FROM program_members m JOIN users u ON u.id = m.user_id
             WHERE m.program_id = $1 AND m.user_id <> $2 AND u.trust <> 'banned'",
            &[&sub.program_id, &sub.user_id],
        )
        .await?;
    let can = |r: &tokio_postgres::Row| (r.get(0), Can::of(r.get(1), &r.get::<_, Vec<String>>(2)));
    Ok(rows.iter().map(can).filter(|m| m.1.review).map(|m| (m.0, m.1.fin)).collect())
}

/// The one rule for who answers a second look or an appeal, so that neither is ever left with nobody: the members
/// nobody ranks closer than, lower being closer.
fn closest(members: &[(i64, bool)], viewer: i64, rank: impl Fn(i64, bool) -> u8) -> bool {
    let best = members.iter().map(|&(id, fin)| rank(id, fin)).min();
    members.iter().any(|&(id, fin)| id == viewer && Some(rank(id, fin)) == best)
}

/// A second look: a lead or `final` reviewer who did not decide first, else the one who did, else any reviewer.
fn second_rank(id: i64, fin: bool, decider: Option<i64>) -> u8 {
    match (Some(id) == decider, fin) {
        (false, true) => 0,
        (true, _) => 1,
        (false, false) => 2,
    }
}

/// An appeal: somebody who took no part in the round, else who confirmed, else who decided, else anybody.
fn appeal_rank(id: i64, took_part: &[i64], decider: Option<i64>, confirmer: Option<i64>) -> u8 {
    match id {
        _ if !took_part.contains(&id) => 0,
        _ if Some(id) == confirmer => 1,
        _ if Some(id) == decider => 2,
        _ => 3,
    }
}

async fn may_second(c: &impl GenericClient, sub: &Sub, viewer: i64, decider: Option<i64>) -> Res<bool> {
    Ok(closest(&reviewers(c, sub).await?, viewer, |id, fin| second_rank(id, fin, decider)))
}

async fn may_appeal(c: &impl GenericClient, sub: &Sub, viewer: i64) -> Res<bool> {
    let rows = c
        .query(
            "SELECT decided_by, confirmed_by, state FROM submission_decisions WHERE submission_id = $1 AND round = $2 ORDER BY id",
            &[&sub.id, &sub.round],
        )
        .await?;
    let part: Vec<i64> = rows.iter().flat_map(|r| [r.get::<_, Option<i64>>(0), r.get(1)]).flatten().collect();
    let appealed = rows.iter().rfind(|r| r.get::<_, &str>(2) == "final");
    let (decider, confirmer) = appealed.map_or((None, None), |r| (r.get(0), r.get(1)));
    Ok(closest(&reviewers(c, sub).await?, viewer, |id, _| appeal_rank(id, &part, decider, confirmer)))
}

/// The first opinion that waits for a second look.
async fn first(c: &impl GenericClient, sub: &Sub) -> Res<Option<Decision>> {
    Decision::latest(c, sub.id, sub.round, &["held"]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_can_always_answer_and_the_least_involved_first() {
        let who = |members: &[(i64, bool)], rank: &dyn Fn(i64, bool) -> u8| {
            members.iter().map(|m| m.0).filter(|id| closest(members, *id, rank)).collect::<Vec<_>>()
        };
        // 1 decided first, 2 confirmed or is `final`, 3 is a plain reviewer.
        let second = |id, fin| second_rank(id, fin, Some(1));
        assert_eq!(who(&[(1, true), (2, true), (3, false)], &second), [2]);
        assert_eq!(who(&[(1, false), (3, false)], &second), [1]);
        assert_eq!(who(&[(3, false), (4, false)], &second), [3, 4]);
        let appeal = |id, _| appeal_rank(id, &[1, 2], Some(1), Some(2));
        assert_eq!(who(&[(1, true), (2, true), (3, false), (4, true)], &appeal), [3, 4]);
        assert_eq!(who(&[(1, true), (2, true)], &appeal), [2]);
        assert_eq!(who(&[(1, true)], &appeal), [1]);
        assert_eq!(who(&[], &appeal), [] as [i64; 0]);
    }
}
