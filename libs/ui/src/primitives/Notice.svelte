<script lang="ts">
	import type { Snippet } from 'svelte';
	import { ReleaseIcon, WarningIcon } from '../icons/index.ts';

	/** Quiet is for news that can wait, where nothing is wrong. */
	let { quiet = false, children }: { quiet?: boolean; children: Snippet } = $props();
	const Icon = $derived(quiet ? ReleaseIcon : WarningIcon);
</script>

<div class={['flex gap-2.5 rounded-control px-3.5 py-2.5', quiet ? 'bg-fill' : 'bg-warn-fill text-warn']} role="status">
	<Icon class="mt-[0.2rem]" aria-hidden="true" />
	<div class="min-w-0">{@render children()}</div>
</div>
