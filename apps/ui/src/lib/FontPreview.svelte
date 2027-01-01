<script lang="ts">
	import type { Font } from './state.svelte.ts';

	let { font }: { font: Font } = $props();
</script>

<span data-font={font} class="sheet flex h-26 flex-col justify-between bg-raised p-3 font-sans @min-[20rem]:p-4">
	<span class="text-xl font-medium @min-[20rem]:text-figure tracking-[-0.02em]">1,084</span>
	<span class="block text-sm text-ink-2">16 new stars</span>
</span>
