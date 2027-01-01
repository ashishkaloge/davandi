<script lang="ts">
	import { Button, Input, Notice, Select } from '@davandi/ui/primitives';
	import { num, planned, plural } from '#lib/format.ts';
	import { ANALYTICS, PLATFORMS } from '#lib/places.ts';
	import { firstWords } from '#lib/posts.svelte.ts';
	import { social, type PerformanceMetric, type Published, type Reading } from '#lib/social.ts';
	import { message } from '#lib/state.svelte.ts';
	import { download } from './export.ts';

	let { platform, account, refresh, entries, name }: {
		platform: string;
		account: string;
		refresh: number;
		entries: Published[];
		name: (post: Published) => string;
	} = $props();
	let from = $state('');
	let to = $state('');
	let metric = $state<PerformanceMetric>('likes');
	let reading = $state<Reading>('latest');
	const metrics: { value: PerformanceMetric; label: string }[] = [
		{ value: 'likes', label: 'Likes / reactions' }, { value: 'replies', label: 'Replies / comments' },
		{ value: 'shares', label: 'Shares / reposts' }, { value: 'views', label: 'Views' },
		{ value: 'impressions', label: 'Impressions' }
	];
	const periods: { value: Reading; label: string }[] = [
		{ value: 'latest', label: 'Latest' }, { value: 'day', label: '24 hours' }, { value: 'week', label: '7 days' }
	];
	const invalid = $derived(!!(from && to && from > to));
	const byId = $derived(new Map(entries.map((post) => [post.id, post])));
	const versionIds = $derived(entries.map((post) => post.id).join(','));
	const lookup = $derived.by(() => {
		void refresh;
		void versionIds;
		if (invalid) return null;
		const query = new URLSearchParams({ metric, reading });
		for (const [key, value] of Object.entries({ platform, account, from, to })) {
			if (value) query.set(key, value);
		}
		return social.performance(query);
	});
</script>

<section class="mb-5 min-w-0 space-y-4 rounded-large bg-panel p-4" aria-label="Compare posts">
	<div>
		<h2 class="font-semibold">Top posts by account</h2>
		<p class="text-sm text-ink-2">Filter by publication date in UTC. Saved counts only. No platform checks.</p>
	</div>
	<div class="flex flex-wrap items-end gap-3 text-sm [&_select]:max-w-full">
		<div class="min-w-0 space-y-1"><span>From</span><Input type="date" label="Published from" bind:value={from} /></div>
		<div class="min-w-0 space-y-1"><span>To</span><Input type="date" label="Published through" bind:value={to} /></div>
		<div class="grid min-w-0 gap-1">
			<span>Metric</span>
			<div class="rounded-control bg-fill"><Select label="Metric" options={metrics} value={metric} onchange={(m) => metric = m} /></div>
		</div>
		<div class="grid min-w-0 gap-1">
			<span>Rank by</span>
			<div class="rounded-control bg-fill"><Select label="Rank by" options={periods} value={reading} onchange={(r) => reading = r} /></div>
		</div>
		{#if from || to}<Button variant="ghost" onclick={() => { from = ''; to = ''; }}>Clear dates</Button>{/if}
	</div>
	{#if !lookup}
		<Notice>Choose an end date on or after the start date.</Notice>
	{:else}
		{#await lookup}
			<p role="status">Reading saved counts…</p>
		{:then report}
			{#each report.accounts as group (group.platform + ':' + group.account)}
				{const place = $derived(PLATFORMS[group.platform])}
				{const sample = $derived(entries.find((v) => v.platform === group.platform && v.account === group.account))}
				<div class="min-w-0 space-y-2 border-t border-fill pt-3">
					<h3 class="flex items-center gap-2 font-medium">
						<place.Icon class="filled shrink-0" role="img" aria-label={place.label} />
						<span class="truncate">{sample ? name(sample) : place.label}</span>
					</h3>
					<p class="text-sm text-ink-2">
						{group.coverage[report.reading]} of {plural(group.published, 'post')} with the selected count ·
						{group.coverage.day} at 24 hours · {group.coverage.week} at 7 days · {group.coverage.paired} with both
					</p>
					{#if group.top_posts.length}
						<div class="grid grid-cols-4 items-center gap-x-2 gap-y-1 text-right text-sm tabular-nums @min-[34rem]:grid-cols-[minmax(0,1fr)_repeat(4,4.5rem)]">
							<span class="hidden text-left text-ink-3 @min-[34rem]:block">Post</span>
							{#each periods as period (period.value)}
								<span class={report.reading === period.value ? 'font-medium text-accent' : 'text-ink-3'}>{period.label}</span>
							{/each}
							<span class="text-ink-3">Change</span>
							{#each group.top_posts as row (row.version_id)}
								{const post = $derived(byId.get(row.version_id))}
								<div class="col-span-4 min-w-0 truncate pt-2 text-left @min-[34rem]:col-span-1 @min-[34rem]:pt-0">
									{#if post}
										<a class="hover:underline" href={`${ANALYTICS.href}?post=${row.version_id}`}>#{row.version_id} · {firstWords([post])}</a>
									{:else}
										#{row.version_id} · {planned(row.sent_at)}
									{/if}
								</div>
								{#each periods as period (period.value)}
									{const count = $derived(row[period.value])}
									<span class="wrap-anywhere" title={count ? planned(count.at) : undefined}>{count?.value == null ? '—' : num(count.value)}</span>
								{/each}
								<span class="wrap-anywhere">{row.change_day_to_week == null ? '—' : num(row.change_day_to_week)}</span>
							{/each}
						</div>
					{/if}
					<p class="text-sm text-ink-2">{group.recommendation}</p>
				</div>
			{:else}
				<p role="status">No posts match these publication dates and filters.</p>
			{/each}
			{#if report.accounts.length}
				<div class="flex flex-wrap items-center justify-between gap-3 text-sm">
					<p class="max-w-xl text-ink-3">Up to five posts per account. Change is the difference between the 7-day and 24-hour counts. A dash means unknown. CSV includes every matching post for this metric.</p>
					<Button onclick={() => download(report)}>Download CSV</Button>
				</div>
			{/if}
		{:catch error}
			<Notice>{message(error)}</Notice>
		{/await}
	{/if}
</section>
