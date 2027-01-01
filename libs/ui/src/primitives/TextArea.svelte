<script lang="ts">
	import type { HTMLTextareaAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLTextareaAttributes, 'value' | 'oninput'> {
		label: string;
		value: string;
		/** Shows how much is left, counted the way the platform's limit is. */
		max?: number;
		/** How long a text is. Without it, the way the browser counts. */
		count?: (text: string) => number;
		oninput: (value: string) => void;
	}
	let { label, value, max, count = (t) => t.length, oninput, class: extra, ...rest }: Props = $props();
	const id = $props.id();
	const left = $derived(max === undefined ? null : max - count(value));
</script>

<!-- Grows with what is written, so that nothing scrolls inside the page. -->
<div class="min-w-0">
	<div class="mb-1.5 flex items-baseline justify-between gap-3 text-sm">
		<label for={id} class="font-medium text-ink-2">{label}</label>
		{#if left !== null && (value || left < 0)}
			<span class={['tabular-nums', left < 0 ? 'font-medium text-bad' : 'text-ink-3']} role={left < 0 ? 'status' : undefined}>
				{left < 0 ? `${(-left).toLocaleString('en')} too long` : left.toLocaleString('en')}
			</span>
		{/if}
	</div>
	<textarea
		{id}
		class={[
			'block field-sizing-content w-full resize-none not-supports-[field-sizing:content]:resize-y rounded-control bg-fill px-3 py-2 placeholder:text-ink-3 disabled:opacity-60 pointer-coarse:text-[1rem]',
			left !== null && left < 0 && 'outline-2 outline-bad',
			extra
		]}
		aria-invalid={left !== null && left < 0 ? true : undefined}
		{value}
		oninput={(e) => oninput(e.currentTarget.value)}
		{...rest}
	></textarea>
</div>
