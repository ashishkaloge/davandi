<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements';

	type Shared = { variant?: 'main' | 'plain' | 'ghost' | 'danger' | 'inline'; class?: string; children: Snippet };
	type Props = Shared &
		(({ href: string } & HTMLAnchorAttributes) | ({ href?: undefined } & HTMLButtonAttributes));

	let { variant = 'plain', class: extra = '', children, ...rest }: Props = $props();

	const LOOKS = {
		inline: 'underline underline-offset-3',
		main: 'bg-beat font-semibold text-on-beat hover:brightness-105 active:brightness-95',
		plain: 'bg-fill font-medium hover:bg-hover',
		ghost: 'font-medium text-ink-2 hover:bg-hover hover:text-ink',
		danger: 'bg-fill font-medium text-bad hover:bg-hover'
	};
	const look = $derived([
		variant !== 'inline' && 'inline-flex min-h-9 max-w-full items-center justify-center gap-1.5 rounded-control px-3.5 py-1.5 text-center transition pointer-coarse:min-h-11',
		'disabled:pointer-events-none disabled:opacity-50',
		LOOKS[variant],
		extra
	]);
</script>

{#if rest.href !== undefined}
	<a class={look} {...rest as HTMLAnchorAttributes}>{@render children()}</a>
{:else}
	<button type="button" class={look} {...rest as HTMLButtonAttributes}>{@render children()}</button>
{/if}
