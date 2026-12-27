// What one of a participant's reviews says about where it stands. Pure, so it can be tested.

export interface ReviewState {
  status: string;
  /** false: the program was removed. Older servers leave this and the next one out. */
  connected?: boolean;
  appeal_until_ms?: number | null;
  appeal: { answered_ms: number | null } | null;
}

/** `label` is null when the status says it. `until` is set only while another look can still be asked for. */
export function reviewState(review: ReviewState, now = Date.now()) {
  // A held first opinion is not told to the participant: both read as in review.
  const undecided = review.status === "waiting" || review.status === "second_look";
  const closed = review.connected === false;
  const label = undecided && closed ? "Closed: you removed this program."
    : !closed && review.appeal && review.appeal.answered_ms === null ? "Appeal waiting"
    : undecided ? "In review" : null;
  const until = !closed && review.appeal_until_ms && review.appeal_until_ms > now ? review.appeal_until_ms : null;
  return { undecided, label, until };
}
