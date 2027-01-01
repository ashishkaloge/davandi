<script lang="ts">
	/**
	 * A table with one thing per row. On a narrow screen each row becomes a card, and every value keeps its column's
	 * name beside it. The roles keep it a table for screen readers there.
	 */
	let {
		caption,
		first,
		columns,
		rows
	}: {
		caption: string;
		/** What the rows are, such as "Platform" */
		first: string;
		columns: string[];
		rows: { name: string; cells: string[] }[];
	} = $props();
</script>

<!-- svelte-ignore a11y_no_redundant_roles -->
<div class="overflow-clip rounded-large bg-panel text-base">
	<table class="w-full text-left" role="table">
		<caption class="sr-only">{caption}</caption>
		<thead class="max-md:sr-only" role="rowgroup">
			<tr role="row">
				<th class="w-1/5 px-4 py-3 align-bottom text-sm font-medium text-ink-3 md:px-5" scope="col" role="columnheader">{first}</th>
				{#each columns as column (column)}
					<th class="px-4 py-3 align-bottom font-semibold md:px-5" scope="col" role="columnheader">{column}</th>
				{/each}
			</tr>
		</thead>
		<tbody class="max-md:block" role="rowgroup">
			{#each rows as row (row.name)}
				<tr class="border-t border-(--fill) max-md:block max-md:px-4 max-md:py-4 max-md:first:border-t-0" role="row">
					<th class="align-top font-medium max-md:block max-md:pb-2 max-md:text-lg md:px-5 md:py-3" scope="row" role="rowheader">{row.name}</th>
					{#each row.cells as cell, i (columns[i])}
						<td class="align-top text-ink-2 max-md:grid max-md:grid-cols-[6.5rem_minmax(0,1fr)] max-md:gap-3 max-md:py-1 md:px-5 md:py-3" role="cell">
							<span class="text-sm/6 text-ink-3 md:hidden" aria-hidden="true">{columns[i]}</span>
							<span class="wrap-anywhere">{cell}</span>
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>
