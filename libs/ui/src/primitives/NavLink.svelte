<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	let { href, active, title, class: extra, children }: {
		href: string;
		active: boolean;
		title?: string;
		class?: ClassValue;
		children: Snippet;
	} = $props();
</script>

<a
	{href}
	{title}
	aria-current={active ? 'page' : undefined}
	class={[
		'flex min-h-8.5 shrink-0 items-center gap-2.5 rounded-control px-2.5 transition pointer-coarse:min-h-11',
		active ? 'bg-nav-current text-ink shadow-lift' : 'text-ink-2 hover:bg-hover hover:text-ink',
		extra
	]}
>
	{@render children()}
</a>

<style>
	a :global(.lucide-icon) {
		color: var(--ink-3);
		transition: color var(--quick) var(--ease);
	}
	a:is(:hover, :focus-visible, [aria-current]) :global(.lucide-icon) {
		color: var(--accent);
	}
</style>
