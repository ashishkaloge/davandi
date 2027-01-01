<script lang="ts" generics="T">
	import { untrack, type Snippet } from 'svelte';
	import { Notice } from '@davandi/ui/primitives';
	import { app, message } from './state.svelte';

	/** Loads again when `id` changes and after each sync, keeping the old numbers up meanwhile. */
	let { id, load, children }: { id: string; load: () => Promise<T>; children: Snippet<[T]> } = $props();

	let data = $state.raw<T | null>(null);
	let shownId = '';
	let loading = $state(true);
	let error = $state('');

	$effect(() => {
		const wanted = id;
		void app.version;
		let current = true;
		// A different page's numbers must not stay up under this page's name.
		if (shownId.split('?')[0] !== wanted.split('?')[0]) data = null;
		loading = true;
		untrack(load)
			.then((d) => {
				if (!current) return;
				data = d;
				shownId = wanted;
				error = '';
			})
			.catch((e) => current && (error = message(e)))
			.finally(() => current && (loading = false));
		return () => (current = false);
	});
</script>

{#if error}<Notice>{error}</Notice>{/if}
{#if data !== null}
	<div class={['space-y-10 transition-opacity', loading && 'opacity-60']} aria-busy={loading}>{@render children(data)}</div>
{:else if !error}
	<div class="space-y-10" role="status">
		<span class="sr-only">Loading…</span>
		<div class="h-96 rounded-large bg-fill motion-safe:animate-pulse"></div>
		{#each [70, 55, 62] as w (w)}<div class="h-5 rounded-small bg-fill motion-safe:animate-pulse" style:width="{w}%"></div>{/each}
	</div>
{/if}
