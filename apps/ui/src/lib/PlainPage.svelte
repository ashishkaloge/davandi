<script lang="ts">
	import type { Snippet } from 'svelte';
	import { app } from './state.svelte.ts';

	/** A page of settings: a line on what it's for, then its groups. */
	let { note, children }: { note: string; children: Snippet } = $props();
</script>

{#if app.status}
	<p class="mb-7 text-ink-2">{note}</p>
	<div class="space-y-4">{@render children()}</div>
{/if}
