<script lang="ts">
  type Props = {
    checked: boolean;
    /** Visible text, also the accessible name. */
    label: string;
    description?: string;
    disabled?: boolean;
    onchange?: (checked: boolean) => void;
  };

  let { checked = $bindable(), label, description, disabled = false, onchange }: Props = $props();
</script>

<label class="toggle" class:disabled>
  <span class="text">
    <span class="l">{label}</span>
    {#if description}<span class="d">{description}</span>{/if}
  </span>
  <input
    type="checkbox"
    role="switch"
    bind:checked
    {disabled}
    onchange={(e) => onchange?.(e.currentTarget.checked)}
  />
  <span class="track" aria-hidden="true"><span class="thumb"></span></span>
</label>

<style>
  .toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    position: relative;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .l {
    font-size: var(--text-md);
    font-weight: 500;
  }
  .d {
    font-size: var(--text-sm);
    color: var(--muted);
  }
  input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    width: 100%;
    height: 100%;
    cursor: default;
  }
  .track {
    flex: none;
    width: 40px;
    height: 22px;
    border-radius: var(--r-toggle, 999px);
    background: var(--neutral);
    position: relative;
    transition:
      background-color var(--m-in) var(--ease),
      scale var(--m-out) var(--ease);
  }
  @media (prefers-reduced-motion: no-preference) {
    .toggle:active:not(.disabled) .track {
      scale: 0.93;
      transition-duration: var(--m-press);
    }
  }
  .thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: var(--r-knob, 50%);
    background: #ffffff;
    transition: transform var(--m-in) var(--ease);
  }
  input:checked + .track {
    background: var(--accent);
  }
  input:checked + .track .thumb {
    transform: translateX(18px);
  }
  input:focus-visible + .track {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .disabled {
    opacity: 0.45;
  }
  @media (forced-colors: active) {
    .track {
      border: 1px solid ButtonText;
    }
    input:checked + .track {
      background: Highlight;
    }
    input:checked + .track .thumb {
      background: HighlightText;
    }
  }
</style>
