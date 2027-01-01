<script lang="ts">
	import type { Component, Snippet } from 'svelte';
	import { ArrowIcon } from '@davandi/ui/icons';

	type Place = { label: string; href: string; Icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>; summary?: string };

	let { place, note, children }: { place: Place; note?: string; children?: Snippet } = $props();
	const surface = 'sheet min-w-0 rounded-large bg-raised';
</script>

{#snippet heading()}
	<h2 class={['flex items-center gap-2.5 font-semibold', children ? 'text-xl' : 'text-lg']}>
		<place.Icon class={children ? 'size-5 filled' : 'size-5'} aria-hidden="true" />Connect {place.label}
	</h2>
{/snippet}

{#if children}
	<section class={[surface, '-mt-2 w-full max-w-100 p-4 shadow-float sm:p-7']}>
		{@render heading()}
		{#if note}<p class="mt-1 text-ink-2">{note}</p>{/if}
		<div class="mt-5">{@render children()}</div>
	</section>
{:else}
	<a href={place.href} aria-label={`Connect ${place.label}`} class={[surface, 'group flex items-center justify-between gap-3 px-5 py-4 shadow-lift sm:px-6 sm:py-5']}>
		<div class="min-w-0">
			{@render heading()}
			<p class="mt-1 text-base text-ink-2">{place.summary}</p>
		</div>
		<ArrowIcon class="text-ink-3 group-hover:text-ink motion-safe:transition-transform motion-safe:group-hover:translate-x-0.5" aria-hidden="true" />
	</a>
{/if}
