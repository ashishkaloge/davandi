<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button } from '@davandi/ui/primitives';
	import { api } from './api.ts';
	import { trafficBars, youtubeBars } from './bars.ts';
	import Beats from './Beats.svelte';
	import { githubFigures, youtubeFigures } from './figures.ts';
	import Loader from './Loader.svelte';
	import MetricStrip from './MetricStrip.svelte';
	import { PLATFORMS } from './places.ts';
	import type { Source } from './social.ts';
	import { app } from './state.svelte.ts';

	let { source, name, focused }: { source: Source; name: string; focused: boolean } = $props();
	const place = $derived(PLATFORMS[source]);
	const ready = $derived(source === 'github' ? app.github === 'on' : app.youtube === 'on');
	// Keep each provider's original reporting dates, units and gaps.
	async function load() {
		if (source === 'github') {
			const report = await api.overview(2);
			return { figures: githubFigures(report), bars: trafficBars(report, 'views') };
		}
		const report = await api.youtube(2);
		return { figures: youtubeFigures(report), bars: youtubeBars(report, 2) };
	}
</script>

<div class="min-w-0 px-4 py-3">
	{#if ready}
		<Loader id={source + name} {load}>
			{#snippet children(report)}
				<div class="grid min-w-0 items-center gap-3 @min-[44rem]:grid-cols-[14rem_1fr]">
					<Button href={place.href} variant="ghost" class="-ml-3 justify-start gap-2.5 text-left">
						<place.Icon class="filled size-5 shrink-0" role="img" aria-label={place.label} />
						<span class="min-w-0">
							<span class="block truncate font-medium">{name}</span>
							<span class="flex items-center gap-1 text-sm font-normal text-ink-3">{place.label} report <ExternalIcon class="size-3" aria-hidden="true" /></span>
						</span>
					</Button>
					<MetricStrip list={report.figures} />
				</div>
				{#if focused}
					<Beats title="Views per day" bars={report.bars} unit="views" empty="No daily readings yet." />
				{/if}
			{/snippet}
		</Loader>
	{:else}
		<p class="text-sm text-ink-2">Waiting for the first {place.label} sync.</p>
	{/if}
</div>
