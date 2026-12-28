<script lang="ts">
  import { onMount } from 'svelte';
  import { proofPicture } from '$lib/ipc';
  import { Button } from '$lib/ui';
  import { timeOfDay } from '$lib/recording/words';

  /** The pictures as they would leave this computer: the same bytes, with cuts left out and areas painted over. */
  let { id, pictures }: { id: number; pictures: number[] } = $props();

  const PER_SECOND = 6;
  let at = $state(0);
  let url = $state<string | null>(null);
  let broken = $state<string | null>(null);
  let playing = $state(false);
  let latest = 0;
  let gone = false;

  async function show(i: number) {
    at = i;
    const mine = ++latest;
    let next: string | null = null;
    let problem: string | null = null;
    try {
      next = URL.createObjectURL(await proofPicture(id, pictures[i]));
      const image = new Image();
      image.src = next;
      await image.decode();
    } catch (e) {
      problem = e instanceof Error && !(e instanceof DOMException) ? e.message : 'This picture cannot be shown.';
    }
    if (gone || mine !== latest) {
      if (next) URL.revokeObjectURL(next);
      return;
    }
    if (url) URL.revokeObjectURL(url);
    url = problem ? null : next;
    broken = problem;
  }

  async function toggle() {
    if (playing) {
      playing = false;
      return;
    }
    playing = true;
    if (at === pictures.length - 1) await show(0);
    while (playing && !gone && at < pictures.length - 1) {
      const next = performance.now() + 1000 / PER_SECOND;
      await show(at + 1);
      await new Promise((done) => setTimeout(done, Math.max(0, next - performance.now())));
    }
    playing = false;
  }

  onMount(() => {
    void show(0);
    return () => {
      gone = true;
      playing = false;
      if (url) URL.revokeObjectURL(url);
    };
  });
</script>

<div class="screen">
  {#if broken}
    <p>{broken}</p>
  {:else if url}
    <img src={url} alt="Picture to send, taken at {timeOfDay(pictures[at])}" />
  {/if}
</div>
<div class="controls">
  <Button size="sm" icon={playing ? 'pause' : 'play'} onclick={toggle}>{playing ? 'Pause' : 'Play'}</Button>
  <input
    type="range"
    min="0"
    max={pictures.length - 1}
    value={at}
    aria-label="Picture to send"
    aria-valuetext="{at + 1} of {pictures.length}, {timeOfDay(pictures[at])}"
    oninput={(e) => {
      playing = false;
      void show(e.currentTarget.valueAsNumber);
    }}
  />
  <span class="num">{at + 1} of {pictures.length}, {timeOfDay(pictures[at])}</span>
</div>

<style>
  .screen {
    display: grid;
    place-items: center;
    height: min(44vh, 380px);
    border-radius: var(--r-control);
    overflow: hidden;
    background: var(--track);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    font-size: 13px;
  }
  input {
    flex: 1;
    min-width: 0;
  }
</style>
