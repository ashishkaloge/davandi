<script lang="ts">
	import { onMount } from 'svelte';
	import CheckPlatform from '#lib/CheckPlatform.svelte';
	import { Notice, Segmented } from '@davandi/ui/primitives';
	import { num, planned } from '#lib/format.ts';
	import { PLATFORMS } from '#lib/places.ts';
	import { figures, social, type History, type Published } from '#lib/social.ts';
	import { message } from '#lib/state.svelte.ts';

	let { post, onupdate }: { post: Published; onupdate: () => void } = $props();
	let data = $state.raw<History>();
	let busy = $state(false);
	let error = $state('');
	let period = $state<keyof History>('latest');
	const selected = $derived(data?.[period]);
	const platform = $derived(PLATFORMS[post.platform].label);
	const counters = $derived(figures(post.platform, selected ? [selected] : []));

	async function read(refresh = false, confirmed = false) {
		if (busy) return;
		busy = true;
		error = '';
		try {
			data = await social.insights(post.id, refresh, confirmed);
			if (refresh) {
				period = 'latest';
				onupdate();
			}
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}

	// Read locally saved numbers only. Contact the platform when the owner asks.
	onMount(() => { void read(); });
</script>

<div class="space-y-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<h2 class="font-semibold">Post performance</h2>
		<CheckPlatform {post} {busy} checked={!!data?.latest} oncheck={(confirmed) => read(true, confirmed)} />
	</div>
	{#if error}<Notice>{error}</Notice>{/if}
	{#if data}
		<Segmented label="Reading" options={[{ value: 'latest', label: 'Latest' }, { value: 'day', label: '24 hours' }, { value: 'week', label: '7 days' }]} value={period} onchange={(key) => (period = key)} />
		{#if selected}
			<dl class="grid grid-cols-2 gap-x-4 gap-y-5 py-3 tabular-nums @min-[53rem]:grid-cols-4">
				{#each counters as f (f.label)}
					<div class="min-w-0">
						<dt class="text-sm text-ink-2">{f.label}</dt>
						<dd class="mt-1 text-xl font-semibold wrap-anywhere">{f.value == null ? '—' : num(f.value)}</dd>
					</div>
				{/each}
			</dl>
			<p class="text-sm text-ink-3" role="status">Checked {planned(selected.at)}{#if counters.some((f) => f.value == null)} · A dash means {platform} didn’t report that number.{/if}</p>
		{:else}
			<p class="text-ink-2">{period === 'latest' ? `Check this post on ${platform} to save its numbers here.` : 'No reading saved for this period.'}</p>
		{/if}
		<p class="text-sm text-ink-3">Davandi saves the first check between 24 and 48 hours after publishing, and the first between days 7 and 8.</p>
	{/if}
</div>
