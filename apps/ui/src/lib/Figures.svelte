<script lang="ts" module>
	export interface Figure {
		label: string;
		value: string;
		notes: string[];
	}
</script>

<script lang="ts">
	/** The first one leads. `compact` puts it above the rest, for half a page. */
	let { list, compact = false }: { list: Figure[]; compact?: boolean } = $props();
</script>

<!-- Each number sits in a line of the largest size, so that all four share one baseline. -->
{#snippet figure({ label, value, notes }: Figure, lead: boolean)}
	<div class={['flex min-w-0 flex-col', lead && (compact ? 'col-span-3' : 'max-sm:col-span-3')]}>
		<dt class="order-2 mt-3 font-medium">{label}</dt>
		<dd class={['order-1 whitespace-nowrap', lead ? 'text-lead' : !compact && 'sm:text-lead']}>
			<span class={['font-medium', value === 'No data' ? 'text-xl text-ink-2' : !lead ? 'text-figure tracking-[-0.015em]' : 'tracking-[-0.03em]']}>{value}</span>
		</dd>
		<dd class={['order-3 mt-0.5 text-sm text-ink-2', lead && 'flex flex-wrap gap-x-4']}>
			{#each notes as note (note)}<span class="block">{note}</span>{/each}
		</dd>
	</div>
{/snippet}

<dl class={['grid grid-cols-3 gap-x-5 gap-y-8', !compact && 'sm:grid-cols-[minmax(0,1.9fr)_repeat(3,minmax(0,1fr))] sm:gap-x-8']}>
	{#each list as f, i (f.label)}{@render figure(f, i === 0)}{/each}
</dl>
