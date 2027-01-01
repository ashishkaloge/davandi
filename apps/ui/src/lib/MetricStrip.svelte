<script lang="ts">
	let { list }: { list: { label: string; value: string; notes?: string[] }[] } = $props();
</script>

<dl class="grid grid-cols-2 gap-x-3 gap-y-2 @min-[31rem]:grid-cols-4">
	{#each list as stat (stat.label)}
		<div class="min-w-0">
			<dt class="text-sm text-ink-3">{stat.label}</dt>
			<dd class="font-semibold wrap-anywhere tabular-nums">{stat.value}</dd>
			{#if stat.notes?.[0]}<dd class="text-xs text-ink-3">{stat.notes[0]}</dd>{/if}
		</div>
	{/each}
</dl>
