<script lang="ts">
  import { icons, type IconName } from './icons';

  type Props = {
    name: IconName;
    /** px */
    size?: number;
    /** Kept for compatibility. Lucide has one weight (2 px stroke); only 'bold' thickens it. */
    weight?: 'thin' | 'light' | 'regular' | 'bold' | 'fill';
    /** Give it a label only when the icon is the sole content; otherwise it is hidden from assistive tech. */
    label?: string;
  };

  let { name, size = 18, weight = 'regular', label }: Props = $props();
  const Glyph = $derived(icons[name]);
</script>

<Glyph
  {size}
  strokeWidth={weight === 'bold' ? 2.5 : weight === 'thin' || weight === 'light' ? 1.5 : 2}
  aria-hidden={label ? undefined : 'true'}
  aria-label={label}
  role={label ? 'img' : 'presentation'}
  focusable="false"
  style="flex: none; display: block;"
/>
