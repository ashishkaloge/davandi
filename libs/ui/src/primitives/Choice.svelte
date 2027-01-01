<script lang="ts" generics="T extends string">
	import type { Snippet } from 'svelte';
	import { CheckIcon } from '../icons/index.ts';

	/** Cards to pick one from, each with a picture of what it does. They're radio buttons underneath. */
	let {
		label,
		options,
		value,
		onchange,
		preview
	}: {
		label: string;
		options: { value: T; label: string }[];
		value: T;
		onchange: (value: T) => void;
		preview: Snippet<[T]>;
	} = $props();
	const name = $props.id();
</script>

<div class="grid grid-cols-1 gap-3 @min-[15rem]:grid-cols-2 @min-[36rem]:grid-cols-4" role="radiogroup" aria-label={label}>
	{#each options as o (o.value)}
		{const on = $derived(value === o.value)}
		<label class="group relative block cursor-pointer">
			<input class="peer sr-only" type="radio" {name} value={o.value} checked={on} onchange={() => onchange(o.value)} />
			<span
				class={[
					'block overflow-hidden rounded-[0.8rem] outline-offset-3 transition group-hover:-translate-y-0.5 peer-focus-visible:outline-2 peer-focus-visible:outline-accent',
					on ? 'shadow-[0_0_0_2px_var(--stage-low),0_0_0_4px_var(--accent)]' : 'shadow-lift'
				]}
				aria-hidden="true">{@render preview(o.value)}</span
			>
			<span class={['mt-2.5 flex items-center gap-1.5 pl-0.5 wrap-anywhere', on ? 'font-medium' : 'text-ink-2']}>
				{o.label}{#if on}<CheckIcon class="size-3.5 text-accent" aria-hidden="true" />{/if}
			</span>
		</label>
	{/each}
</div>
