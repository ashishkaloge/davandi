<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CloseIcon } from '../icons/index.ts';
	import IconButton from './IconButton.svelte';

	let {
		open = $bindable(),
		title,
		children,
		actions
	}: { open: boolean; title: string; children: Snippet; actions?: Snippet } = $props();
	const id = $props.id();

	// The browser's own dialog keeps the keyboard inside, closes on Escape and dims the page.
	let dialog: HTMLDialogElement;
	$effect(() => {
		if (open && !dialog.open) dialog.showModal();
		else if (!open && dialog.open) dialog.close();
	});
</script>

<dialog
	bind:this={dialog}
	aria-labelledby={id}
	class="sheet m-auto w-[min(26rem,calc(100vw-2rem))] rounded-large bg-raised p-0 text-ink shadow-float backdrop:bg-veil"
	onclose={() => (open = false)}
	onclick={(e) => e.target === dialog && (open = false)}
>
	{#if open}
		<div class="p-6">
			<header class="mb-4 flex items-center justify-between gap-3">
				<h2 {id} class="text-xl font-semibold">{title}</h2>
				<IconButton icon={CloseIcon} label="Close" class="-mr-1.5" onclick={() => (open = false)} />
			</header>
			{@render children()}
			{#if actions}<footer class="mt-6 flex flex-wrap justify-end gap-2">{@render actions()}</footer>{/if}
		</div>
	{/if}
</dialog>
