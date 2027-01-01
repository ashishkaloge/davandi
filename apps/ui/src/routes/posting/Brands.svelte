<script lang="ts">
	import { Input, Notice, Panel, Row } from '@davandi/ui/primitives';
	import { api } from '#lib/api.ts';
	import { PLATFORMS } from '#lib/places.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { message } from '#lib/state.svelte.ts';

	/** Also the ones that need a new login. Their brand stays the same. */
	const accounts = $derived((posts.rules?.publishers ?? []).flatMap((platform) => posts.accounts(platform).filter((a) => a.key).map((a) => ({ key: a.key, name: a.name, platform }))));
	let error = $state('');

	async function save(account: string, brand: string) {
		if (brand.trim() === posts.brand(account)) return;
		try {
			posts.rules = await api.setBrand(account, brand);
			error = '';
		} catch (e) {
			error = message(e);
		}
	}
</script>

<Panel>
	<Row title="Brands" note="Write which brand each account belongs to. In Create you then pick the brand once, and Davandi picks its accounts.">
		<datalist id="brands">{#each posts.brands as brand (brand)}<option value={brand}></option>{/each}</datalist>
		<div class="space-y-2">
			{#each accounts as a (a.key)}
				{const place = $derived(PLATFORMS[a.platform])}
				<div class="grid grid-cols-2 items-center gap-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,13rem)]">
					<span class="flex min-w-0 items-center gap-2"><place.Icon class="size-5 shrink-0 filled" aria-label={place.label} /><span class="truncate">{a.name}</span></span>
					<Input label="Brand of {a.name} on {place.label}" placeholder="No brand" list="brands" autocomplete="off" maxlength={40} value={posts.brand(a.key)} onchange={(e) => save(a.key, e.currentTarget.value)} />
				</div>
			{/each}
		</div>
		{#if error}<div class="mt-3"><Notice>{error}</Notice></div>{/if}
	</Row>
</Panel>
