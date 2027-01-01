<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	/** One themed surface behind the header and the scrolling main pane. */
	let { id, class: extra, children }: { id: string; class?: ClassValue; children: Snippet } = $props();
</script>

<div {id} class={['stage relative isolate overflow-clip', extra]}>
	{@render children()}
</div>
