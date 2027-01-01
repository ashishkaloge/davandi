<script lang="ts">
	let {
		label,
		checked,
		onchange
	}: { label: string; checked: boolean; onchange: (checked: boolean) => void } = $props();
</script>

<!-- The button is larger than what it draws, so that it's easy to hit with a finger. -->
<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	class="inline-flex h-8 items-center rounded-control px-1 pointer-coarse:h-11"
	onclick={() => onchange(!checked)}
>
	<span class={['flex h-4.5 w-7.5 items-center rounded-full p-0.5 transition-colors', checked ? 'bg-beat' : 'bg-ink-3/45']}>
		<span class={['size-3.5 rounded-full shadow-lift transition-transform', checked ? 'translate-x-3 bg-on-beat' : 'bg-ink']}></span>
	</span>
</button>
