<script lang="ts">
	import { Badge, Switch } from '@davandi/ui/primitives';
	import type { RepoRow } from './api';
	import { count, num, shortName } from './format';
	import Spark from './Spark.svelte';
	import { app } from './state.svelte';

	/** `brief` keeps only the name, the two weeks and the views. */
	let { repos, pins = false, brief = false }: { repos: RepoRow[]; pins?: boolean; brief?: boolean } = $props();

	const badges = (r: RepoRow) =>
		[
			!r.visible && "your key can't see it now",
			r.private && 'private',
			r.fork && 'fork',
			r.archived && 'archived'
		].filter((b) => b !== false);
</script>

<div class="-mx-3 overflow-x-auto">
	<table class="w-full border-separate border-spacing-0">
		<thead class="text-right text-sm text-ink-3">
			<tr>
				<th class="px-3 pb-1.5 text-left font-normal">Repo</th>
				<th class="px-3 pb-1.5 text-left font-normal max-md:hidden">14 days</th>
				<th class="px-2 pb-1.5 font-normal sm:px-3">Views</th>
				{#if !brief}
					<th class="px-2 pb-1.5 font-normal sm:px-3">Clones</th>
					<th class="px-3 pb-1.5 font-normal">Stars</th>
				{/if}
				{#if pins}<th class="px-3 pb-1.5 font-normal">Sidebar</th>{/if}
			</tr>
		</thead>
		<tbody class="text-right tabular-nums">
			{#each repos as r (r.name)}
				<tr class="group *:transition *:first:rounded-l-control *:last:rounded-r-control hover:*:bg-hover">
					<td class="w-full max-w-0 px-3 py-2.5 text-left">
						<span class="flex min-w-0 items-center gap-2">
							<a class="shrink-0 font-medium max-md:shrink max-md:truncate decoration-ink-3 underline-offset-3 hover:underline" href={`/repo/${r.name}`}>{shortName(r.name)}</a>
							{#each badges(r) as b (b)}<Badge>{b}</Badge>{/each}
							{#if r.description && !brief}<span class="ml-1 truncate text-ink-3 max-md:hidden">{r.description}</span>{/if}
						</span>
					</td>
					<td class="px-3 py-2.5 max-md:hidden"><Spark days={r.views_per_day_last_14_days} /></td>
					<td class={['px-2 py-2.5 sm:px-3', r.views_last_7_days.count === null && 'text-sm whitespace-nowrap text-ink-3']}>{count(r.views_last_7_days.count)}</td>
					{#if !brief}
						<td class={['px-2 py-2.5 sm:px-3', r.clones_last_7_days.count === null && 'text-sm whitespace-nowrap text-ink-3']}>{count(r.clones_last_7_days.count)}</td>
						<td class="px-3 py-2.5 whitespace-nowrap">
							{#if r.new_stars_last_7_days}<span class="mr-1.5 text-sm text-accent max-sm:hidden">{num(r.new_stars_last_7_days)} new</span>{/if}{num(r.stars)}
						</td>
					{/if}
					{#if pins}
						<td class="px-3 py-1">
							<Switch label={`Show ${shortName(r.name)} in the sidebar`} checked={r.pinned} onchange={(pinned) => app.pin(r, pinned)} />
						</td>
					{/if}
				</tr>
			{:else}
				<tr><td colspan="6" class="px-3 py-3 text-left text-ink-2">No repos yet.</td></tr>
			{/each}
		</tbody>
	</table>
</div>
