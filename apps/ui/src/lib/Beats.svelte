<script lang="ts" module>
	export interface Bar {
		from: string;
		to: string;
		/** Said in place of the dates, and in fewer letters under the chart */
		name?: string;
		short?: string;
		/** null means nobody recorded it, and it's drawn as a gap rather than a zero */
		value: number | null;
		note?: string;
		/** true when some of the week's days are missing, so the real number was higher */
		partial?: boolean;
		/** true for today, which isn't over yet and is drawn lighter */
		unfinished?: boolean;
		/** false draws it back in tone: only Davandi still has it */
		fresh: boolean;
	}
</script>

<script lang="ts">
	import { ChartIcon, TableIcon } from '@davandi/ui/icons';
	import { IconButton } from '@davandi/ui/primitives';
	import { scaleBand } from 'd3-scale';
	import { Chart, Svg, Tooltip } from 'layerchart';
	import { count, day, num, span } from './format';

	let {
		title,
		bars: all,
		unit,
		legend = false,
		empty,
		missingText = 'Not recorded',
		tall = false
	}: { title: string; bars: Bar[]; unit: string; legend?: boolean; empty: string; missingText?: string; tall?: boolean } = $props();

	let asTable = $state(false);

	/** Starts where the history starts. Only gaps after that are worth showing as gaps. */
	const first = $derived(all.findIndex((b) => b.value !== null));
	const bars = $derived(all.slice(Math.max(0, Math.min(first, all.length - 4))));
	const known = $derived(bars.filter((b) => b.value !== null));
	const top = $derived(Math.max(4, ...known.map((b) => b.value ?? 0)));
	const missing = $derived(bars.some((b) => b.value === null || b.partial));
	const saved = $derived(known.some((b) => !b.fresh));
	/** The highest and the newest carry their number. The rest show it on hover and in the table. */
	const labelled = $derived(
		new Set([known.reduce<Bar | undefined>((a, b) => (!a || b.value! > a.value! ? b : a), undefined), known.at(-1)])
	);
	const each = $derived(bars[0]?.name ? 'Month' : bars[0]?.from === bars[0]?.to ? 'Day' : 'Week');
	const nameOf = (b: Bar) => b.name ?? span(b.from, b.to);
</script>

{#snippet key(color: string, label: string)}
	<li class="flex items-center gap-1.5"><span class="h-2.5 w-1.5 rounded-full" style:background={color}></span>{label}</li>
{/snippet}

<section class="min-w-0">
	<div class="flex min-h-7.5 items-center gap-x-4">
		<h2 class={tall ? 'font-medium' : 'text-lg font-semibold'}>
			{title}{#if first > 0 && bars.length < all.length}<span class="ml-2 text-sm font-normal text-ink-3">since {all[first]!.name ?? day(all[first]!.from)}</span>{/if}
		</h2>
		{#if known.length && legend && (saved || missing)}
			<ul class="ml-auto flex flex-wrap justify-end gap-x-4 text-sm text-ink-2">
				{#if saved}
					{@render key('var(--fresh)', 'Still on GitHub')}
					{@render key('var(--saved)', 'Saved by Davandi')}
				{/if}
				{#if missing}{@render key('var(--fill)', missingText)}{/if}
			</ul>
		{/if}
		{#if known.length}
			<IconButton
				icon={asTable ? ChartIcon : TableIcon}
				label={asTable ? `${title}, as a chart` : `${title}, as a table`}
				class={['-mr-1.5', !(legend && (saved || missing)) && 'ml-auto']}
				onclick={() => (asTable = !asTable)}
			/>
		{/if}
	</div>

	{#if known.length === 0}
		<p class={['flex items-center text-ink-2', tall ? 'h-16' : 'h-12']}>{empty}</p>
	{:else if asTable}
		<table class="mt-2 w-full tabular-nums">
			<thead class="text-left text-sm text-ink-3">
				<tr><th class="py-1 font-normal">{each}</th><th class="py-1 text-right font-normal">{unit}</th></tr>
			</thead>
			<tbody>
				{#each bars.toReversed() as b (b.to)}
					<tr>
						<td class="py-1">{nameOf(b)}{#if b.note && b.value !== null}<span class="ml-2 text-sm text-ink-3">{b.note}</span>{/if}</td>
						<td class={['py-1 text-right', b.value === null && 'text-ink-3']}>{count(b.value)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	{:else}
		<div class={tall ? 'mt-1 h-52' : 'h-32'}>
			<Chart
				data={bars}
				x="to"
				xScale={scaleBand().paddingInner(0.3).paddingOuter(0.15)}
				y={(b: Bar) => b.value ?? 0}
				yDomain={[0, top]}
				padding={{ left: 0, right: 0, top: 26, bottom: 24 }}
				tooltipContext={{ mode: 'band' }}
			>
				{#snippet children({ context })}
					{const band = $derived(context.xScale.bandwidth?.() ?? 0)}
					{const width = $derived(Math.min(band, tall ? 24 : 14))}
					{const every = $derived(Math.max(1, Math.ceil(bars.length / Math.max(2, Math.floor(context.width / 76)))))}
					<Svg>
						<title>{title}</title>
						{#each bars as b, i (b.to)}
							{const mid = $derived((context.xScale(b.to) ?? 0) + band / 2)}
							{#if b.value === null || b.partial}
								<rect x={mid - width / 2} y={0} {width} height={context.height} rx={Math.min(7, width / 2)} fill="var(--gap)" />
							{/if}
							{#if b.value !== null}
								<!-- A recorded zero is a short tick, so it never looks like a day that was missed. -->
								{const height = $derived(Math.max(3, context.height - context.yScale(b.value)))}
								<rect
									class="beat"
									style:animation-delay="{i * 18}ms"
									x={mid - width / 2}
									y={context.height - height}
									{width}
									{height}
									rx={Math.min(7, width / 2, height / 2)}
									fill={b.fresh ? 'var(--fresh)' : 'var(--saved)'}
									fill-opacity={b.unfinished ? 0.5 : 1}
								/>
								{#if labelled.has(b)}
									<text x={mid} y={context.height - height - 9} text-anchor="middle" fill="var(--ink)" class="text-sm font-medium">{num(b.value)}</text>
								{/if}
							{/if}
							{#if (bars.length - 1 - i) % every === 0}
								{const last = $derived(i === bars.length - 1)}
								<text
									x={last && band < 44 ? mid + band / 2 : mid}
									y={context.height + 20}
									text-anchor={last && band < 44 ? 'end' : 'middle'}
									fill="var(--ink-3)"
									class="text-sm">{b.short ?? (b.unfinished ? 'Today' : day(b.to))}</text
								>
							{/if}
						{/each}
					</Svg>
					<Tooltip.Root variant="none">
						{#snippet children({ data }: { data: Bar })}
							<div class="sheet rounded-control bg-raised px-3 py-2 shadow-float">
								<p class="font-semibold">{data.value === null ? missingText : `${num(data.value)} ${unit}`}</p>
								<p class="text-sm text-ink-2">{nameOf(data)}</p>
								{#if data.note && data.value !== null}<p class="text-sm text-ink-2">{data.note}</p>{/if}
							</div>
						{/snippet}
					</Tooltip.Root>
				{/snippet}
			</Chart>
		</div>
	{/if}
</section>
