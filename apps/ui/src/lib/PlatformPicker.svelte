<script lang="ts">
	import { CheckIcon } from '@davandi/ui/icons';
	import { PLATFORMS, type PlatformId } from './places.ts';
	import { posts } from './posts.svelte.ts';

	/** Clicking a mark changes only the preview. The checks show which versions already exist. */
	let { value, used, onpick }: { value: PlatformId; used: PlatformId[]; onpick: (p: PlatformId) => void } = $props();
	/** One that is no longer offered shows only beside an old draft for it. */
	const all = $derived((Object.entries(PLATFORMS) as [PlatformId, (typeof PLATFORMS)[PlatformId]][]).filter(([id]) => used.includes(id) || posts.formats(id).some((f) => f.shown)));
</script>

<div class="flex justify-center gap-0.5 sm:gap-1" role="group" aria-label="Platform">
	{#each all as [id, p] (id)}
		{const on = $derived(id === value)}
		{const included = $derived(used.includes(id))}
		<button
			type="button"
			aria-pressed={on}
			aria-label={included ? `${p.label}, in this post` : p.label}
			title={included ? `Edit ${p.label}` : `Preview ${p.label}`}
			class={['relative flex h-11 max-w-11 min-w-0 flex-1 items-center justify-center rounded-control transition sm:size-11 sm:flex-none', on ? 'bg-fill' : 'hover:bg-hover']}
			onclick={() => onpick(id)}
		>
			<p.Icon class={['size-5.5', (on || included) && 'filled']} aria-hidden="true" />
			{#if included}
				<span class="absolute right-0.5 bottom-0.5 grid size-3.5 place-items-center rounded-full bg-beat text-on-beat" aria-hidden="true">
					<CheckIcon class="size-2.5 stroke-3" />
				</span>
			{/if}
		</button>
	{/each}
</div>
