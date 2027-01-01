<script lang="ts">
	/** A post's text with its links, #tags and @names colored, and folded where the platform folds it. */
	let { text, fold, more = 'more', color, marks = /(https?:\/\/\S+|[#@][\p{L}\p{N}_.]+)/u }: { text: string; fold?: number; more?: string; color: string; marks?: RegExp } = $props();
	let open = $state(false);
	const folded = $derived(!open && fold !== undefined && text.length > fold);
	const parts = $derived((folded ? text.slice(0, fold).trimEnd() : text).split(marks));
</script>

<!-- One line, because spaces here would show up in the text. -->
<span class="whitespace-pre-wrap wrap-anywhere">{#each parts as p, i (i)}{#if i % 2}<span style:color>{p}</span>{:else}{p}{/if}{/each}{#if folded}… <button type="button" class="opacity-65 hover:underline" onclick={() => (open = true)}>{more}</button>{/if}</span>
