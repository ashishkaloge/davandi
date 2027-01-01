<script lang="ts">
	import type { Snippet } from 'svelte';

	let { steps }: { steps: Snippet[] } = $props();
</script>

<ol class="space-y-6" role="list">
	{#each steps as step, i (step)}
		<li class="grid grid-cols-[1.375rem_minmax(0,1fr)] gap-x-3">
			<span class="flex size-5.5 items-center justify-center rounded-full bg-fill text-sm font-medium text-ink-2" aria-hidden="true">{i + 1}</span>
			{@render step()}
		</li>
	{/each}
</ol>
