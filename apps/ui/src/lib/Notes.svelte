<script lang="ts">
	/** Release notes the way GitHub shows the simple parts of Markdown. Everything stays text, so nothing in it can run. */
	let { text }: { text: string } = $props();
	const lines = $derived(text.split('\n').filter((l) => l.trim()));
	const bits = (line: string) => line.split(/(\*\*[^*]+\*\*|`[^`]+`)/);
</script>

{#snippet inline(line: string)}
	{#each bits(line) as b, i (i)}{#if i % 2 === 0}{b}{:else if b.startsWith('`')}<code class="rounded-small bg-fill px-1 text-[0.9em]">{b.slice(1, -1)}</code>{:else}<strong>{b.slice(2, -2)}</strong>{/if}{/each}
{/snippet}

<div class="space-y-1.5 wrap-anywhere">
	{#each lines as l, i (i)}
		{#if /^#{1,3} /.test(l)}<p class="pt-1.5 text-lg font-semibold first:pt-0">{l.replace(/^#+ /, '')}</p>
		{:else if /^\s*[-*] /.test(l)}<p class="flex gap-2 pl-1"><span aria-hidden="true">•</span><span>{@render inline(l.replace(/^\s*[-*] /, ''))}</span></p>
		{:else}<p>{@render inline(l)}</p>{/if}
	{/each}
</div>
