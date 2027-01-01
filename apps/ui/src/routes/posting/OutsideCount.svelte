<script lang="ts">
	import { onMount } from 'svelte';
	import { Button, Input, Notice, Row } from '@davandi/ui/primitives';
	import { api, type WeeklyUsage } from '#lib/api.ts';
	import { date } from '#lib/format.ts';
	import { message } from '#lib/state.svelte.ts';

	let { profile }: { profile: string } = $props();
	let week = $state.raw<WeeklyUsage>();
	let selected = $state('');
	let total = $state('');
	let busy = $state(false);
	let error = $state('');
	const edited = $derived(week && total !== String(week.outside));
	const valid = $derived(/^\d+$/.test(total) && Number(total) <= 4294967295);

	async function update(save = false) {
		if (busy || (save && (!week || !valid))) return;
		busy = true;
		error = '';
		try {
			week = save && week
				? await api.setOutside(profile, week, Number(total))
				: await api.postingWeek(profile, selected);
			selected = week.monday;
			total = String(week.outside);
		} catch (e) {
			if (!save) week = undefined;
			error = message(e);
		} finally {
			busy = false;
		}
	}

	onMount(() => void update());
</script>

<Row title="Outside Davandi" note="Enter this profile’s weekly total for manual posts, pending reservations and uncertain attempts. Count each action once. Davandi doesn’t read Buffer.">
	{#snippet control()}
		<Input type="date" label="Choose a date in the week" bind:value={selected} disabled={busy || edited}
			onchange={(e) => { selected = e.currentTarget.value; void update(); }} />
	{/snippet}
	{#if error}
		<Notice>{error} <Button variant="inline" disabled={busy} onclick={() => update()}>Reload week</Button></Notice>
	{/if}
	{#if week}
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div role="status">
				<p>{date(week.monday + 'T12:00')} to {date(week.sunday + 'T12:00')}</p>
				<p class="text-sm text-ink-2">{week.davandi} in Davandi + {week.outside} outside · {Math.max(0, week.limit - week.davandi - week.outside)} of {week.limit} left</p>
				{#if week.davandi + week.outside > week.limit}
					<p class="text-sm text-bad">Over the limit. Review scheduled posts before they’re due.</p>
				{/if}
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<div class="w-20">
					<Input label="Outside count" inputmode="numeric" bind:value={total} disabled={busy} />
				</div>
				{#if edited}
					<Button variant="ghost" disabled={busy} onclick={() => { if (week) total = String(week.outside); }}>Cancel</Button>
				{/if}
				<Button disabled={busy || !edited || !valid} onclick={() => update(true)}>Save count</Button>
			</div>
		</div>
		{#if !valid}<p class="mt-2 text-sm text-bad" role="alert">Check the count. Use zero or a positive whole number.</p>{/if}
	{/if}
</Row>
