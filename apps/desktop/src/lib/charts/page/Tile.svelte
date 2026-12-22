<script lang="ts">
	import { Card, Stat } from '$lib/ui';

	interface Props {
		label: string;
		value: string;
		note?: string;
		/** counted = accent, agent = hatched neutral. Colour is never the only carrier: the label says it too. */
		tone?: 'neutral' | 'counted' | 'agent' | 'you';
		missing?: boolean;
	}
	let { label, value, note, tone = 'neutral', missing = false }: Props = $props();
</script>

<Card padding="sm">
	<Stat {label} {value} {note} {tone} {missing} />
</Card>
