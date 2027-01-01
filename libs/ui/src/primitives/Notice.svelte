<script lang="ts">
	import type { Snippet } from 'svelte';
	import { WarningIcon } from '../icons/index.ts';

	let { children }: { children: Snippet } = $props();
</script>

<div class="flex gap-2.5 rounded-control bg-warn-fill px-3.5 py-2.5 text-warn" role="status">
	<WarningIcon class="mt-[0.2rem]" aria-hidden="true" />
	<div class="min-w-0">{@render children()}</div>
</div>
