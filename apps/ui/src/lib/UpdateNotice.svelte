<script lang="ts">
	import { Button, Notice } from '@davandi/ui/primitives';
	import { api } from './api.ts';
	import { app, message } from './state.svelte.ts';

	let error = $state('');
	const update = $derived(app.status?.updates.available);

	async function skip(version: string) {
		try {
			await api.updates({ skip: version });
			await app.poll();
			error = '';
		} catch (e) {
			error = message(e);
		}
	}
</script>

{#if update && !update.skipped}
	<Notice quiet>
		Davandi {update.version} is out. <Button variant="inline" href="/general">See how to update</Button> or <Button variant="inline" onclick={() => skip(update.version)}>skip this version</Button>.
		{error}
	</Notice>
{/if}
