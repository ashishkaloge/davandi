<script lang="ts">
	import { Badge } from '@davandi/ui/primitives';
	import type { Video } from './api';
	import { num, published, videoUrl } from './format';
	import { app } from './state.svelte';

	/** `brief` keeps only the title, the day and the views. */
	let { list, brief = false }: { list: Video[]; brief?: boolean } = $props();
	/** Hidden, or switched off for that video. */
	const shown = (n: number | null) => (n === null ? 'Off' : num(n));
</script>

<div class="-mx-3 overflow-x-auto">
	<table class="w-full border-separate border-spacing-0">
		<thead class="text-right text-sm text-ink-3">
			<tr>
				<th class="px-3 pb-1.5 text-left font-normal">Video</th>
				<th class="px-3 pb-1.5 font-normal max-sm:hidden">Published</th>
				<th class="px-3 pb-1.5 font-normal">Views</th>
				{#if !brief}
					<th class="px-3 pb-1.5 font-normal max-sm:hidden">Likes</th>
					<th class="px-3 pb-1.5 font-normal max-sm:hidden">Comments</th>
				{/if}
			</tr>
		</thead>
		<tbody class="text-right tabular-nums">
			{#each list as v (v.id)}
				<tr class="*:transition *:first:rounded-l-control *:last:rounded-r-control hover:*:bg-hover">
					<td class="w-full max-w-0 px-3 py-2.5 text-left">
						<span class="flex min-w-0 items-center gap-2">
							<a class="truncate font-medium decoration-ink-3 underline-offset-3 hover:underline" href={videoUrl(v.id)} target="_blank" rel="noreferrer" title={v.title}>{v.title}</a>
							{#if v.privacy !== 'public'}<Badge>{v.privacy}</Badge>{/if}
						</span>
					</td>
					<td class="px-3 py-2.5 whitespace-nowrap text-ink-2 max-sm:hidden">{published(v.published_at, app.now)}</td>
					<td class="px-3 py-2.5">{shown(v.views)}</td>
					{#if !brief}
						<td class={['px-3 py-2.5 max-sm:hidden', v.likes === null && 'text-ink-3']}>{shown(v.likes)}</td>
						<td class={['px-3 py-2.5 max-sm:hidden', v.comments === null && 'text-ink-3']}>{shown(v.comments)}</td>
					{/if}
				</tr>
			{:else}
				<tr><td colspan="5" class="px-3 py-3 text-left text-ink-2">No videos yet.</td></tr>
			{/each}
		</tbody>
	</table>
</div>
