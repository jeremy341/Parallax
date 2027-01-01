<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Button, ErrorState, IconButton, InfoButton, Skeleton, Tabs, toast } from '$lib/ui';
  import { recordingEdit, recordingEdits, recordingEraseCut, recordingFrame, recordingOpen, recordingReviewFrame } from '$lib/ipc';
  import { proof } from '$lib/stores/proof.svelte';
  import { recorder } from '$lib/stores/recorder.svelte';
  import AreaLayer from './AreaLayer.svelte';
  import TimeLapse from '$lib/extras/TimeLapse.svelte';
  import { daemon } from '$lib/stores/daemon.svelte';
  import EditPanel from './EditPanel.svelte';
  import ReviewFacts from './ReviewFacts.svelte';
  import Strip from './Strip.svelte';
  import type { Area, Change, Edited, Playback, TimeRange } from './types';
  import { LEFT_OUT_WORDS, nearest, ownBlocks, pictureEvery, pictureRange, reviewBlocks, skippedBlocks, stopwatch, surfaceName, timeOfDay } from './words';

  /** One recording by its source time. Two views: the user's own, where they cut and cover, and the one a reviewer would
   *  get. The second is drawn from `edited.review` and `recordingReviewFrame` alone, so it cannot show more than that.
   *  With `limit` it shows only that part, for a proof request, which has a preview of its own. */
  let { id, onclose, limit, onedited }: { id: string; onclose: () => void; limit?: TimeRange; onedited?: () => void } = $props();

  type View = 'own' | 'review';
  const PER_SECOND = 6;

  let play = $state.raw<Playback | null>(null);
  let edited = $state.raw<Edited | null>(null);
  let error = $state<string | null>(null);
  let editError = $state<string | null>(null);
  let view = $state<View>('own');
  let at = $state(0);
  let playing = $state(false);
  let picture = $state<{ url: string; width: number; height: number } | null>(null);
  let broken = $state<string | null>(null);
  let picked = $state<[number, number] | null>(null);
  let area = $state<Area | null>(null);
  let busy = $state(false);
  let card: HTMLElement | undefined = $state();
  let panel: EditPanel | undefined = $state();
  let latest = 0;
  let runs = 0;
  let gone = false;

  const base = $derived(play?.recording.started_at ?? 0);
  const review = $derived(edited?.review ?? null);
  const isReview = $derived(view === 'review');
  const touches = (r: TimeRange) => !limit || (r.start_ms < limit.end_ms && r.end_ms > limit.start_ms);
  const frames = $derived(play?.frames.filter((f) => touches({ start_ms: base + f.t_ms, end_ms: base + f.t_ms + 1 })) ?? []);
  const times = $derived(isReview ? (review?.pictures.map((p) => p.at_ms) ?? []) : frames.map((f) => base + f.t_ms));
  const now = $derived(times[at] ?? base);
  const span = $derived(limit ?? review?.span ?? { start_ms: base, end_ms: base + (play?.recording.length_ms ?? 1) });
  const all = $derived(!play ? [] : isReview && review ? reviewBlocks(review) : ownBlocks(play.stretches, base, review?.cuts ?? []));
  const within = (r: TimeRange) => (limit ? { start_ms: Math.max(r.start_ms, limit.start_ms), end_ms: Math.min(r.end_ms, limit.end_ms) } : r);
  const blocks = $derived(all.filter((b) => touches(b.range)).map((b) => ({ ...b, range: within(b.range) })));
  /** The edits that lie in the part on show. */
  const listed = $derived(edited && { ...edited, cuts: edited.cuts.filter((c) => touches(c.range)), masks: edited.masks.filter((m) => touches(m.range)) });
  const skipped = $derived(at > 0 ? skippedBlocks(blocks, times[at - 1], now) : []);
  const leftOut = $derived(isReview ? undefined : edited?.left_out.find((l) => l.n === frames[at]?.n)?.why);
  const masks = $derived((edited?.masks ?? []).filter((m) => now >= m.range.start_ms && now < m.range.end_ms));
  const selection = $derived(picked && !isReview && times.length ? pictureRange(times, picked[0], picked[1]) : null);
  const left = $derived(edited ? edited.review.covered_ms : (play?.recording.captured_ms ?? 0));
  const captured = $derived(edited ? edited.captured_ms : left);

  function clear() {
    latest++;
    if (picture) URL.revokeObjectURL(picture.url);
    picture = broken = null;
  }

  async function show(i: number) {
    at = i;
    const mine = ++latest;
    const load = isReview ? () => recordingReviewFrame(id, times[i]) : () => recordingFrame(id, frames[i].n);
    let next: typeof picture = null;
    let problem: string | null = null;
    let url: string | null = null;
    try {
      url = URL.createObjectURL(await load());
      const image = new Image();
      image.src = url;
      await image.decode();
      next = { url, width: image.naturalWidth, height: image.naturalHeight };
    } catch (e) {
      problem = e instanceof Error && !(e instanceof DOMException) ? e.message : 'This picture cannot be shown.';
    }
    if (gone || mine !== latest) next = null;
    if (url && !next) URL.revokeObjectURL(url);
    if (gone || mine !== latest) return;
    if (picture) URL.revokeObjectURL(picture.url);
    picture = next;
    broken = problem;
  }

  function go(at_ms: number) {
    playing = false;
    if (times.length) void show(nearest(times, at_ms));
  }

  async function toggle() {
    if (playing) {
      playing = false;
      return;
    }
    playing = true;
    area = null;
    const run = ++runs;
    if (at === times.length - 1) await show(0);
    while (playing && run === runs && !gone && at < times.length - 1) {
      const next = performance.now() + 1000 / PER_SECOND;
      await show(at + 1);
      await new Promise((done) => setTimeout(done, Math.max(0, next - performance.now())));
    }
    if (run === runs) playing = false;
  }

  /** Nothing of the one view may be on the screen under the name of the other. */
  async function changeView(next: View) {
    const before = now;
    playing = false;
    area = null;
    clear();
    view = next;
    at = 0;
    await tick();
    go(before);
  }

  /** Opens it at the closest picture to `moment`. After pictures were deleted the same number is another moment. */
  async function load(moment = 0) {
    error = null;
    try {
      play = await recordingOpen(id);
    } catch (e) {
      error = e instanceof Error ? e.message : 'The app could not open this recording.';
      return;
    }
    await loadEdits();
    await tick();
    if (times.length) await show(nearest(times, moment));
  }

  async function loadEdits() {
    try {
      edited = await recordingEdits(id);
      editError = null;
    } catch (e) {
      edited = null;
      editError = e instanceof Error ? e.message : 'The app could not read the cuts of this recording.';
    }
  }

  async function run(failed: string, action: () => Promise<Edited>): Promise<boolean> {
    busy = true;
    try {
      edited = await action();
      onedited?.();
      void proof.edited();
      return true;
    } catch (e) {
      toast.error(failed, e instanceof Error ? e.message : undefined);
      return false;
    } finally {
      busy = false;
    }
  }

  const change = (c: Change) => run('Could not change that', () => recordingEdit(id, c));

  async function erase(): Promise<boolean> {
    const before = now;
    playing = false;
    clear();
    const done = await run('Could not delete the pictures', () => recordingEraseCut(id));
    picked = null;
    await load(before);
    if (done) toast.ok('Cut pictures deleted');
    return done;
  }

  onMount(() => {
    void load();
    card?.focus();
    card?.scrollIntoView({ block: 'nearest' });
    return () => {
      gone = true;
      if (picture) URL.revokeObjectURL(picture.url);
    };
  });
</script>

<section class="box" aria-labelledby="play-h" tabindex="-1" bind:this={card}>
  <div class="head">
    <h2 id="play-h">{isReview ? 'As a reviewer would see it' : play ? surfaceName(play.recording.surface) : 'Playback'}</h2>
    <IconButton icon="close" label="Close playback" onclick={onclose} />
  </div>

  {#if error}
    <ErrorState compact message={error} onretry={() => load()} />
  {:else if !play || (!edited && !editError)}
    <div aria-busy="true"><Skeleton height="320px" /></div>
  {:else}
    <div class="top">
      {#if edited && !limit}
        <Tabs
          variant="segmented"
          label="Whose view"
          idPrefix="play"
          value={view}
          items={[
            { id: 'own', label: 'Your recording' },
            { id: 'review', label: 'Reviewer preview' }
          ]}
          onchange={changeView}
        />
      {/if}
      {#if limit}
        <p class="left">Only the minutes asked for are shown. Cuts and covered areas stay on this recording.</p>
      {:else}
        <p class="left">
          <span role="status"><b class="num">{stopwatch(left)}</b> covered{isReview || left === captured ? '' : ` of ${stopwatch(captured)} captured`}</span>
          <InfoButton label="About covered time">
            <p>Time that two pictures taken in a row show, less what you cut. Covering an area takes no time away.</p>
            <p>This is not counted time. Nothing here changes what the tracker counts.</p>
          </InfoButton>
        </p>
      {/if}
    </div>

    <div class="panel" id="play-panel" role={edited && !limit ? 'tabpanel' : undefined} aria-labelledby={edited && !limit ? `play-tab-${view}` : undefined}>
      {#if !times.length}
        <p class="none">{isReview ? 'Nothing is left that a reviewer could see.' : 'There are no pictures in this recording.'}</p>
      {:else}
        <div class="screen">
          {#if broken}
            <p>{broken}</p>
          {:else if picture}
            <div class="picture" style:--ratio={picture.width / picture.height}>
              <img class:out={leftOut} src={picture.url} alt="{isReview ? 'Reviewer preview' : surfaceName(play.recording.surface)} at {timeOfDay(now)}" />
              {#if !isReview}
                <AreaLayer size={picture} {masks} bind:area onconfirm={() => panel?.cover()} />
              {/if}
            </div>
          {/if}
        </div>

        <Strip {blocks} {span} at={now} picked={selection} label="Timeline from {timeOfDay(span.start_ms)} to {timeOfDay(span.end_ms)}{limit ? '' : `: ${stopwatch(left)} covered${captured === left ? '' : `, ${stopwatch(captured - left)} cut`}`}" />

        <div class="controls">
          <Button size="sm" icon={playing ? 'pause' : 'play'} onclick={toggle}>{playing ? 'Pause' : 'Play'}</Button>
          <input
            type="range"
            min="0"
            max={times.length - 1}
            value={at}
            aria-label="Picture"
            aria-valuetext="{at + 1} of {times.length}, {timeOfDay(now)}"
            oninput={(e) => {
              playing = false;
              void show(e.currentTarget.valueAsNumber);
            }}
          />
          <span class="num now">{timeOfDay(now)}</span>
        </div>
        <p class="note">
          {#if leftOut}
            {LEFT_OUT_WORDS[leftOut]}.
          {:else if skipped.length}
            Just before this picture: {skipped.map((b) => `${b.words.toLowerCase()} for ${stopwatch(b.range.end_ms - b.range.start_ms)}`).join(', ')}.
          {:else}
            Picture {at + 1} of {times.length}. {recorder.status ? `There is one ${pictureEvery(recorder.status.interval_ms)}, and ${PER_SECOND} of them play in a second.` : ''}
          {/if}
        </p>
      {/if}

      {#if editError}
        <ErrorState compact message={editError} onretry={loadEdits} />
      {:else if edited && isReview}
        <ReviewFacts {edited} />
      {:else if listed && times.length}
        <EditPanel bind:this={panel} edited={listed} part={limit !== undefined} {times} {at} bind:picked bind:area size={picture} {busy} onchange={change} onerase={erase} onshow={go} />
      {/if}
      {#if edited && !limit && daemon.info?.os === 'windows'}
        <TimeLapse {id} coveredMs={edited.review.covered_ms} edits={edited} />
      {/if}
    </div>
  {/if}
</section>

<style>
  .box,
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .box:focus {
    outline: none;
  }
  .head,
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-3);
  }
  .head {
    flex-wrap: nowrap;
  }
  h2 {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-card);
  }
  .left {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    font-size: 13px;
    color: var(--muted);
  }
  .left b {
    font-weight: 600;
    color: var(--ink);
  }
  .screen {
    container-type: size;
    display: grid;
    place-items: center;
    height: min(56vh, 480px);
    border-radius: var(--r-control);
    overflow: hidden;
    background: var(--track);
    color: var(--ink);
  }
  /* Exactly as large as the picture in it, so that an area drawn on it is where it seems to be. */
  .picture {
    position: relative;
    width: min(100cqw, 100cqh * var(--ratio));
    aspect-ratio: var(--ratio);
  }
  img {
    width: 100%;
    height: 100%;
  }
  .out {
    opacity: 0.35;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: var(--s-3);
  }
  input {
    flex: 1;
    min-width: 0;
  }
  .now {
    font-size: 13px;
  }
  .note,
  .none {
    font-size: 13px;
    color: var(--muted);
  }
</style>
