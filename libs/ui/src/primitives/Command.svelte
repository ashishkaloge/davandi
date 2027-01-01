<script lang="ts">
	import { CheckIcon, CopyIcon } from '../icons/index.ts';
	import IconButton from './IconButton.svelte';

	/** A line to paste in Terminal, with a button that copies it. */
	let { label, text }: { /** Names what gets copied, for screen readers */ label: string; text: string } = $props();
	let copied = $state(false);
	let code: HTMLElement;

	async function copy() {
		try {
			await navigator.clipboard.writeText(text);
			copied = true;
			setTimeout(() => (copied = false), 1_600);
		} catch {
			// The browser said no, so select it for the reader's own copy.
			getSelection()?.selectAllChildren(code);
		}
	}
</script>

<div class="flex items-center gap-2 rounded-control bg-fill py-1 pr-1 pl-3">
	<code bind:this={code} class="min-w-0 flex-1 overflow-x-auto py-1 text-sm whitespace-nowrap">{text}</code>
	<IconButton icon={copied ? CheckIcon : CopyIcon} label={copied ? 'Copied' : `Copy ${label}`} onclick={copy} />
</div>
