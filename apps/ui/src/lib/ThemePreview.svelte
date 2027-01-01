<script lang="ts">
	import type { Color } from './state.svelte.ts';

	/** A tiny Davandi in this theme's own colors. */
	let { color }: { color: Color } = $props();
	const id = $props.id();
	const BEATS = [15, 23, 19, 30, 26, 42, 50];
</script>

<svg data-color={color} class="block w-full" viewBox="0 0 200 130">
	<defs>
		<linearGradient id="{id}-stage" x2="0.2" y2="1"><stop stop-color="var(--stage-top)" /><stop offset="1" stop-color="var(--stage-low)" /></linearGradient>
	</defs>
	<rect width="200" height="130" fill="var(--ground)" />
	<path d="M60 0H200V130H60Q52 130 52 122V8Q52 0 60 0Z" fill="url(#{id}-stage)" />
	<rect x="12" y="18" width="28" height="5" rx="2.5" fill="var(--t-accent)" />
	{#each [30, 42, 54] as y, i (y)}<rect x="12" {y} width={24 - i * 4} height="5" rx="2.5" fill="var(--ink-3)" opacity=".4" />{/each}
	<rect x="72" y="30" width="56" height="5" rx="2.5" fill="#fff" opacity=".92" />
	<rect x="72" y="40" width="36" height="5" rx="2.5" fill="#fff" opacity=".45" />
	{#each BEATS as h, i (i)}
		<rect x={74 + i * 15.5} y={99 - h} width="8" height={h} rx="3.5" fill={i < 3 ? 'var(--beat-saved)' : 'var(--beat)'} />
	{/each}
	<rect x="72" y="111" width="44" height="5" rx="2.5" fill="var(--stage-ink-2)" opacity=".4" />
</svg>
