/**
 * What the Recording page says. Everything here comes from docs/parallax-space (report section 8, phases W1 to W9,
 * activity-bookmarks.md, checked 15 December 2026). It states only what is planned and what exists today.
 * Nothing here is a promise of a date, a platform or a feature that the plan has not fixed.
 */

export interface PlanStep {
  /** Phase code in the plan */
  code: string;
  title: string;
  /** What this step is for, in plain words */
  what: string;
  /** What exists in the repository today for this step, as the plan records it */
  today: string;
}

/** The chain, in the order the report gives it (section 8), plus the pilot (W9). Every step is "planned". */
export const PLAN_STEPS: PlanStep[] = [
  {
    code: 'W1',
    title: 'Policy, consent and receipt',
    what: 'You agree to recording for one purpose, and you get a receipt of exactly what you agreed to.',
    today: 'No consent flow or recording contract exists. Interval and permission helpers are tested library code that nothing calls.'
  },
  {
    code: 'W2',
    title: 'Capture on your computer, local archive',
    what: 'Only surfaces you pick are captured, with a visible indicator and an immediate pause. The first recorder keeps everything local.',
    today: 'No capture code, recorder, encoder or archive exists.'
  },
  {
    code: 'W3',
    title: 'Activity signals and privacy controls',
    what: 'Bounded signals of work, without key contents. Missing input is shown as unknown, never as idle or as a verdict.',
    today: 'Foreground and input signals already exist for time tracking. Nothing connects them to recording.'
  },
  {
    code: 'W4',
    title: 'Accounting: coverage and time cuts',
    what: 'One ledger of counted time. Only time covered by what you approve can be submitted, and a cut removes that time from the claim.',
    today: 'The counted-time ledger exists. The cut maths is tested but used by no server, app or website code.'
  },
  {
    code: 'W5',
    title: 'Agent episode evidence',
    what: 'Content-free markers around decisions you make while an agent works, taken from event metadata. A marker is a pointer, not proof, and never changes counted time.',
    today: 'Local log readers exist. The marker function has no caller, and there is no bookmark engine.'
  },
  {
    code: 'W6',
    title: 'Preview, private cuts and independent review',
    what: 'You see what would be shared, cut what you want private and remove optional metadata. A reviewer sees exactly what you approved, nothing else.',
    today: 'A review console for tracked time exists. There is no preview, playback or recording packet.'
  },
  {
    code: 'W7 to W8',
    title: 'Program reconciliation, platforms and cost',
    what: 'Checks against Hackatime, installers for Windows, macOS and Linux, and a measured cost of the recorder.',
    today: 'Signed releases for all three systems exist. No device matrix, lifecycle receipt or cost measurement does.'
  },
  {
    code: 'W9',
    title: 'Independent pilot',
    what: 'One real participant and an independent reviewer try the whole workflow. Only then a wider group.',
    today: 'No pilot data, reviewer record or accepted recorded project exists.'
  }
];

export const CONTROLS: string[] = [
  'Whether anything is recorded at all. Personal analytics work without recording.',
  'Which surfaces are captured, with a visible indicator and an immediate pause.',
  'What is cut. You preview the result and the recalculated claim before anyone else sees it.',
  'Whether optional metadata stays in. Masking pixels or removing metadata does not change time by itself.'
];

export const NEVER: string[] = [
  'No AI model, vision model, AI SDK or inference service is used for any feature. Bookmarks are deterministic rules, not interpretation of footage.',
  'Recording is not a private analytics or monitoring feature. It only backs up time you submit for review.',
  'No always-on screen recording as a product feature. Nothing is recorded without your explicit consent.',
  'Counted time and agent runtime are never added together, and a marker never adds or removes time.'
];

/** Review markers, from docs/parallax-space/activity-bookmarks.md. Planned: no bookmark engine exists. */
export type MarkerShape = 'circle' | 'band' | 'triangle';

export interface MarkerKind {
  id: 'work' | 'gap' | 'unusual';
  name: string;
  /** Shape tells the kinds apart, not colour. */
  shape: MarkerShape;
  /** The same shape in words, for the legend and screen readers. */
  shapeWords: string;
  triggeredBy: string;
  means: string;
  /** What exists in the repository today for this marker. */
  today: string;
}

export const MARKER_KINDS: MarkerKind[] = [
  {
    id: 'work',
    name: 'Work moment',
    shape: 'circle',
    shapeWords: 'filled circle',
    triggeredBy: 'An attributed edit, test run, reply, or return to project work after an agent reply.',
    means: 'A place to inspect a decision or action. If the actor is unknown, it says unknown, not human. An agent reply on its own is context only.',
    today: 'Not implemented. A library function turns three existing event kinds into content-free candidates, and nothing calls it.'
  },
  {
    id: 'gap',
    name: 'Evidence gap',
    shape: 'band',
    shapeWords: 'hatched band across the timeline',
    triggeredBy: 'Missing input data, capture stopped, footage unavailable, or clock alignment uncertain.',
    means: 'Says which evidence is missing. Missing input is not inactivity. Missing recording is a separate coverage issue under the submission policy.',
    today: 'Not implemented. The library function does not produce this marker.'
  },
  {
    id: 'unusual',
    name: 'Unusual activity',
    shape: 'triangle',
    shapeWords: 'triangle',
    triggeredBy: 'A rule that detects a pattern, such as near-continuous input or overlapping device activity.',
    means: 'A low-priority note, not a suspicion score. Sustained mouse use and assistive input can produce ordinary examples.',
    today: 'Not implemented. The library function does not produce this marker, and no rule version exists.'
  }
];

/** Rules that apply to every marker kind. */
export const MARKER_RULES: string[] = [
  'A marker is a pointer to a moment or range in the recording. It is not proof of authorship, attention or fraud.',
  'A marker never adds or subtracts counted time, never changes a trust score and never becomes a public label.',
  'Markers come from versioned, deterministic rules over scoped events. No AI model, vision model or inference service is used, and the engine does not read screen text, footage or transcripts.',
  'Removed footage leaves no trace. A marker whose reason relies on it is dropped or clipped, and no label, link, thumbnail or export keeps removed content.',
  'Adjacent repeats are grouped. Reviewers can filter by marker type and inspect unmarked ranges too, and any decision is made from approved evidence.'
];

/** What exists for review markers today, as the repository records it (repo-evidence D3). */
export const MARKERS_TODAY =
  'Not implemented. A library function turns three existing event kinds into content-free candidates, with no caller. It does not make evidence-gap or unusual-activity markers. The review console’s flags are a separate list for tracked time and change no totals.';
