<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, ErrorState, IconButton, Skeleton } from '$lib/ui';
  import { recordingFrame, recordingOpen } from '$lib/ipc';
  import { recorder } from '$lib/stores/recorder.svelte';
  import type { Playback, Stretch } from './types';
  import { coverWords, gaps, gapsBetween, pictureEvery, stopwatch, surfaceName } from './words';

  /** Plays the pictures of one recording back quickly, with every gap named. */
  let { id, onclose }: { id: string; onclose: () => void } = $props();

  const PER_SECOND = 6;

  let play = $state.raw<Playback | null>(null);
  let error = $state<string | null>(null);
  let at = $state(0);
  let playing = $state(false);
  let picture = $state<string | null>(null);
  let broken = $state<string | null>(null);
  let card: HTMLElement | undefined = $state();
  let latest = 0;
  let runs = 0;
  let gone = false;

  const frames = $derived(play?.frames ?? []);
  const frame = $derived(frames[at]);
  const length = $derived(play?.recording.length_ms || 1);
  const missing = $derived(play ? gaps(play.stretches) : []);
  const skipped = $derived(play && at > 0 ? gapsBetween(play.stretches, frames[at - 1].t_ms, frame.t_ms) : []);

  function clock(t: number): string {
    const start = play?.recording.started_at;
    return start == null ? stopwatch(t) : new Date(start + t).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  }

  async function show(i: number) {
    at = i;
    const mine = ++latest;
    let url: string | null = null;
    let problem: string | null = null;
    try {
      const blob = await recordingFrame(id, frames[i].n);
      url = URL.createObjectURL(blob);
      const image = new Image();
      image.src = url;
      await image.decode();
    } catch (e) {
      if (url) URL.revokeObjectURL(url);
      url = null;
      problem = e instanceof Error && !(e instanceof DOMException) ? e.message : 'This picture cannot be shown.';
    }
    if (gone || mine !== latest) {
      if (url) URL.revokeObjectURL(url);
      return;
    }
    if (picture) URL.revokeObjectURL(picture);
    picture = url;
    broken = problem;
  }

  async function toggle() {
    if (playing) {
      playing = false;
      return;
    }
    playing = true;
    const run = ++runs;
    if (at === frames.length - 1) await show(0);
    while (playing && run === runs && !gone && at < frames.length - 1) {
      const next = performance.now() + 1000 / PER_SECOND;
      await show(at + 1);
      await new Promise((done) => setTimeout(done, Math.max(0, next - performance.now())));
    }
    if (run === runs) playing = false;
  }

  async function load() {
    error = null;
    try {
      play = await recordingOpen(id);
      if (play.frames.length) await show(0);
    } catch (e) {
      error = e instanceof Error ? e.message : 'The app could not open this recording.';
    }
  }

  onMount(() => {
    void load();
    card?.focus();
    card?.scrollIntoView({ block: 'nearest' });
    return () => {
      gone = true;
      if (picture) URL.revokeObjectURL(picture);
    };
  });

  const span = (s: Stretch) => `${clock(s.from_ms)} to ${clock(s.to_ms)} (${stopwatch(s.to_ms - s.from_ms)}): ${coverWords(s.cover)}`;
</script>

<section class="box" aria-labelledby="play-h" tabindex="-1" bind:this={card}>
  <div class="head">
    <h2 id="play-h">{play ? surfaceName(play.recording.surface) : 'Playback'}</h2>
    <IconButton icon="close" label="Close playback" onclick={onclose} />
  </div>

  {#if error}
    <ErrorState compact message={error} onretry={load} />
  {:else if !play || !frame}
    <div aria-busy="true"><Skeleton height="320px" /></div>
  {:else}
    <div class="screen">
      {#if broken}
        <p>{broken}</p>
      {:else if picture}
        <img src={picture} alt="{surfaceName(play.recording.surface)} at {clock(frame.t_ms)}" />
      {/if}
    </div>

    <div class="strip" role="img" aria-label="What was captured: {stopwatch(play.recording.captured_ms)} of {stopwatch(length)}, {missing.length} {missing.length === 1 ? 'gap' : 'gaps'}">
      {#each play.stretches as s (s.from_ms)}
        <span class={s.cover === 'captured' ? 'yes' : 'no'} style:left="{(s.from_ms / length) * 100}%" style:width="{((s.to_ms - s.from_ms) / length) * 100}%" title={span(s)}></span>
      {/each}
      <i style:left="{(frame.t_ms / length) * 100}%"></i>
    </div>

    <div class="controls">
      <Button size="sm" icon={playing ? 'pause' : 'play'} onclick={toggle}>{playing ? 'Pause' : 'Play'}</Button>
      <input
        type="range"
        min="0"
        max={frames.length - 1}
        value={at}
        aria-label="Picture"
        aria-valuetext="{at + 1} of {frames.length}, {clock(frame.t_ms)}"
        oninput={(e) => {
          playing = false;
          void show(e.currentTarget.valueAsNumber);
        }}
      />
      <span class="num now">{clock(frame.t_ms)}</span>
    </div>
    <p class="note">
      {#if skipped.length}
        Just before this picture: {skipped.map((s) => `${coverWords(s.cover).toLowerCase()} for ${stopwatch(s.to_ms - s.from_ms)}`).join(', ')}.
      {:else}
        Picture {at + 1} of {frames.length}. {recorder.status ? `There is one ${pictureEvery(recorder.status.interval_ms)}, and ${PER_SECOND} of them play in a second.` : ''}
      {/if}
    </p>

    {#if missing.length}
      <details>
        <summary>{missing.length} {missing.length === 1 ? 'gap' : 'gaps'} with nothing captured</summary>
        <ul class="num">
          {#each missing as s (s.from_ms)}<li>{span(s)}</li>{/each}
        </ul>
      </details>
    {/if}
  {/if}
</section>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .box:focus {
    outline: none;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }
  h2 {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-card);
    letter-spacing: -0.02em;
  }
  .screen {
    display: grid;
    place-items: center;
    height: min(56vh, 480px);
    border-radius: var(--r-control);
    overflow: hidden;
    background: var(--field);
    color: var(--field-ink);
  }
  img {
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: contain;
  }
  .strip {
    position: relative;
    height: 14px;
    border-radius: var(--r-bar);
    overflow: hidden;
    background: var(--well);
  }
  .strip span {
    position: absolute;
    inset-block: 0;
  }
  .yes {
    background: var(--cat-3);
  }
  .no {
    background: var(--hatch-fill);
  }
  .strip i {
    position: absolute;
    inset-block: 0;
    width: 3px;
    margin-left: -1px;
    background: var(--ink);
    outline: 1px solid var(--surface);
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
  details {
    font-size: 13px;
    color: var(--muted);
  }
  summary {
    color: var(--ink);
  }
  details ul {
    max-height: 180px;
    overflow-y: auto;
    margin: var(--s-2) 0 0;
    padding-left: var(--s-4);
  }
  @media (forced-colors: active) {
    .yes {
      background: CanvasText;
      forced-color-adjust: none;
    }
  }
</style>
