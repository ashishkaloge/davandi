<script lang="ts" generics="T extends string | number">
	import { ChevronIcon } from '../icons/index.ts';

	let {
		label,
		options,
		value,
		onchange
	}: {
		label: string;
		options: { value: T; label: string }[];
		value: T;
		onchange: (value: T) => void;
	} = $props();
</script>

<span class="relative inline-flex items-center">
	<select
		class="h-7.5 appearance-none rounded-control bg-transparent pr-7.5 pl-2.5 text-ink-2 transition hover:bg-hover hover:text-ink pointer-coarse:h-11"
		aria-label={label}
		value={String(value)}
		onchange={(e) => {
			const picked = options.find((o) => String(o.value) === e.currentTarget.value);
			if (picked) onchange(picked.value);
		}}
	>
		{#each options as o (o.value)}<option class="sheet bg-raised" value={String(o.value)}>{o.label}</option>{/each}
	</select>
	<ChevronIcon class="pointer-events-none absolute right-2.5 size-3.5 text-ink-3" aria-hidden="true" />
</span>
