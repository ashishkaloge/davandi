<script lang="ts">
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();
</script>

<span class="inline-block rounded-small bg-fill px-1.5 text-sm/5 whitespace-nowrap text-ink-2">{@render children()}</span>
