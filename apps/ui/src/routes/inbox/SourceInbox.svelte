<script lang="ts">
	import { Button } from '@davandi/ui/primitives';
	import { api } from '#lib/api.ts';
	import Loader from '#lib/Loader.svelte';
	import { PLATFORMS } from '#lib/places.ts';
	import type { Source } from '#lib/social.ts';
	import { app } from '#lib/state.svelte.ts';
	import SourceComments from './SourceComments.svelte';

	let { source }: { source: Source } = $props();
	const github = $derived(source === 'github');
	const ready = $derived(github ? app.status?.has_key : app.status?.youtube.connected && !app.status.youtube.signed_out);
	const place = $derived(PLATFORMS[source]);
	const repos = $derived(app.repos.filter((r) => r.visible).map((r) => ({ value: r.name, label: r.name })));
</script>

{#if !ready}
	<Button href={place.href}>Reconnect {place.label}</Button>
{:else if github}
	<SourceComments {source} options={repos} />
{:else}
	<Loader id="youtube-inbox" load={() => api.youtube(2)}>
		{#snippet children(report)}
			<SourceComments {source} options={report.latest_videos.map((v) => ({ value: v.id, label: v.title }))} />
		{/snippet}
	</Loader>
{/if}
