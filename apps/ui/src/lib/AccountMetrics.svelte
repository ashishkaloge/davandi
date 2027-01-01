<script lang="ts">
	import { Notice } from '@davandi/ui/primitives';
	import MetricStrip from './MetricStrip.svelte';
	import { num } from './format.ts';
	import { posts } from './posts.svelte.ts';
	import { PLATFORMS } from './places.ts';
	import { figures, social, type Published, type Sample } from './social.ts';
	import { message } from './state.svelte.ts';

	let { entries, refresh, name, choose }: {
		entries: Published[];
		refresh: number;
		name: (post: Published) => string;
		choose: (account: string) => void;
	} = $props();

	let latest = $state.raw<Record<number, Sample>>({});
	let error = $state('');
	$effect(() => {
		void refresh;
		void posts.list;
		let current = true;
		social.latest().then((samples) => {
			if (current) { latest = samples; error = ''; }
		}).catch((e) => { if (current) error = message(e); });
		return () => { current = false; };
	});
	const rows = $derived.by(() => {
		const groups = new Map<string, Published[]>();
		for (const post of entries) {
			const group = groups.get(post.account);
			if (group) group.push(post);
			else groups.set(post.account, [post]);
		}
		return Array.from(groups.values(), (items) => {
			const post = items[0]!;
			const samples = items.map((p) => latest[p.id]).filter((s) => s !== undefined);
			return { post, checked: samples.length, total: items.length, stats: figures(post.platform, samples) };
		});
	});
</script>

{#if error}<Notice>{error}</Notice>{/if}
{#each rows as row (row.post.account)}
	{const place = $derived(PLATFORMS[row.post.platform])}
	<div class="grid min-w-0 items-center gap-3 px-4 py-3 @min-[44rem]:grid-cols-[14rem_1fr]">
		<button type="button" class="flex min-w-0 items-center gap-2.5 text-left hover:text-accent" onclick={() => choose(row.post.account)}>
			<place.Icon class="filled size-5 shrink-0" role="img" aria-label={place.label} />
			<span class="min-w-0">
				<span class="block truncate font-medium">{name(row.post)}</span>
				<span class="block text-sm text-ink-3">{row.checked} of {row.total} {row.total === 1 ? 'post' : 'posts'} checked</span>
			</span>
		</button>
		{#if row.checked}
			<MetricStrip list={row.stats.map((s) => ({ label: s.label, value: s.value == null ? '—' : num(s.value) }))} />
		{:else}
			<p class="text-sm text-ink-2">Choose a post below to check its numbers.</p>
		{/if}
	</div>
{/each}
