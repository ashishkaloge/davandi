<script lang="ts">
	import type { Snippet } from 'svelte';

	/** A titled part of a page. It has no box: space sets it apart. */
	let {
		title,
		note,
		action,
		class: extra = '',
		children
	}: { title: string; note?: string; action?: Snippet; class?: string; children: Snippet } = $props();
</script>

<section class={['min-w-0', extra]}>
	<div class="mb-2.5 flex min-h-9 items-center justify-between gap-3">
		<h2 class="text-lg font-semibold">{title}{#if note}<span class="ml-2 text-sm font-normal text-ink-3">{note}</span>{/if}</h2>
		{@render action?.()}
	</div>
	{@render children()}
</section>
