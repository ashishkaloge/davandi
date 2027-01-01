<script lang="ts">
	import type { Component } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		icon: Component<{ class?: string }>;
		/** Read out by screen readers and shown on hover, since an icon alone can be unclear */
		label: string;
		spin?: boolean;
	}
	let { icon: Icon, label, spin = false, class: extra, ...rest }: Props = $props();
</script>

<!-- A ghost: only the icon, until the pointer or the keyboard reaches it. Larger under a finger. -->
<button
	type="button"
	aria-label={label}
	title={label}
	class={['inline-flex size-7.5 shrink-0 items-center justify-center rounded-control text-ink-3 transition hover:bg-hover hover:text-ink disabled:pointer-events-none disabled:opacity-50 pointer-coarse:size-11', extra]}
	{...rest}
>
	<Icon class={spin ? 'motion-safe:animate-spin' : ''} />
</button>
