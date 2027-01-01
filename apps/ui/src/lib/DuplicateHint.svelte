<script lang="ts">
	import { call, send, type Version } from './api.ts';
	import { planned } from './format.ts';
	import type { DuplicateMatch } from './planning.ts';

	let { version, account }: { version: Version; account: string } = $props();
	let match = $state.raw<DuplicateMatch>();
	let error = $state(false);
	const text = $derived(version.text.trim());
	const platform = $derived(version.platform);
	const id = $derived(version.id);

	$effect(() => {
		match = undefined;
		error = false;
		const request = { platform, account, text, version_id: id || undefined };
		if (!request.text || !account) return;
		const controller = new AbortController();
		const { signal } = controller;
		const timer = setTimeout(async () => {
			try {
				const result = await call<{ matches: DuplicateMatch[] }>('/check_duplicates', { ...send('POST', request), signal });
				if (!signal.aborted) match = result.matches[0];
			} catch {
				if (!signal.aborted) error = true;
			}
		}, 450);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	});
</script>

{#if match}
	<p class="text-sm text-warn" role="status">
		{match.similarity === 'same' ? 'Same' : 'Similar'} text on this account ·
		<a class="underline" href={`/?post=${match.post_id}&on=${version.platform}`}>{match.status}{match.at ? ' · ' + planned(match.at) : ''}</a>
	</p>
{:else if error}
	<p class="text-sm text-ink-3">Couldn’t check for duplicates.</p>
{/if}
