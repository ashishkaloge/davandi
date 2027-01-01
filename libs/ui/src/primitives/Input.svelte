<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'value'> {
		label: string;
		value: string;
		error?: string;
	}
	let { label, value = $bindable(), error = '', ...rest }: Props = $props();
	const id = $props.id();
</script>

<div class="min-w-0">
	<label class="sr-only" for={id}>{label}</label>
	<input
		{id}
		class={['h-9 w-full rounded-control bg-fill px-3 placeholder:text-ink-3 pointer-coarse:h-11 pointer-coarse:text-[1rem]', error && 'outline-2 outline-bad']}
		aria-invalid={error ? true : undefined}
		aria-describedby={error ? `${id}-error` : undefined}
		bind:value
		{...rest}
	/>
	{#if error}<p id="{id}-error" class="mt-2 text-sm text-bad" role="alert">{error}</p>{/if}
</div>
