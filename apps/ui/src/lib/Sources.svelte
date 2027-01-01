<script lang="ts">
	import type { Referrer } from './api';
	import { sourceName } from './format';
	import Ranked from './Ranked.svelte';

	let { list }: { list: Referrer[] } = $props();
</script>

<Ranked
	title="Visitors came from"
	note="views, last 14 days"
	list={list.map((r) => ({ id: r.referrer, name: sourceName(r.referrer), value: r.views }))}
	empty="GitHub lists no sources yet. They appear once someone follows a link to a repo."
/>
