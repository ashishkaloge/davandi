<script lang="ts">
	import { CommitIcon, ForkIcon, IssueIcon, ReleaseIcon, StarIcon } from '@davandi/ui/icons';
	import type { Activity } from './api';
	import { activityDetail, activityText, activityUrl, when } from './format';
	import { app } from './state.svelte';

	/** `wide` puts each day's name beside its rows. Otherwise it stands above them. */
	let { list, empty = 'Nothing yet.', wide = false }: { list: Activity[]; empty?: string; wide?: boolean } = $props();

	const ICONS = { star: StarIcon, fork: ForkIcon, commit: CommitIcon, issue: IssueIcon, release: ReleaseIcon };

	const days = $derived.by(() => {
		const groups: { day: string; list: Activity[] }[] = [];
		for (const a of list) {
			const day = when(a.at, app.now);
			const last = groups.at(-1);
			if (last?.day === day) last.list.push(a);
			else groups.push({ day, list: [a] });
		}
		return groups;
	});
</script>

{#each days as d (d.list[0]!.at + d.day)}
	<div class={['not-first:mt-5', wide && 'sm:grid sm:grid-cols-[9rem_minmax(0,1fr)] sm:not-first:mt-7']}>
		<h3 class={['text-sm/6 text-ink-3', !wide && 'mb-1', wide && 'max-sm:mb-1 sm:pt-1.5']}>{d.day}</h3>
		<ul>
			{#each d.list as a (`${a.repo} ${a.kind} ${a.key}`)}
				{const Icon = $derived(ICONS[a.kind])}
				{const detail = $derived(activityDetail(a))}
				<li>
					<a class="group -mx-2.5 flex gap-2.5 rounded-control px-2.5 py-1.5 transition hover:bg-hover" href={activityUrl(a)} target="_blank" rel="noreferrer">
						<Icon class="mt-[0.2rem] text-ink-3 transition group-hover:text-accent" aria-hidden="true" />
						<span class="min-w-0">
							<span class="block truncate">{activityText(a)}</span>
							{#if detail}<span class="block truncate text-sm text-ink-2" title={detail}>{detail}</span>{/if}
						</span>
					</a>
				</li>
			{/each}
		</ul>
	</div>
{:else}
	<p class="text-ink-2">{empty}</p>
{/each}
