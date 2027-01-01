<script lang="ts">
	import type { Snippet } from 'svelte';

	/** A group of settings on the faintest tone. */
	let { children }: { children: Snippet } = $props();
</script>

<section class="@container space-y-7 rounded-large bg-panel p-5 md:p-6">{@render children()}</section>
