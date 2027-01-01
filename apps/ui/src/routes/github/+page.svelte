<script lang="ts">
	import { Button, Section } from '@davandi/ui/primitives';
	import ActivityList from '#lib/ActivityList.svelte';
	import Beats from '#lib/Beats.svelte';
	import ConnectGitHub from '#lib/ConnectGitHub.svelte';
	import Figures from '#lib/Figures.svelte';
	import { githubFigures } from '#lib/figures.ts';
	import GitHubConnection from '#lib/GitHubConnection.svelte';
	import Loader from '#lib/Loader.svelte';
	import Opening from '#lib/Opening.svelte';
	import RepoTable from '#lib/RepoTable.svelte';
	import Sources from '#lib/Sources.svelte';
	import { api } from '#lib/api.ts';
	import { step, trafficBars } from '#lib/bars.ts';
	import { GITHUB } from '#lib/places.ts';
	import { app } from '#lib/state.svelte.ts';

	const visible = <T extends { visible: boolean }>(list: T[]) => list.filter((r) => r.visible);
</script>

{#if app.github === 'on'}
	<Loader id={`github?${app.weeks}`} load={() => api.overview(app.weeks)}>
		{#snippet children(o)}
			<div class="space-y-9 pt-4">
				<p class="max-w-[34ch] text-news font-medium tracking-[-0.012em] text-balance">{o.summary}</p>
				<Figures list={githubFigures(o)} />
				<Beats
					title={`Views per ${step(o.weeks)}`}
					bars={trafficBars(o, 'views')}
					unit="views"
					legend
					tall
					empty="No views recorded yet. The first numbers arrive with the first update."
				/>
			</div>
			<Section title="Repos" note="this week">
				{#snippet action()}
					{#if visible(o.repos).length > 8}<Button variant="ghost" class="-mr-3" href="/repos">All {visible(o.repos).length}</Button>{/if}
				{/snippet}
				<RepoTable repos={visible(o.repos).slice(0, 8)} />
			</Section>
			<div class="grid items-start gap-x-12 gap-y-10 lg:grid-cols-2">
				<Sources list={o.visitor_sources_last_14_days} />
				<Beats title={`Clones per ${step(o.weeks)}`} bars={trafficBars(o, 'clones')} unit="clones" empty="No clones recorded yet." />
			</div>
			<Section title="Recent activity">
				{#snippet action()}<Button variant="ghost" class="-mr-3" href="/activity">See all</Button>{/snippet}
				<ActivityList list={o.recent_activity} wide empty="Stars, forks, commits, issues and releases show up here." />
			</Section>
			<p class="text-sm text-ink-3">Weekly views and clones are the last 7 full days, on GitHub's clock (UTC).</p>
		{/snippet}
	</Loader>
	<GitHubConnection />
{:else}
	<Opening
		stage={app.github}
		place={GITHUB}
		reading={{ title: 'Reading your repos', note: "Davandi is taking its first look at GitHub. Your numbers appear here when it's done." }}
		error={app.status?.last_error}
	>
		<ConnectGitHub />
	</Opening>
{/if}
