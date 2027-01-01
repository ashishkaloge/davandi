<script lang="ts">
	import { Button, Notice, Segmented } from '@davandi/ui/primitives';
	import ActivityList from '#lib/ActivityList.svelte';
	import { api, type Activity, type Kind } from '#lib/api.ts';
	import { app, message } from '#lib/state.svelte.ts';

	const KINDS: { value: Kind | ''; label: string }[] = [
		{ value: '', label: 'All' },
		{ value: 'star', label: 'Stars' },
		{ value: 'fork', label: 'Forks' },
		{ value: 'commit', label: 'Commits' },
		{ value: 'issue', label: 'Issues' },
		{ value: 'release', label: 'Releases' }
	];

	let kind = $state<Kind | ''>('');
	let list = $state.raw<Activity[] | null>(null);
	let cursor = $state<string>();
	let loading = $state(false);
	let error = $state('');
	let request = 0;

	async function load(wanted: Kind | '', after?: string) {
		const id = ++request;
		loading = true;
		if (!after) cursor = undefined;
		try {
			const next = await api.activity(wanted, after);
			if (id !== request) return;
			list = after && list ? [...list, ...next] : next;
			cursor = next.at(-1)?.next_cursor;
			error = '';
		} catch (e) {
			if (id === request) error = message(e);
		} finally {
			if (id === request) loading = false;
		}
	}

	$effect(() => {
		void app.version;
		void load(kind);
	});
</script>

<div class="mb-7 -ml-3"><Segmented label="Show" options={KINDS} value={kind} onchange={(k) => (kind = k)} /></div>
{#if error}<Notice>{error}</Notice>{/if}
{#if list}
	<ActivityList {list} wide empty={kind ? 'None yet.' : 'Stars, forks, commits, issues and releases show up here.'} />
	{#if cursor}
		<Button class="mt-8" disabled={loading} onclick={() => load(kind, cursor)}>Show older</Button>
	{/if}
{/if}
