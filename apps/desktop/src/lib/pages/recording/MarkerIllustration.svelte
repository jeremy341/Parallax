<script lang="ts">
  import MarkerGlyph from './MarkerGlyph.svelte';
</script>

<!-- A static drawing with invented positions. It is not data and it does not respond to input. -->
<figure class="ill">
  <figcaption class="cap">
    <strong>Illustration, not real data.</strong>
    <span>One example range of approved footage. Times and positions are invented. Source time runs left to right.</span>
  </figcaption>

  <div
    class="track"
    role="img"
    aria-label="Example timeline, not real data. One range of approved footage with a work moment, then an evidence gap, then a second work moment and an unusual-activity note. Stretches with no marker are shown too."
  >
    <div class="lane">
      <div class="footage"></div>

      <div class="pt" style="--x: 18%">
        <MarkerGlyph shape="circle" />
        <span class="lbl">Work moment</span>
      </div>

      <div class="band" style="--x: 38%; --w: 14%">
        <span class="lbl">Evidence gap</span>
      </div>

      <div class="pt" style="--x: 66%">
        <MarkerGlyph shape="circle" />
        <span class="lbl">Work moment</span>
      </div>

      <div class="pt below unusual" style="--x: 86%">
        <MarkerGlyph shape="triangle" />
        <span class="lbl">Unusual activity</span>
      </div>
    </div>
  </div>

  <p class="foot">Stretches with no marker stay visible. A reviewer can inspect them as well as the marked ones.</p>
</figure>

<style>
  .ill {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .cap {
    font-size: 13px;
    color: var(--muted);
  }
  .cap strong {
    color: var(--ink);
    font-weight: 600;
  }
  .track {
    position: relative;
    height: 118px;
    border-radius: var(--r-card);
    background: var(--surface);
  }
  .lane {
    position: absolute;
    inset: 0 24px;
  }
  .footage {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    height: 26px;
    translate: 0 -50%;
    background: var(--raised);
    border-radius: var(--r-bar);
  }
  .pt {
    position: absolute;
    top: 50%;
    left: var(--x);
    translate: -50% -50%;
    display: flex;
    color: var(--ink);
  }
  .pt.unusual {
    color: var(--muted);
  }
  /* Evidence gap: hatched, the same grammar as agent time elsewhere in the app. */
  .band {
    position: absolute;
    top: 50%;
    left: var(--x);
    width: var(--w);
    height: 26px;
    translate: 0 -50%;
    border-radius: var(--r-bar);
    background: repeating-linear-gradient(135deg, var(--hatch) 0 2px, transparent 2px 7px), var(--faint);
  }
  .lbl {
    position: absolute;
    left: 50%;
    bottom: calc(100% + 8px);
    translate: -50% 0;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
  }
  .pt.below .lbl,
  .band .lbl {
    bottom: auto;
    top: calc(100% + 8px);
  }
  .foot {
    font-size: 13px;
    color: var(--muted);
  }
  @media (forced-colors: active) {
    .track,
    .footage,
    .band {
      outline: 1px solid CanvasText;
    }
  }
</style>
