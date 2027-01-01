<script lang="ts">
	import type { Snippet } from 'svelte';

	/** One setting: what it is, what it does, and its control on the right. */
	let {
		title,
		note,
		control,
		children
	}: { title: string; note?: string | Snippet; control?: Snippet; children?: Snippet } = $props();
</script>

<div>
	<div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
		<div class="min-w-0 flex-1 basis-60">
			<h3 class="font-medium">{title}</h3>
			{#if typeof note === 'string'}
				<p class="mt-0.5 text-ink-2">{note}</p>
			{:else if note}
				<div class="mt-0.5 text-ink-2">{@render note()}</div>
			{/if}
		</div>
		{#if control}<div class="flex min-w-0 max-w-full flex-wrap items-center gap-2">{@render control()}</div>{/if}
	</div>
	{#if children}<div class="mt-4">{@render children()}</div>{/if}
</div>
