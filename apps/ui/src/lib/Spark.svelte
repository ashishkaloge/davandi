<script lang="ts">
	/** Fourteen days as fourteen small beats. A day nobody recorded is a faint dot. */
	let { days }: { days: (number | null)[] } = $props();
	const top = $derived(Math.max(4, ...days.map((d) => d ?? 0)));
	const height = (d: number) => Math.max(2, (d / top) * 22);
</script>

<svg width={days.length * 6 - 2} height="22" aria-hidden="true">
	{#each days as d, i (i)}
		{#if d === null}
			<circle cx={i * 6 + 2} cy="21" r="1" fill="var(--ink-3)" opacity=".5" />
		{:else}
			<rect x={i * 6} y={22 - height(d)} width="4" height={height(d)} rx={Math.min(2, height(d) / 2)} fill="var(--fresh)" opacity={d ? 1 : 0.4} />
		{/if}
	{/each}
</svg>
