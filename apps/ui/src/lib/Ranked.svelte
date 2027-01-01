<script lang="ts">
	import { Section } from '@davandi/ui/primitives';
	import { num } from './format';

	/** Names with a number each, the longest bar first. */
	let {
		title,
		note,
		list,
		empty
	}: { title: string; note: string; list: { id: string; name: string; value: number; href?: string }[]; empty: string } = $props();
	const top = $derived(Math.max(1, ...list.map((r) => r.value)));
</script>

<Section {title} {note}>
	<ul class="space-y-1">
		{#each list as r (r.id)}
			<li class="relative flex h-8.5 items-center justify-between gap-3 px-3">
				<span class="absolute inset-y-0 left-0 rounded-control bg-fill" style:width="{Math.max(2, (r.value / top) * 100)}%"></span>
				{#if r.href}
					<a class="relative min-w-0 truncate underline-offset-3 hover:underline" href={r.href} target="_blank" rel="noreferrer" title={r.name}>{r.name}</a>
				{:else}
					<span class="relative min-w-0 truncate" title={r.id}>{r.name}</span>
				{/if}
				<span class="relative font-medium tabular-nums">{num(r.value)}</span>
			</li>
		{:else}
			<li class="text-ink-2">{empty}</li>
		{/each}
	</ul>
</Section>
