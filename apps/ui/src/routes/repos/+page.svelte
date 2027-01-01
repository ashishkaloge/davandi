<script lang="ts">
	import RepoTable from '#lib/RepoTable.svelte';
	import { app } from '#lib/state.svelte.ts';
</script>

{#if app.status}
	<p class="mb-7 text-ink-2">Views and clones are for this week. Switch on the repos you want in the sidebar.</p>
	<RepoTable repos={app.repos} pins />
{/if}
