<script lang="ts">
	import { Badge } from '@davandi/ui/primitives';
	import type { Post, Version } from './api.ts';
	import { ago, planned } from './format.ts';
	import { PLATFORMS } from './places.ts';
	import { firstWords, posts } from './posts.svelte.ts';
	import { app } from './state.svelte.ts';

	let { list, empty, current = null }: { list: { post: Post; versions: Version[] }[]; empty: string; current?: number | null } = $props();

	function says(v: Version) {
		if (v.status === 'waiting') return 'Waiting for your yes';
		if (v.status === 'missed') return 'Missed';
		if (v.status === 'sending') return 'Going out now';
		if (v.status === 'failed' && !v.sent_at) return 'Check on platform';
		if (v.status === 'partly' || v.status === 'failed') return 'Published · Needs a look';
		if (v.status === 'scheduled' && v.due_at) return planned(v.due_at);
		if (v.status === 'sent') return v.sent_at ? 'Out ' + ago(v.sent_at, app.now) : 'Published';
		return 'Draft';
	}
</script>

{#if list.length}
	<ul class="-mx-3 space-y-1" role="list">
		{#each list as { post, versions } (post.id)}
			<li class={['rounded-control', post.id === current && 'bg-panel']}>
				{#each versions as v, index (v.id)}
					{const Icon = $derived(PLATFORMS[v.platform].Icon)}
					{const urgent = $derived(['waiting', 'missed', 'failed', 'partly'].includes(v.status))}
					<a
						href={`/?post=${post.id}&on=${v.platform}&as=${v.format}`}
						aria-current={post.id === current ? 'true' : undefined}
						class="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-0.5 rounded-control px-3 py-2 transition hover:bg-hover"
					>
						<Icon class="shrink-0 filled" role="img" aria-label={PLATFORMS[v.platform].label} />
						<span class="w-28 truncate text-sm text-ink-2">{posts.account(v)?.name || PLATFORMS[v.platform].label}</span>
						<span class="min-w-0 flex-1 basis-40 truncate">{firstWords([v])}</span>
						{#if !index && post.author}<Badge>{post.author}</Badge>{/if}
						<span class={['text-sm', urgent ? 'text-accent' : 'text-ink-3']}>{says(v)}</span>
					</a>
				{/each}
			</li>
		{/each}
	</ul>
{:else}
	<p class="text-ink-2">{empty}</p>
{/if}
