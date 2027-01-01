<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Button, Drum } from '@davandi/ui/primitives';
	import ConnectionCard from './ConnectionCard.svelte';
	import type { PlatformPlace } from './places.ts';
	import { app, type Stage as State } from './state.svelte.ts';

	/** What a platform's page holds before it has numbers: how to connect, or the first look going on. */
	let {
		stage,
		place,
		reading,
		error,
		children
	}: { stage: State; place: PlatformPlace; reading: { title: string; note: string }; error?: string | null; children: Snippet } = $props();
	const failed = $derived(stage === 'first' && !app.status?.syncing ? error : null);
</script>

<div class="flex min-h-[calc(100dvh-8.5rem)] flex-col items-center justify-center py-6">
	<div class="relative">
		{#if stage === 'first' && !failed}
			<svg class="pointer-events-none absolute top-[28%] left-[46%] -z-10 size-160 -translate-1/2" viewBox="-320 -320 640 640" fill="none" aria-hidden="true">
				{#each [0, 0.8, 1.6] as delay (delay)}<circle class="ring" r="180" stroke="var(--beat)" stroke-width="2" style:animation-delay="{delay}s" opacity="0" />{/each}
			</svg>
		{/if}
		<Drum class={stage === 'first' ? 'w-44' : 'w-32'} />
	</div>
	{#if stage === 'first'}
		<div class="mt-8 max-w-md text-center" role="status">
			<h2 class="text-news font-medium">{failed ? "The first look didn't finish" : reading.title}</h2>
			<p class="mt-3 text-ink-2">{failed || reading.note}</p>
			{#if failed}<Button variant="main" class="mt-6" onclick={() => app.refresh()}>Try again</Button>{/if}
		</div>
	{:else}
		<ConnectionCard {place} note={place.summary}>{@render children()}</ConnectionCard>
	{/if}
</div>
