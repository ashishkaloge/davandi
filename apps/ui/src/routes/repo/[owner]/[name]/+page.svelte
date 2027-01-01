<script lang="ts">
	import { page } from '$app/state';
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Notice, Section } from '@davandi/ui/primitives';
	import ActivityList from '#lib/ActivityList.svelte';
	import Beats from '#lib/Beats.svelte';
	import Figures from '#lib/Figures.svelte';
	import { githubFigures } from '#lib/figures.ts';
	import Loader from '#lib/Loader.svelte';
	import Sources from '#lib/Sources.svelte';
	import { api } from '#lib/api.ts';
	import { countBars, step, trafficBars } from '#lib/bars.ts';
	import { plural } from '#lib/format.ts';
	import { app } from '#lib/state.svelte.ts';

	const name = $derived(`${page.params.owner}/${page.params.name}`);
</script>

<Loader id={`${name}?${app.weeks}`} load={() => api.repo(name, app.weeks)}>
	{#snippet children(r)}
		{#if r.problems.length}
			<Notice>
				<p>Some numbers for this repo couldn't be read:</p>
				<ul class="mt-1 space-y-1">
					{#each r.problems as p (p.part)}<li><strong class="font-semibold">{p.part}</strong>: {p.message}</li>{/each}
				</ul>
			</Notice>
		{/if}
		<div class="space-y-9 pt-4">
			<div class="flex flex-wrap items-start justify-between gap-x-8 gap-y-4">
				<div class="min-w-0 flex-1 basis-72">
					<p class="max-w-[34ch] text-news font-medium tracking-[-0.012em] text-balance">{r.summary}</p>
					{#if r.repo.description}<p class="mt-2.5 text-ink-2">{r.repo.description}</p>{/if}
				</div>
				<Button href={`https://github.com/${r.repo.name}`} target="_blank" rel="noreferrer">
					Open on GitHub <ExternalIcon aria-hidden="true" />
				</Button>
			</div>
			<Figures list={githubFigures(r)} />
			<Beats title={`Views per ${step(r.weeks)}`} bars={trafficBars(r, 'views')} unit="views" legend tall empty="No views recorded yet." />
		</div>
		<div class="grid gap-x-10 gap-y-10 md:grid-cols-3">
			<Beats title={`Clones per ${step(r.weeks)}`} bars={trafficBars(r, 'clones')} unit="clones" empty="No clones recorded yet." />
			<Beats title="Commits per week" bars={countBars(r.commits_per_week)} unit="commits" empty="No commits yet." />
			<Beats title="Stars in all" bars={countBars(r.stars_by_week)} unit="stars" empty="No stars yet." />
		</div>
		<div class="grid items-start gap-x-12 gap-y-10 lg:grid-cols-2">
			<div class="space-y-5">
				<Sources list={r.visitor_sources_last_14_days} />
				<p class="text-ink-2">
					{#if r.repo.visitors_14d !== null && r.repo.cloners_14d !== null}
						{plural(r.repo.visitors_14d, 'different visitor')} and {plural(r.repo.cloners_14d, 'different cloner')} in the last 14 days.
					{/if}
					{plural(r.open_issues, 'open issue')}.
				</p>
			</div>
			<Section title="Recent activity"><ActivityList list={r.recent_activity} /></Section>
		</div>
	{/snippet}
</Loader>
