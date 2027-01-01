<script lang="ts" generics="T extends string">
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

<div class="flex max-w-full flex-wrap gap-0.5" role="group" aria-label={label}>
	{#each options as o (o.value)}
		<button
			type="button"
			aria-pressed={value === o.value}
			class={['h-8 rounded-control px-3 transition pointer-coarse:h-11', value === o.value ? 'bg-fill font-medium' : 'text-ink-2 hover:bg-hover hover:text-ink']}
			onclick={() => onchange(o.value)}>{o.label}</button
		>
	{/each}
</div>
