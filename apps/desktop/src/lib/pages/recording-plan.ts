/**
 * What the Recording page says: how the recorder behaves today, and the plan for using recordings as evidence (phases
 * W1 to W9, activity bookmarks), checked 23 December 2026.
 * It states only what is planned and what exists today.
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

/** The chain, in the order the report gives it (section 8), plus the pilot (W9). Only part of W2 is built. */
export const PLAN_STEPS: PlanStep[] = [
  {
    code: 'W1',
    title: 'Policy, consent and receipt',
    what: 'You agree to recording for one purpose, and you get a receipt of exactly what you agreed to.',
    today: 'No consent flow exists. A draft contract for submissions and helpers for intervals and permissions are tested library code that nothing calls.'
  },
  {
    code: 'W2',
    title: 'Capture on your computer, local archive',
    what: 'Only surfaces you pick are captured, with a visible indicator and an immediate pause. The first recorder keeps everything local.',
    today: 'Partly built. A replay buffer holds the last minutes of one screen or window, encrypted, and keeps clips and project sessions on this computer. It works on Windows. It is written for Linux on X11 and not yet tested there. It is written for macOS, never run, and cannot be turned on. Not on Wayland. There is no smooth video.'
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
    today: 'The counted-time ledger exists. The app works out how much covered time a cut leaves in a recording. No claim is made from it, and no server or website code uses it.'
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
    today: 'A review console for tracked time exists. In the app you can cut time, cover areas of the picture and preview what a reviewer would get. There is no packet for a submission. Pictures can be sent only to answer a check.'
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

/** How the recorder behaves. Every line is true of the code in src-tauri/src/recorder. */
export const CONTROLS: string[] = [
  'Nothing is captured until you pick a screen or a window and press Start. The choice is not remembered.',
  'Pause takes effect at once: here, in the small window that stays on top, and in the tray menu. Turn off takes one last picture first, so the end is on the footage too. Pause first if you want none.',
  'Apps you exclude are never captured. While one is open on the captured screen, no picture is taken.',
  'After a restart or a crash capture stays off until you turn it on. Closing Parallax deletes what you have not saved.',
  'You can play back and delete everything kept here, cut time out of it and cover parts of the picture. Time that was not captured is shown as a gap.'
];

export const NEVER: string[] = [
  'Nothing is uploaded by itself. The pictures stay on this computer, encrypted for your account. They leave it only if you turn on picture checks and send them yourself.',
  'No sound, no camera, no keys, and no AI model looks at the pictures.',
  'Recording and saved clips do not change counted time, and tracking never turns capture on or off.',
  'It is not smooth video. Anything that shows only between two pictures can be missed.'
];

/** Review markers from the recording plan. Planned: no bookmark engine exists. */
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
